//! Running as administrator: whether Otter does, and starting it again so that it does.

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};

use windows::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows_core::{HSTRING, w};

/// The largest code of `ShellExecuteW` that means it failed.
const LAST_SHELL_ERROR: usize = 32;

/// Whether this Otter, and so its shells, has the rights of an administrator.
pub fn is_elevated() -> bool {
    unsafe { IsUserAnAdmin() }.as_bool()
}

/// Starts this executable as administrator, once the user accepts the question of Windows.
pub fn start_elevated(arguments: &[OsString]) -> io::Result<()> {
    let executable: HSTRING = HSTRING::from(std::env::current_exe()?.as_os_str());
    let folder: HSTRING = HSTRING::from(std::env::current_dir()?.as_os_str());
    let line: HSTRING = HSTRING::from(command_line(arguments).as_os_str());
    let started: usize = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            &executable,
            &line,
            &folder,
            SW_SHOWNORMAL,
        )
    }
    .0 as usize;
    if started > LAST_SHELL_ERROR {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// The arguments as one text that Windows splits back into the same ones.
fn command_line(arguments: &[OsString]) -> OsString {
    let quoted: Vec<OsString> = arguments
        .iter()
        .map(|argument: &OsString| quoted(argument))
        .collect();
    quoted.join(OsStr::new(" "))
}

/// An argument between quotes. The backslashes before a quote, its own or the closing one,
/// are doubled, and its own quotes are escaped.
fn quoted(argument: &OsStr) -> OsString {
    const QUOTE: u16 = b'"' as u16;
    const BACKSLASH: u16 = b'\\' as u16;
    let mut text: Vec<u16> = vec![QUOTE];
    let mut backslashes: usize = 0;
    for unit in argument.encode_wide() {
        if unit == QUOTE {
            text.extend(std::iter::repeat_n(BACKSLASH, backslashes + 1));
        }
        backslashes = if unit == BACKSLASH {
            backslashes + 1
        } else {
            0
        };
        text.push(unit);
    }
    text.extend(std::iter::repeat_n(BACKSLASH, backslashes));
    text.push(QUOTE);
    OsString::from_wide(&text)
}
