//! Win+O, which brings Otter to the front from any window. Windows keeps that shortcut
//! for itself and does not let it be registered, so the keyboard is watched for it.

use std::sync::OnceLock;
use std::thread;

use slint::winit_030::WinitWindowAccessor;
use slint::winit_030::winit::window::Window as WinitWindow;
use slint::{ComponentHandle, Weak};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT, MSG, SetWindowsHookExW,
    WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN,
};

use crate::AppWindow;

/// The key pressed with Windows.
const KEY: u32 = b'O' as u32;

/// A key that means nothing to any program.
const UNUSED_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

/// What the shortcut does, reached from the hook.
static ACTION: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Brings the window to the front whenever Win+O is pressed, while Otter runs.
pub fn connect(window: &AppWindow) {
    let weak: Weak<AppWindow> = window.as_weak();
    let _ = ACTION.set(Box::new(move || {
        let _ = weak.upgrade_in_event_loop(|window: AppWindow| {
            window.window().with_winit_window(|shown: &WinitWindow| {
                shown.set_minimized(false);
                shown.focus_window();
            });
        });
    }));
    thread::spawn(watch_keyboard);
}

/// Installs the hook and serves it, which takes a thread that reads its messages.
fn watch_keyboard() {
    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), None, 0) };
    if let Err(error) = hook {
        eprintln!("Otter could not watch for Win+O: {error}");
        return;
    }
    let mut message: MSG = MSG::default();
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {}
}

/// Keeps Win+O for Otter and lets every other key pass.
unsafe extern "system" fn on_key(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    let pressed: bool = code == HC_ACTION as i32
        && [WM_KEYDOWN, WM_SYSKEYDOWN].contains(&(message.0 as u32))
        && unsafe { (*(data.0 as *const KBDLLHOOKSTRUCT)).vkCode } == KEY;
    if pressed && is_windows_alone() {
        press_unused_key();
        if let Some(action) = ACTION.get() {
            action();
        }
        return LRESULT(1);
    }
    unsafe { CallNextHookEx(None, code, message, data) }
}

/// Whether the Windows key is held, without other modifiers.
fn is_windows_alone() -> bool {
    let is_held = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0;
    (is_held(VK_LWIN) || is_held(VK_RWIN))
        && ![VK_CONTROL, VK_MENU, VK_SHIFT].into_iter().any(is_held)
}

/// Types a key without meaning. It keeps the Start menu from opening when the Windows key
/// is released, and lets Otter take the focus as the last program that sent input.
fn press_unused_key() {
    let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: UNUSED_KEY,
                dwFlags: flags,
                ..KEYBDINPUT::default()
            },
        },
    };
    let inputs: [INPUT; 2] = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    unsafe {
        SendInput(&inputs, size_of::<INPUT>() as i32);
    }
}
