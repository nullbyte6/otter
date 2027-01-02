//! A console that Windows started elsewhere and handed over to be shown here.

use std::fs::File;
use std::io::{self, PipeReader, PipeWriter, Write};
use std::os::windows::io::{AsRawHandle, OwnedHandle};

use windows_sys::Win32::System::Threading::{INFINITE, WaitForSingleObject};

/// Number that asks a console host to change its size.
const RESIZE_SIGNAL: u16 = 8;

/// The ends that the terminal keeps of a handed over console: where it types, where it
/// reads, where it asks for another size, and the process that hosts the console.
pub struct Handoff {
    pub input: PipeWriter,
    pub output: PipeReader,
    pub signal: OwnedHandle,
    pub host: OwnedHandle,
    pub title: String,
}

/// Tells the console host the new size of the screen.
pub(crate) fn resize(signal: &File, columns: u16, rows: u16) -> io::Result<()> {
    let message: Vec<u8> = [RESIZE_SIGNAL, columns, rows]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    let mut signal: &File = signal;
    signal.write_all(&message)
}

/// Waits until the console host ends, which it does after its last program.
pub(crate) fn wait(host: &OwnedHandle) {
    unsafe {
        WaitForSingleObject(host.as_raw_handle(), INFINITE);
    }
}
