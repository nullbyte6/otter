//! What Otter does with the keys, the mouse and the screen of its shell.

use std::error::Error;

use arboard::Clipboard;
use otter_core::{CursorShape, Position, Session, Snapshot};
use slint::{ComponentHandle, PhysicalSize};

use crate::AppWindow;
use crate::keyboard::{self, Command, Modifiers};
use crate::layout::CellSize;
use crate::renderer::Renderer;
use crate::selection::Selection;

/// Lines that one step of the mouse wheel moves.
const WHEEL_LINES: isize = 3;

/// What exists once the graphics device is ready.
pub struct Terminal {
    renderer: Renderer,
    session: Session,
    selection: Option<Selection>,
    selecting: bool,
    size: (usize, usize),
    first_line: usize,
}

impl Terminal {
    /// A terminal that shows a running shell.
    pub fn new(renderer: Renderer, session: Session, size: (usize, usize)) -> Self {
        Self {
            renderer,
            session,
            selection: None,
            selecting: false,
            size,
            first_line: 0,
        }
    }

    /// Runs the command of a key press, or sends the key to the shell.
    pub fn press(&mut self, text: &str, modifiers: Modifiers) {
        match keyboard::command(text, modifiers, self.marked().is_some()) {
            Some(Command::Copy) => self.copy(),
            Some(Command::Paste) => self.paste(),
            Some(Command::PageUp) => self.session.scroll(self.page()),
            Some(Command::PageDown) => self.session.scroll(-self.page()),
            None => self.type_key(text, modifiers),
        }
    }

    /// Copies the marked text, or pastes when there is none, as the right button does.
    pub fn copy_or_paste(&mut self) {
        if self.marked().is_some() {
            self.copy();
        } else {
            self.paste();
        }
    }

    /// Starts marking at a point of the terminal, in logical pixels.
    pub fn start_selection(&mut self, x: f32, y: f32) {
        self.selection = Some(Selection::new(self.position_at(x, y)));
        self.selecting = true;
    }

    /// Marks up to a point, while the button is down.
    pub fn extend_selection(&mut self, x: f32, y: f32) {
        let head: Position = self.position_at(x, y);
        if self.selecting
            && let Some(selection) = &mut self.selection
        {
            selection.extend(head);
        }
    }

    /// Stops marking.
    pub fn end_selection(&mut self) {
        self.selecting = false;
    }

    /// Follows the mouse wheel, upwards when `delta` is positive.
    pub fn wheel(&mut self, delta: f32) {
        if delta != 0.0 {
            self.session.scroll(WHEEL_LINES * delta.signum() as isize);
        }
    }

    /// Fits the grid to the window and shows the screen of the shell.
    pub fn draw(&mut self, window: &AppWindow) {
        let scale: f32 = window.window().scale_factor();
        let pixels: PhysicalSize = PhysicalSize::new(
            (window.get_view_width() * scale).round() as u32,
            (window.get_view_height() * scale).round() as u32,
        );
        if pixels.width == 0 || pixels.height == 0 {
            return;
        }
        self.fit_grid(window.get_view_width(), window.get_view_height());

        let snapshot: Snapshot = self.session.snapshot();
        self.first_line = snapshot.first_line;
        let marked: Option<(Position, Position)> = self.marked();
        match self
            .renderer
            .draw(&snapshot, marked, pixels.width, pixels.height, scale)
        {
            Ok(picture) => window.set_picture(picture),
            Err(error) => eprintln!("Otter could not draw: {error}"),
        }
        show_cursor(window, &snapshot, self.renderer.cell());
    }

    /// Sends a key to the shell, which ends the selection.
    fn type_key(&mut self, text: &str, modifiers: Modifiers) {
        let application_cursor: bool = self.session.application_cursor_keys();
        let bytes: Vec<u8> = keyboard::encode(text, modifiers, application_cursor);
        if !bytes.is_empty() {
            self.selection = None;
            self.session.send(&bytes);
        }
    }

    /// The marked cells, if the mouse marked any.
    fn marked(&self) -> Option<(Position, Position)> {
        self.selection
            .filter(|selection: &Selection| !selection.is_empty())
            .map(|selection: Selection| selection.range())
    }

    /// Puts the marked text in the clipboard and ends the selection.
    fn copy(&mut self) {
        if let Some((start, end)) = self.marked() {
            let text: String = self.session.text_between(start, end);
            if let Err(error) = write_clipboard(text) {
                eprintln!("Otter could not copy: {error}");
            }
            self.selection = None;
        }
    }

    /// Sends the text of the clipboard to the shell.
    fn paste(&mut self) {
        match Clipboard::new().and_then(|mut clipboard: Clipboard| clipboard.get_text()) {
            Ok(text) => self.session.paste(&text),
            Err(error) => eprintln!("Otter could not paste: {error}"),
        }
    }

    /// Lines of a page of the history.
    fn page(&self) -> isize {
        self.size.1.saturating_sub(1).max(1) as isize
    }

    /// The cell under a point of the terminal.
    fn position_at(&self, x: f32, y: f32) -> Position {
        let cell: CellSize = self.renderer.cell();
        let column: usize = (x / cell.width).max(0.0) as usize;
        let row: usize = (y / cell.height).max(0.0) as usize;
        Position {
            line: self.first_line + row.min(self.size.1 - 1),
            column: column.min(self.size.0 - 1),
        }
    }

    /// Resizes the shell when the number of cells that fit changes.
    fn fit_grid(&mut self, width: f32, height: f32) {
        let cell: CellSize = self.renderer.cell();
        let columns: usize = (width / cell.width).max(1.0) as usize;
        let rows: usize = (height / cell.height).max(1.0) as usize;
        if (columns, rows) == self.size {
            return;
        }
        match self.session.resize(columns, rows) {
            Ok(()) => self.size = (columns, rows),
            Err(error) => eprintln!("Otter could not resize the shell: {error}"),
        }
    }
}

/// Puts a text in the clipboard.
fn write_clipboard(text: String) -> Result<(), Box<dyn Error>> {
    Clipboard::new()?.set_text(text)?;
    Ok(())
}

/// Places the cursor over its cell with its shape.
fn show_cursor(window: &AppWindow, snapshot: &Snapshot, cell: CellSize) {
    let column: usize = snapshot.cursor_column;
    let row: usize = snapshot.cursor_row;
    let columns: f32 = f32::from(snapshot.lines[row][column].width.max(1));
    let left: f32 = column as f32 * cell.width;
    let top: f32 = row as f32 * cell.height;
    let (top, width, height): (f32, f32, f32) = match snapshot.cursor_shape {
        CursorShape::Block => (top, columns * cell.width, cell.height),
        CursorShape::Underline => (top + cell.height - 2.0, columns * cell.width, 2.0),
        CursorShape::Bar => (top, 2.0, cell.height),
    };
    window.set_cursor_shown(snapshot.cursor_visible);
    window.set_cursor_x(left);
    window.set_cursor_y(top);
    window.set_cursor_width(width);
    window.set_cursor_height(height);
}
