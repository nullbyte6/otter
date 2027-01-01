//! Grid of cells that the output of the shell draws on.

use std::collections::HashSet;
use std::time::Duration;

use unicode_width::UnicodeWidthChar;

use crate::block::{Block, Record};
use crate::cell::Cell;
use crate::history::History;
use crate::style::{Color, Style};
use crate::view::Position;

/// Width of the tab stops, in columns.
const TAB_WIDTH: usize = 8;

/// Lines of cells, from top to bottom.
type Lines = Vec<Vec<Cell>>;

/// How the cursor looks.
#[derive(Clone, Copy, Default)]
pub enum CursorShape {
    #[default]
    Block,
    Underline,
    Bar,
}

/// What the screen shows at one moment.
pub struct Snapshot {
    pub lines: Vec<Vec<Cell>>,
    pub numbers: Vec<usize>,
    pub cursor_column: usize,
    pub cursor_row: usize,
    pub cursor_visible: bool,
    pub cursor_shape: CursorShape,
    pub failed_rows: Vec<usize>,
    pub durations: Vec<(usize, Duration)>,
    pub selected_rows: Vec<usize>,
    pub folds: Vec<(usize, usize)>,
}

/// Position and style of what is written next.
#[derive(Clone, Copy, Default)]
pub(crate) struct Cursor {
    pub(crate) column: usize,
    pub(crate) row: usize,
    pub(crate) style: Style,
}

/// Visible screen of the terminal.
///
/// A cursor column equal to the number of columns means that the next character wraps.
/// The scroll region goes from `top` to `bottom`, both included.
pub struct Screen {
    pub(crate) columns: usize,
    pub(crate) rows: usize,
    pub(crate) lines: Lines,
    pub(crate) history: History,
    pub(crate) blocks: Vec<Block>,
    pub(crate) selected: Option<usize>,
    pub(crate) folder: String,
    pub(crate) finished: Vec<Record>,
    pub(crate) revealed: HashSet<Position>,
    pub(crate) view_offset: usize,
    main_lines: Option<Lines>,
    pub(crate) cursor: Cursor,
    saved_cursor: Cursor,
    top: usize,
    bottom: usize,
    pub(crate) autowrap: bool,
    pub(crate) cursor_visible: bool,
    pub(crate) cursor_shape: CursorShape,
    pub(crate) application_cursor_keys: bool,
    pub(crate) bracketed_paste: bool,
    pub(crate) title: String,
    pub(crate) replies: Vec<u8>,
}

impl Screen {
    /// Creates an empty screen.
    pub fn new(columns: usize, rows: usize) -> Self {
        Self {
            columns,
            rows,
            lines: blank_lines(columns, rows),
            history: History::default(),
            blocks: Vec::new(),
            selected: None,
            folder: String::new(),
            finished: Vec::new(),
            revealed: HashSet::new(),
            view_offset: 0,
            main_lines: None,
            cursor: Cursor::default(),
            saved_cursor: Cursor::default(),
            top: 0,
            bottom: rows - 1,
            autowrap: true,
            cursor_visible: true,
            cursor_shape: CursorShape::default(),
            application_cursor_keys: false,
            bracketed_paste: false,
            title: String::new(),
            replies: Vec::new(),
        }
    }

    /// Changes the size, keeping the line of the cursor visible.
    pub fn resize(&mut self, columns: usize, rows: usize) {
        let dropped: usize = (self.cursor.row + 1).saturating_sub(rows);
        match &mut self.main_lines {
            Some(main_lines) => {
                let main_dropped: usize = (self.saved_cursor.row + 1).saturating_sub(rows);
                for line in main_lines.drain(..main_dropped) {
                    self.history.push(&line);
                }
                resize_lines(main_lines, columns, rows);
                self.lines.drain(..dropped);
            }
            None => {
                for line in self.lines.drain(..dropped) {
                    self.history.push(&line);
                }
            }
        }
        resize_lines(&mut self.lines, columns, rows);
        self.view_offset = self.view_offset.min(self.history.len());
        self.columns = columns;
        self.rows = rows;
        self.top = 0;
        self.bottom = rows - 1;
        self.cursor.row -= dropped;
        self.cursor.column = self.cursor.column.min(columns - 1);
    }

    /// Whether the running program asked for the other sequences of the arrows.
    pub fn application_cursor_keys(&self) -> bool {
        self.application_cursor_keys
    }

