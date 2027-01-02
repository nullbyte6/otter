//! A shell running inside a Windows pseudoconsole, or a console handed over by Windows.

use std::ffi::OsString;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use portable_pty::{
    Child, ChildKiller, CommandBuilder, MasterPty, PtyPair, PtySize, native_pty_system,
};
use vte::Parser;

use crate::block::Record;
use crate::handoff::{self, Handoff};
use crate::screen::{Screen, Snapshot};
use crate::view::Position;

/// Bytes read from the shell at once.
const READ_SIZE: usize = 64 * 1024;

/// Failure while starting or resizing a session.
type Failure = Box<dyn std::error::Error + Send + Sync>;

/// What a session runs: a program with its arguments, in a folder or, without one, in the
/// folder of the caller. The added folder goes at the end of its `PATH`.
pub struct Launch {
    pub program: String,
    pub arguments: Vec<String>,
    pub folder: Option<PathBuf>,
    pub added_path: Option<PathBuf>,
}

/// What the size of a session is told to, and what ends its programs.
enum Console {
    /// A pseudoconsole that the session created.
    Own {
        master: Box<dyn MasterPty + Send>,
        killer: Box<dyn ChildKiller + Send + Sync>,
    },
    /// A handed over console, which ends its programs when its signal pipe closes.
    Handed { signal: File },
}

/// A running shell and the screen that it draws.
pub struct Session {
    console: Console,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    screen: Arc<Mutex<Screen>>,
}

impl Session {
    /// Starts the shell.
    ///
    /// `on_change` runs after the shell draws and `on_exit` after it ends, both on other threads.
    pub fn start(
        launch: &Launch,
        columns: usize,
        rows: usize,
        on_change: impl Fn() + Send + 'static,
        on_exit: impl FnOnce() + Send + 'static,
    ) -> Result<Self, Failure> {
        let pair: PtyPair = native_pty_system().openpty(pty_size(columns, rows))?;
        let mut command: CommandBuilder = CommandBuilder::new(&launch.program);
        command.args(&launch.arguments);
        match &launch.folder {
            Some(folder) => command.cwd(folder),
            None => command.cwd(std::env::current_dir()?),
        }
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        if let Some(folder) = &launch.added_path {
            add_to_path(&mut command, folder);
        }
        let mut child: Box<dyn Child + Send + Sync> = pair.slave.spawn_command(command)?;
        let killer: Box<dyn ChildKiller + Send + Sync> = child.clone_killer();
        let reader: Box<dyn Read + Send> = pair.master.try_clone_reader()?;
        let writer: Box<dyn Write + Send> = pair.master.take_writer()?;
        let console: Console = Console::Own {
            master: pair.master,
            killer,
        };
        let session: Self = Self::connect(console, reader, writer, columns, rows, on_change);
        thread::spawn(move || {
            let _ = child.wait();
            on_exit();
        });
        Ok(session)
    }

    /// Shows a console that Windows handed over, with the same callbacks as `start`.
    pub fn adopt(
        handoff: Handoff,
        columns: usize,
        rows: usize,
        on_change: impl Fn() + Send + 'static,
        on_exit: impl FnOnce() + Send + 'static,
    ) -> Result<Self, Failure> {
        let console: Console = Console::Handed {
            signal: File::from(handoff.signal),
        };
        let reader: Box<dyn Read + Send> = Box::new(handoff.output);
        let writer: Box<dyn Write + Send> = Box::new(handoff.input);
        let session: Self = Self::connect(console, reader, writer, columns, rows, on_change);
        lock(&session.screen).title = handoff.title;
        session.resize(columns, rows)?;
        let host: std::os::windows::io::OwnedHandle = handoff.host;
        thread::spawn(move || {
            handoff::wait(&host);
            on_exit();
        });
        Ok(session)
    }

