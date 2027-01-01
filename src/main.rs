//! Otter, a terminal emulator for Windows.

#![windows_subsystem = "windows"]

mod colors;
mod keyboard;
mod layout;
mod quads;
mod renderer;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use keyboard::Modifiers;
use layout::CellSize;
use otter_core::{CursorShape, Session, Snapshot};
use renderer::Renderer;
use slint::wgpu_30::WGPUConfiguration;
use slint::{ComponentHandle, GraphicsAPI, RenderingState, SharedString, Weak};

slint::include_modules!();

/// Failure that stops Otter.
type Failure = Box<dyn std::error::Error>;

/// What exists once the graphics device is ready.
struct Terminal {
    renderer: Renderer,
    session: Session,
    size: (usize, usize),
}

/// Terminal shared by the callbacks of the window.
type Shared = Rc<RefCell<Option<Terminal>>>;

/// Opens the window and runs until the shell ends or the window closes.
fn main() -> Result<(), Failure> {
    slint::BackendSelector::new()
        .require_wgpu_30(WGPUConfiguration::default())
        .select()?;
    let window: AppWindow = AppWindow::new()?;
    let terminal: Shared = Rc::new(RefCell::new(None));
    let pending: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));

    connect_keyboard(&window, &terminal);
    connect_drawing(&window, &terminal, &pending);
    start_on_setup(&window, &terminal, &pending)?;

    window.run()?;
    Ok(())
}

/// Sends what is typed to the shell.
fn connect_keyboard(window: &AppWindow, terminal: &Shared) {
    let terminal: Shared = Rc::clone(terminal);
    window.on_key_typed(
        move |text: SharedString, control: bool, alt: bool, shift: bool| {
            if let Some(terminal) = terminal.borrow().as_ref() {
                let modifiers: Modifiers = Modifiers {
                    control,
                    alt,
                    shift,
                };
                let application_cursor: bool = terminal.session.application_cursor_keys();
                terminal
                    .session
                    .send(&keyboard::encode(&text, modifiers, application_cursor));
            }
        },
    );
}

/// Redraws when the shell draws or the window changes size.
fn connect_drawing(window: &AppWindow, terminal: &Shared, pending: &Arc<AtomicBool>) {
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    let flag: Arc<AtomicBool> = Arc::clone(pending);
    window.on_refresh(move || {
        flag.store(false, Ordering::SeqCst);
        if let (Some(window), Some(terminal)) = (weak.upgrade(), shared.borrow_mut().as_mut()) {
            draw(&window, terminal);
        }
    });

    let weak: Weak<AppWindow> = window.as_weak();
    window.on_resized(move || {
        if let Some(window) = weak.upgrade() {
            window.invoke_refresh();
        }
    });
}

/// Starts the shell as soon as Slint hands over its graphics device.
fn start_on_setup(
    window: &AppWindow,
    terminal: &Shared,
    pending: &Arc<AtomicBool>,
) -> Result<(), Failure> {
    let weak: Weak<AppWindow> = window.as_weak();
    let terminal: Shared = Rc::clone(terminal);
    let pending: Arc<AtomicBool> = Arc::clone(pending);
    window.window().set_rendering_notifier(
        move |state: RenderingState, api: &GraphicsAPI<'_>| {
            let (RenderingState::RenderingSetup, GraphicsAPI::WGPU30 { device, queue, .. }) =
                (state, api)
            else {
                return;
            };
            let renderer: Renderer = Renderer::new(device.clone(), queue.clone());
            match start_session(weak.clone(), Arc::clone(&pending)) {
                Ok(session) => {
                    *terminal.borrow_mut() = Some(Terminal {
                        renderer,
                        session,
                        size: (80, 24),
                    });
                    request_refresh(&weak, &pending);
                }
                Err(error) => {
                    eprintln!("Otter could not start the shell: {error}");
                    let _ = slint::quit_event_loop();
                }
            }
        },
    )?;
    Ok(())
}

/// Starts a shell that asks the window to redraw and closes it on exit.
fn start_session(weak: Weak<AppWindow>, pending: Arc<AtomicBool>) -> Result<Session, Failure> {
    let session: Session = Session::start(
        80,
        24,
        move || request_refresh(&weak, &pending),
        || {
            let _ = slint::quit_event_loop();
        },
    )
    .map_err(|error: Box<dyn std::error::Error + Send + Sync>| error.to_string())?;
    Ok(session)
}

/// Asks for one redraw on the interface thread, unless one is already waiting.
fn request_refresh(weak: &Weak<AppWindow>, pending: &AtomicBool) {
    if !pending.swap(true, Ordering::SeqCst) {
        let _ = weak.upgrade_in_event_loop(|window: AppWindow| window.invoke_refresh());
    }
}

/// Fits the grid to the window and shows the screen of the shell.
fn draw(window: &AppWindow, terminal: &mut Terminal) {
    let scale: f32 = window.window().scale_factor();
    let pixels: slint::PhysicalSize = window.window().size();
    if pixels.width == 0 || pixels.height == 0 {
        return;
    }
    let cell: CellSize = terminal.renderer.cell();
    fit_grid(terminal, pixels, scale);

    let snapshot: Snapshot = terminal.session.snapshot();
    match terminal
        .renderer
        .draw(&snapshot.lines, pixels.width, pixels.height, scale)
    {
        Ok(picture) => window.set_picture(picture),
        Err(error) => eprintln!("Otter could not draw: {error}"),
    }
    show_cursor(window, &snapshot, cell);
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

/// Resizes the shell when the number of cells that fit changes.
fn fit_grid(terminal: &mut Terminal, pixels: slint::PhysicalSize, scale: f32) {
    let cell: CellSize = terminal.renderer.cell();
    let columns: usize = (pixels.width as f32 / scale / cell.width).max(1.0) as usize;
    let rows: usize = (pixels.height as f32 / scale / cell.height).max(1.0) as usize;
    if (columns, rows) == terminal.size {
        return;
    }
    match terminal.session.resize(columns, rows) {
        Ok(()) => terminal.size = (columns, rows),
        Err(error) => eprintln!("Otter could not resize the shell: {error}"),
    }
}