    /// Takes the answers that the shell is waiting for.
    pub fn take_replies(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.replies)
    }

    /// Writes a character at the cursor.
    pub(crate) fn write(&mut self, character: char) {
        let width: usize = match character {
            ' '..='~' => 1,
            _ => character.width().unwrap_or(0),
        };
        if width == 0
            || self
                .previous_cell()
                .is_some_and(|cell: &mut Cell| cell.waits_for_joined())
        {
            if let Some(cell) = self.previous_cell() {
                cell.add_mark(character);
            }
            return;
        }
        if self.cursor.column + width > self.columns {
            if self.autowrap {
                if let Some(last) = self.lines[self.cursor.row].last_mut() {
                    last.wraps = true;
                }
                self.cursor.column = 0;
                self.line_feed();
            } else {
                self.cursor.column = self.columns.saturating_sub(width);
            }
        }
        self.put(character, width.min(self.columns));
    }

    /// Places a character that fits in the current line.
    fn put(&mut self, character: char, width: usize) {
        let column: usize = self.cursor.column;
        let row: usize = self.cursor.row;
        self.split_wide(row, column);
        self.split_wide(row, column + width);
        let style: Style = self.cursor.style;
        self.lines[row][column] = Cell::new(character, style, width as u8);
        if width == 2 {
            self.lines[row][column + 1] = Cell::new(' ', style, 0);
        }
        self.cursor.column += width;
    }

    /// Empties the wide character that a change starting at `column` would cut in half.
    fn split_wide(&mut self, row: usize, column: usize) {
        let line: &mut Vec<Cell> = &mut self.lines[row];
        if column > 0 && column < line.len() && line[column].width == 0 {
            line[column - 1] = Cell::blank(line[column - 1].style.background);
            line[column] = Cell::blank(line[column].style.background);
        }
    }

    /// The cell of the character written last in this line.
    fn previous_cell(&mut self) -> Option<&mut Cell> {
        let line: &mut Vec<Cell> = &mut self.lines[self.cursor.row];
        let mut column: usize = self.cursor.column.checked_sub(1)?;
        if line[column].width == 0 {
            column = column.checked_sub(1)?;
        }
        line.get_mut(column)
    }

    /// Moves the cursor, without leaving the screen.
    pub(crate) fn move_to(&mut self, column: usize, row: usize) {
        self.cursor.column = column.min(self.columns - 1);
        self.cursor.row = row.min(self.rows - 1);
    }

    /// Moves the cursor to the next tab stop.
    pub(crate) fn tab(&mut self) {
        let next: usize = (self.cursor.column / TAB_WIDTH + 1) * TAB_WIDTH;
        self.move_to(next, self.cursor.row);
    }

    /// Moves the cursor one line down, scrolling at the bottom of the region.
    pub(crate) fn line_feed(&mut self) {
        if self.cursor.row == self.bottom {
            self.scroll(1, true);
        } else if self.cursor.row + 1 < self.rows {
            self.cursor.row += 1;
        }
    }

    /// Moves the cursor one line up, scrolling at the top of the region.
    pub(crate) fn reverse_line_feed(&mut self) {
        if self.cursor.row == self.top {
            self.scroll_down(self.top, 1);
        } else {
            self.cursor.row = self.cursor.row.saturating_sub(1);
        }
    }

    /// Scrolls the whole region.
    pub(crate) fn scroll(&mut self, count: usize, upwards: bool) {
        if upwards {
            self.remember(count);
            self.scroll_up(self.top, count);
        } else {
            self.scroll_down(self.top, count);
        }
    }

    /// Keeps in the history the lines about to leave the top of the screen of the shell.
    fn remember(&mut self, count: usize) {
        if self.top != 0 || self.is_alternate() {
            return;
        }
        for line in self.lines.iter().take(count.min(self.bottom + 1)) {
            self.history.push(line);
            if self.view_offset > 0 {
                self.view_offset = (self.view_offset + 1).min(self.history.len());
            }
        }
    }

    /// Whether a full screen program is using its own screen.
    pub(crate) fn is_alternate(&self) -> bool {
        self.main_lines.is_some()
    }

    /// Removes lines at `start`, adding empty ones at the bottom of the region.
    fn scroll_up(&mut self, start: usize, count: usize) {
        let blank: Cell = Cell::blank(self.cursor.style.background);
        let region: &mut [Vec<Cell>] = &mut self.lines[start..=self.bottom];
        let count: usize = count.min(region.len());
        region.rotate_left(count);
        let kept: usize = region.len() - count;
        for line in &mut region[kept..] {
            line.fill(blank.clone());
        }
    }

    /// Adds empty lines at `start`, dropping the ones that leave the region.
    fn scroll_down(&mut self, start: usize, count: usize) {
        let blank: Cell = Cell::blank(self.cursor.style.background);
        let region: &mut [Vec<Cell>] = &mut self.lines[start..=self.bottom];
        let count: usize = count.min(region.len());
        region.rotate_right(count);
        for line in &mut region[..count] {
            line.fill(blank.clone());
        }
    }

    /// Removes or adds lines at the cursor, when it is inside the scroll region.
    pub(crate) fn shift_lines(&mut self, count: usize, delete: bool) {
        if self.cursor.row < self.top || self.cursor.row > self.bottom {
            return;
        }
        if delete {
            self.scroll_up(self.cursor.row, count);
        } else {
            self.scroll_down(self.cursor.row, count);
        }
    }

    /// Limits scrolling to some lines and moves the cursor home.
    pub(crate) fn set_scroll_region(&mut self, top: usize, bottom: usize) {
        let bottom: usize = bottom.min(self.rows - 1);
        if top < bottom {
            self.top = top;
            self.bottom = bottom;
            self.move_to(0, 0);
        }
    }

    /// Empties the columns of a line between `start` and `end`.
    pub(crate) fn erase(&mut self, row: usize, start: usize, end: usize) {
        let end: usize = end.min(self.columns);
        let start: usize = start.min(end);
        self.split_wide(row, start);
        self.split_wide(row, end);
        let blank: Cell = Cell::blank(self.cursor.style.background);
        self.lines[row][start..end].fill(blank);
    }

    /// Erases part of the current line: after, before or all of it.
    pub(crate) fn erase_in_line(&mut self, mode: usize) {
        let column: usize = self.cursor.column.min(self.columns - 1);
        match mode {
            0 => self.erase(self.cursor.row, column, self.columns),
            1 => self.erase(self.cursor.row, 0, column + 1),
            _ => self.erase(self.cursor.row, 0, self.columns),
        }
    }

    /// Erases part of the screen: after, before or all of it.
    pub(crate) fn erase_in_screen(&mut self, mode: usize) {
        let rows: std::ops::Range<usize> = match mode {
            0 => self.cursor.row + 1..self.rows,
            1 => 0..self.cursor.row,
            _ => 0..self.rows,
        };
        for row in rows {
            self.erase(row, 0, self.columns);
        }
        if mode < 2 {
            self.erase_in_line(mode);
        }
    }

    /// Removes characters at the cursor, moving the rest of the line left.
    pub(crate) fn delete_characters(&mut self, count: usize) {
        let column: usize = self.cursor.column.min(self.columns - 1);
        let end: usize = (column + count).min(self.columns);
        self.split_wide(self.cursor.row, column);
        self.split_wide(self.cursor.row, end);
        let blank: Cell = Cell::blank(self.cursor.style.background);
        let line: &mut Vec<Cell> = &mut self.lines[self.cursor.row];
        line.drain(column..end);
        line.resize(self.columns, blank);
    }

    /// Adds spaces at the cursor, moving the rest of the line right.
    pub(crate) fn insert_characters(&mut self, count: usize) {
        let column: usize = self.cursor.column.min(self.columns - 1);
        let count: usize = count.min(self.columns - column);
        self.split_wide(self.cursor.row, column);
        self.split_wide(self.cursor.row, self.columns - count);
        let blank: Cell = Cell::blank(self.cursor.style.background);
        let line: &mut Vec<Cell> = &mut self.lines[self.cursor.row];
        line.splice(column..column, std::iter::repeat_n(blank, count));
        line.truncate(self.columns);
    }

    /// Writes again the character written last.
    pub(crate) fn repeat_previous(&mut self, count: usize) {
        let Some(character) = self.previous_cell().map(|cell: &mut Cell| cell.character) else {
            return;
        };
        for _ in 0..count.min(self.columns * self.rows) {
            self.write(character);
        }
    }

    /// Remembers the cursor.
    pub(crate) fn save_cursor(&mut self) {
        self.saved_cursor = self.cursor;
    }

    /// Returns to the remembered cursor.
    pub(crate) fn restore_cursor(&mut self) {
        self.cursor = self.saved_cursor;
        self.move_to(self.cursor.column, self.cursor.row);
    }

    /// Switches to the empty screen that full screen programs use.
    pub(crate) fn enter_alternate(&mut self) {
        if self.main_lines.is_none() {
            let empty: Lines = blank_lines(self.columns, self.rows);
            self.main_lines = Some(std::mem::replace(&mut self.lines, empty));
            self.view_offset = 0;
        }
    }

    /// Returns to the screen of the shell.
    pub(crate) fn leave_alternate(&mut self) {
        if let Some(main_lines) = self.main_lines.take() {
            self.lines = main_lines;
            self.top = 0;
            self.bottom = self.rows - 1;
        }
    }

    /// Returns to the state of a new screen.
    pub(crate) fn reset(&mut self) {
        let mut history: History = std::mem::take(&mut self.history);
        history.clear();
        *self = Self::new(self.columns, self.rows);
        self.history = history;
    }
}

/// Empty lines with the default colors.
fn blank_lines(columns: usize, rows: usize) -> Lines {
    vec![vec![Cell::blank(Color::Default); columns]; rows]
}

/// Cuts or extends lines to a size.
fn resize_lines(lines: &mut Lines, columns: usize, rows: usize) {
    lines.resize(rows, Vec::new());
    for line in lines {
        line.resize(columns, Cell::blank(Color::Default));
    }
}
