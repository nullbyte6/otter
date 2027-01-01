//! A shell running inside a Windows pseudoconsole.

use std::io::{Read, Write};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use portable_pty::{Child, CommandBuilder, MasterPty, PtyPair, PtySize, native_pty_system};
use vte::Parser;

use crate::screen::{Screen, Snapshot};

/// Program that a session runs.
const SHELL: &str = "powershell.exe";

/// Bytes read from the shell at once.
const READ_SIZE: usize = 4096;

/// Failure while starting or resizing a session.
type Failure = Box<dyn std::error::Error + Send + Sync>;

/// A running shell and the screen that it draws.
pub struct Session {
    master: Box<dyn MasterPty + Send>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    screen: Arc<Mutex<Screen>>,
}

impl Session {
    /// Starts the shell.
    ///
    /// `on_change` runs after the shell draws and `on_exit` after it ends, both on other threads.
    pub fn start(
        columns: usize,
        rows: usize,
        on_change: impl Fn() + Send + 'static,
        on_exit: impl FnOnce() + Send + 'static,
    ) -> Result<Self, Failure> {
        let pair: PtyPair = native_pty_system().openpty(pty_size(columns, rows))?;
        let mut command: CommandBuilder = CommandBuilder::new(SHELL);
        command.cwd(std::env::current_dir()?);
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        let mut child: Box<dyn Child + Send + Sync> = pair.slave.spawn_command(command)?;
        let reader: Box<dyn Read + Send> = pair.master.try_clone_reader()?;
        let writer: Arc<Mutex<Box<dyn Write + Send>>> =
            Arc::new(Mutex::new(pair.master.take_writer()?));
        let screen: Arc<Mutex<Screen>> = Arc::new(Mutex::new(Screen::new(columns, rows)));

        let shared_screen: Arc<Mutex<Screen>> = Arc::clone(&screen);
        let shared_writer: Arc<Mutex<Box<dyn Write + Send>>> = Arc::clone(&writer);
        thread::spawn(move || read_output(reader, &shared_screen, &shared_writer, on_change));
        thread::spawn(move || {
            let _ = child.wait();
            on_exit();
        });

        Ok(Self {
            master: pair.master,
            writer,
            screen,
        })
    }

    /// Sends typed input to the shell.
    pub fn send(&self, input: &[u8]) {
        write_input(&self.writer, input);
    }

    /// Changes the size of the screen and tells the shell.
    pub fn resize(&self, columns: usize, rows: usize) -> Result<(), Failure> {
        lock(&self.screen).resize(columns, rows);
        self.master.resize(pty_size(columns, rows))?;
        Ok(())
    }

    /// Whether the running program asked for the other sequences of the arrows.
    pub fn application_cursor_keys(&self) -> bool {
        lock(&self.screen).application_cursor_keys()
    }

    /// Copies what the screen shows.
    pub fn snapshot(&self) -> Snapshot {
        lock(&self.screen).snapshot()
    }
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
    let mut buffer: [u8; READ_SIZE] = [0; READ_SIZE];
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
