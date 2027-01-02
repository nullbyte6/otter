//! Otter without a window, started with Windows so that the global shortcut also works
//! while no Otter is open. It brings an open window to the front or else opens one.

use std::ffi::{OsString, c_void};
use std::fs;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::winit_030::winit::window::Window as WinitWindow;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM,
};
use windows::Win32::Security::TOKEN_ALL_ACCESS;
use windows::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetPropW, IsIconic, SW_RESTORE, SetForegroundWindow, SetPropW, ShowWindow,
};
use windows_core::{BOOL, PCWSTR, w};
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

use crate::elevation;
use crate::hotkey;
use crate::settings::Settings;

/// The argument that starts Otter without a window.
const ARGUMENT: &str = "--background";

/// Where Windows reads what to start when the user signs in.
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Value of Otter in that key.
const RUN_VALUE: &str = "Otter";

/// Property that tells the windows of Otter apart from the others.
const WINDOW_MARK: PCWSTR = w!("OtterWindow");

/// Time between two looks at the settings, the registry and the executable.
const CHECK_INTERVAL: Duration = Duration::from_secs(2);

/// Time that a window takes to appear, during which another one is not opened.
const OPENING_TIME: Duration = Duration::from_secs(3);

/// When the last window was opened.
static OPENED: Mutex<Option<Instant>> = Mutex::new(None);

/// Whether Otter starts with Windows to watch for the shortcut.
pub fn is_enabled() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN_KEY)
        .and_then(|key: RegKey| key.get_value::<String, _>(RUN_VALUE))
        .is_ok()
}

/// Turns the watching on, starting it now, or off, which the one running notices.
pub fn toggle() -> io::Result<()> {
    if is_enabled() {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN_KEY, winreg::enums::KEY_SET_VALUE)?
            .delete_value(RUN_VALUE)
    } else {
        register()?;
        start()
    }
}

/// Points what is registered to this executable and makes sure that it is running.
pub fn refresh() {
    if is_enabled()
        && let Err(error) = register().and_then(|()| start())
    {
        eprintln!("Otter could not watch for its shortcut while closed: {error}");
    }
}

/// Marks a window as one of Otter, for the watcher to find it.
pub fn mark(window: &WinitWindow) {
    if let Ok(handle) = window.window_handle()
        && let RawWindowHandle::Win32(raw) = handle.as_raw()
    {
        let window: HWND = HWND(raw.hwnd.get() as *mut c_void);
        if let Err(error) = unsafe { SetPropW(window, WINDOW_MARK, Some(HANDLE(window.0))) } {
            eprintln!("Otter could not mark its window: {error}");
        }
    }
}

/// Watches for the shortcut until it is turned off. There is only one watcher, and a new
/// executable put in the place of this one takes over from it.
pub fn listen() {
    let Ok(only) = (unsafe { CreateMutexW(None, false, w!("Local\\OtterListener")) }) else {
        return;
    };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return;
    }
    let lock: usize = only.0 as usize;
    thread::spawn(move || follow_changes(lock));
    hotkey::listen(Settings::read().global_shortcut, || {
        thread::spawn(show_otter);
    });
}

/// Writes this executable as what Windows starts.
fn register() -> io::Result<()> {
    let executable: PathBuf = std::env::current_exe()?;
    let command: String = format!("\"{}\" {ARGUMENT}", executable.display());
    RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(RUN_KEY)?
        .0
        .set_value(RUN_VALUE, &command)
}

/// Starts the watcher, unless this Otter is elevated, as the watcher and the windows it
/// opens would then be too. It starts at the next sign in instead.
fn start() -> io::Result<()> {
    if elevation::is_elevated() {
        return Ok(());
    }
    Command::new(std::env::current_exe()?)
        .arg(ARGUMENT)
        .spawn()
        .map(drop)
}