    /// Draws on a new screen what a console writes, on another thread.
    fn connect(
        console: Console,
        reader: Box<dyn Read + Send>,
        writer: Box<dyn Write + Send>,
        columns: usize,
        rows: usize,
        on_change: impl Fn() + Send + 'static,
    ) -> Self {
        let writer: Arc<Mutex<Box<dyn Write + Send>>> = Arc::new(Mutex::new(writer));
        let screen: Arc<Mutex<Screen>> = Arc::new(Mutex::new(Screen::new(columns, rows)));
        let shared_screen: Arc<Mutex<Screen>> = Arc::clone(&screen);
        let shared_writer: Arc<Mutex<Box<dyn Write + Send>>> = Arc::clone(&writer);
        thread::spawn(move || read_output(reader, &shared_screen, &shared_writer, on_change));
        Self {
            console,
            writer,
            screen,
        }
    }

    /// Sends typed input to the shell and returns the view to the present.
    pub fn send(&self, input: &[u8]) {
        if !input.is_empty() {
            {
                let mut screen: MutexGuard<'_, Screen> = lock(&self.screen);
                screen.view_offset = 0;
                screen.clear_block();
            }
            write_input(&self.writer, input);
        }
    }

    /// Sends text as pasted, without the escapes that could pass for sequences.
    pub fn paste(&self, text: &str) {
        let text: String = text
            .replace("\r\n", "\r")
            .replace('\n', "\r")
            .replace('\x1b', "");
        if lock(&self.screen).bracketed_paste {
            self.send(format!("\x1b[200~{text}\x1b[201~").as_bytes());
        } else {
            self.send(text.as_bytes());
        }
    }

    /// Whether pasted text would run, line by line, because the running program does not
    /// ask to receive it as one piece.
    pub fn paste_runs_lines(&self, text: &str) -> bool {
        text.contains(['\r', '\n']) && !lock(&self.screen).bracketed_paste
    }

    /// Follows the mouse wheel, some lines towards the past or, when negative, the present.
    ///
    /// Full screen programs keep no history, so they receive arrows instead.
    pub fn scroll(&self, lines: isize) {
        let (alternate, application_cursor): (bool, bool) = {
            let mut screen: MutexGuard<'_, Screen> = lock(&self.screen);
            screen.scroll_view(lines);
            (screen.is_alternate(), screen.application_cursor_keys())
        };
        if alternate {
            let letter: char = if lines > 0 { 'A' } else { 'B' };
            let introducer: char = if application_cursor { 'O' } else { '[' };
            let arrow: String = format!("\x1b{introducer}{letter}");
            write_input(&self.writer, arrow.repeat(lines.unsigned_abs()).as_bytes());
        }
    }

    /// Text from one cell to another, both included.
    pub fn text_between(&self, start: Position, end: Position) -> String {
        lock(&self.screen).text_between(start, end)
    }

    /// Places of the history and the screen where a text appears, from the oldest.
    pub fn find(&self, query: &str) -> Vec<(Position, Position)> {
        lock(&self.screen).find(query)
    }

    /// Moves the view so that a line is seen.
    pub fn reveal(&self, line: usize) {
        lock(&self.screen).reveal(line);
    }

    /// Selects the previous command, or the next one when `forwards`.
    pub fn select_block(&self, forwards: bool) {
        lock(&self.screen).select_block(forwards);
    }

    /// Ends the selection of a command.
    pub fn clear_block(&self) {
        lock(&self.screen).clear_block();
    }

    /// Ends the selection and returns the view to the present.
    pub fn leave_block(&self) {
        lock(&self.screen).leave_block();
    }

    /// Hides the output of the selected command, or shows it again.
    pub fn toggle_fold(&self) {
        lock(&self.screen).toggle_fold();
    }

    /// Whether a command is selected.
    pub fn has_selected_block(&self) -> bool {
        lock(&self.screen).has_selected_block()
    }

    /// Whether a command has started and not ended.
    pub fn is_busy(&self) -> bool {
        lock(&self.screen).is_busy()
    }

    /// The text of the selected command.
    pub fn selected_command(&self) -> Option<String> {
        lock(&self.screen).selected_command()
    }