/// Takes a newly chosen shortcut, ends when turned off and hands over to a new executable.
fn follow_changes(lock: usize) {
    let executable: Option<PathBuf> = std::env::current_exe().ok();
    let original: Option<(SystemTime, u64)> = executable.as_deref().and_then(stamp);
    loop {
        thread::sleep(CHECK_INTERVAL);
        if !is_enabled() {
            std::process::exit(0);
        }
        hotkey::use_shortcut(Settings::read().global_shortcut);
        let current: Option<(SystemTime, u64)> = executable.as_deref().and_then(stamp);
        if current.is_some() && current != original {
            let _ = unsafe { CloseHandle(HANDLE(lock as *mut c_void)) };
            if let Err(error) = start() {
                eprintln!("Otter could not restart its watcher: {error}");
            }
            std::process::exit(0);
        }
    }
}

/// When a file was written and how long it is.
fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let metadata: fs::Metadata = fs::metadata(path).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

/// Brings an open window of Otter to the front, or opens one.
fn show_otter() {
    match open_window() {
        Some(window) => unsafe {
            if IsIconic(window).as_bool() {
                let _ = ShowWindow(window, SW_RESTORE);
            }
            let _ = SetForegroundWindow(window);
        },
        None => open_new(),
    }
}

/// The frontmost window of Otter, if there is one.
fn open_window() -> Option<HWND> {
    let mut found: HWND = HWND::default();
    let result: LPARAM = LPARAM(&raw mut found as isize);
    let _ = unsafe { EnumWindows(Some(find_marked), result) };
    Some(found).filter(|window: &HWND| !window.is_invalid())
}

/// Stops the listing of windows at the first one of Otter, which it keeps.
unsafe extern "system" fn find_marked(window: HWND, result: LPARAM) -> BOOL {
    let marked: bool = !unsafe { GetPropW(window, WINDOW_MARK) }.is_invalid();
    if marked {
        unsafe { *(result.0 as *mut HWND) = window };
    }
    BOOL::from(!marked)
}

/// Starts a new Otter with the environment that the user has now, not the one from when
/// the watcher started.
fn open_new() {
    let mut opened: std::sync::MutexGuard<'_, Option<Instant>> =
        OPENED.lock().unwrap_or_else(PoisonError::into_inner);
    if opened.is_some_and(|when: Instant| when.elapsed() < OPENING_TIME) {
        return;
    }
    let started: io::Result<()> = std::env::current_exe().and_then(|executable: PathBuf| {
        let mut command: Command = Command::new(executable);
        if let Some(variables) = current_environment() {
            command.env_clear().envs(variables);
        }
        command.spawn().map(drop)
    });
    match started {
        Ok(()) => *opened = Some(Instant::now()),
        Err(error) => eprintln!("Otter could not open: {error}"),
    }
}

/// The variables that a program started by the user gets now.
fn current_environment() -> Option<Vec<(OsString, OsString)>> {
    let mut token: HANDLE = HANDLE::default();
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_ALL_ACCESS, &mut token) }.ok()?;
    let mut block: *mut c_void = std::ptr::null_mut();
    let created: windows_core::Result<()> =
        unsafe { CreateEnvironmentBlock(&mut block, Some(token), false) };
    let _ = unsafe { CloseHandle(token) };
    created.ok()?;
    let variables: Vec<(OsString, OsString)> = unsafe { read_block(block.cast()) };
    let _ = unsafe { DestroyEnvironmentBlock(block) };
    Some(variables)
}

/// Splits a block of `name=value` texts, each ended by a zero and the last one by two.
unsafe fn read_block(mut text: *const u16) -> Vec<(OsString, OsString)> {
    let mut variables: Vec<(OsString, OsString)> = Vec::new();
    loop {
        let mut length: usize = 0;
        while unsafe { *text.add(length) } != 0 {
            length += 1;
        }
        if length == 0 {
            return variables;
        }
        let entry: &[u16] = unsafe { std::slice::from_raw_parts(text, length) };
        if let Some(equals) = entry.iter().position(|unit: &u16| *unit == u16::from(b'='))
            && equals > 0
        {
            variables.push((
                OsString::from_wide(&entry[..equals]),
                OsString::from_wide(&entry[equals + 1..]),
            ));
        }
        text = unsafe { text.add(length + 1) };
    }
}