    /// What the selected command wrote, if it wrote anything.
    pub fn selected_output(&self) -> Option<String> {
        lock(&self.screen).selected_output()
    }

    /// Whether the shell has written anything on the screen.
    pub fn has_drawn(&self) -> bool {
        lock(&self.screen).has_drawn()
    }

    /// What the last command that ended wrote, if the shell marks its commands.
    pub fn last_output(&self) -> Option<String> {
        lock(&self.screen).last_output()
    }

    /// Takes the records of the commands that ended since the last call.
    pub fn take_finished(&self) -> Vec<Record> {
        std::mem::take(&mut lock(&self.screen).finished)
    }

    /// Reveals the secret under a position, or hides it again, if there is one.
    pub fn toggle_secret(&self, position: Position) -> bool {
        lock(&self.screen).toggle_secret(position)
    }

    /// Whether a full screen program, such as an editor, is running.
    pub fn is_full_screen(&self) -> bool {
        lock(&self.screen).is_alternate()
    }

    /// Title that the running program gave, empty when it gave none.
    pub fn title(&self) -> String {
        lock(&self.screen).title.clone()
    }

    /// Changes the size of the screen and tells the shell.
    pub fn resize(&self, columns: usize, rows: usize) -> Result<(), Failure> {
        lock(&self.screen).resize(columns, rows);
        let size: PtySize = pty_size(columns, rows);
        match &self.console {
            Console::Own { master, .. } => master.resize(size)?,
            Console::Handed { signal } => handoff::resize(signal, size.cols, size.rows)?,
        }
        Ok(())
    }

    /// Whether the running program asked for the other sequences of the arrows.
    pub fn application_cursor_keys(&self) -> bool {
        lock(&self.screen).application_cursor_keys()
    }

    /// Copies what the screen shows, masking the secrets when `hide_secrets`.
    pub fn snapshot(&self, hide_secrets: bool) -> Snapshot {
        lock(&self.screen).snapshot(hide_secrets)
    }
}

impl Drop for Session {
    /// Ends the shell together with its session.
    fn drop(&mut self) {
        if let Console::Own { killer, .. } = &mut self.console {
            let _ = killer.kill();
        }
    }
}

/// Puts a folder after the ones where a command looks for programs, so that it hides none.
fn add_to_path(command: &mut CommandBuilder, folder: &Path) {
    let mut path: OsString = command.get_env("PATH").unwrap_or_default().to_os_string();
    path.push(";");
    path.push(folder);
    command.env("PATH", path);
}

/// Size of the pseudoconsole for a grid.
fn pty_size(columns: usize, rows: usize) -> PtySize {
    PtySize {
        cols: u16::try_from(columns).unwrap_or(u16::MAX),
        rows: u16::try_from(rows).unwrap_or(u16::MAX),
        pixel_width: 0,
        pixel_height: 0,
    }
}

/// Draws the output of the shell on the screen until the pipe closes.
fn read_output(
    mut reader: Box<dyn Read + Send>,
    screen: &Mutex<Screen>,
    writer: &Mutex<Box<dyn Write + Send>>,
    on_change: impl Fn(),
) {
    let mut parser: Parser = Parser::new();
    let mut buffer: Vec<u8> = vec![0; READ_SIZE];
    loop {
        let length: usize = match reader.read(&mut buffer) {
            Ok(0) | Err(_) => return,
            Ok(length) => length,
        };
        let replies: Vec<u8> = {
            let mut screen: MutexGuard<'_, Screen> = lock(screen);
            parser.advance(&mut *screen, &buffer[..length]);
            screen.take_replies()
        };
        write_input(writer, &replies);
        on_change();
    }
}

/// Writes to the shell. A failure means that it already ended, which `on_exit` reports.
fn write_input(writer: &Mutex<Box<dyn Write + Send>>, input: &[u8]) {
    let mut writer: MutexGuard<'_, Box<dyn Write + Send>> = lock(writer);
    let _ = writer.write_all(input).and_then(|()| writer.flush());
}

/// Locks a mutex, even if another thread panicked while holding it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
