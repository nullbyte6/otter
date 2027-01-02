//! The global shortcut, Win+Enter unless another is chosen, which brings Otter to the front
//! from any window. Windows keeps many shortcuts for itself and does not let them be
//! registered, so the keyboard is watched for it, also while a new one is being chosen.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread;

use serde::{Deserialize, Serialize};
use slint::winit_030::WinitWindowAccessor;
use slint::winit_030::winit::window::Window as WinitWindow;
use slint::{ComponentHandle, Weak};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, MAPVK_VK_TO_CHAR, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_CONTROL,
    VK_ESCAPE, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RETURN, VK_RMENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, HC_ACTION,
    KBDLLHOOKSTRUCT, MSG, SetWindowsHookExW, WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN,
};

use crate::settings::Settings;
use crate::{AppWindow, GlobalShortcut};

/// A key that means nothing to any program.
const UNUSED_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

/// A key with the modifiers that are held with it.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Shortcut {
    pub windows: bool,
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: u16,
}

impl Default for Shortcut {
    /// Win+Enter.
    fn default() -> Self {
        Self {
            windows: true,
            control: false,
            alt: false,
            shift: false,
            key: VK_RETURN.0,
        }
    }
}

impl Shortcut {
    /// The shortcut as it is written, such as `Win+Enter`.
    pub fn name(&self) -> String {
        let mut parts: Vec<String> = [
            (self.windows, "Win"),
            (self.control, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
        ]
        .into_iter()
        .filter(|(held, _): &(bool, &str)| *held)
        .map(|(_, name): (bool, &str)| name.to_string())
        .collect();
        parts.push(key_name(self.key));
        parts.join("+")
    }
}

/// The shortcut that is watched for.
static CURRENT: Mutex<Option<Shortcut>> = Mutex::new(None);

/// Whether the next key pressed in Otter becomes the shortcut.
static RECORDING: AtomicBool = AtomicBool::new(false);

/// How the window is told what was recorded, if anything was.
static RECORDED: OnceLock<Box<dyn Fn(Option<Shortcut>) + Send + Sync>> = OnceLock::new();

/// What the shortcut does, reached from the hook.
static ACTION: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Brings the window to the front whenever the shortcut is pressed, while Otter runs, and
/// records a new one when the settings ask for it.
pub fn connect(window: &AppWindow) {
    use_shortcut(Settings::read().global_shortcut);
    connect_recording(window);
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

/// Runs an action whenever a shortcut is pressed, without a window, for as long as the
/// program lives.
pub fn listen(shortcut: Shortcut, action: impl Fn() + Send + Sync + 'static) {
    use_shortcut(shortcut);
    let _ = ACTION.set(Box::new(action));
    watch_keyboard();
}

/// Watches for another shortcut from now on.
pub fn use_shortcut(shortcut: Shortcut) {
    *CURRENT.lock().unwrap_or_else(PoisonError::into_inner) = Some(shortcut);
}

/// Starts and stops the recording as the settings ask, and hands them what was recorded.
fn connect_recording(window: &AppWindow) {
    let shortcut: GlobalShortcut<'_> = window.global::<GlobalShortcut>();
    let weak: Weak<AppWindow> = window.as_weak();
    shortcut.on_toggle_recording(move || {
        if let Some(window) = weak.upgrade() {
            let recording: bool = !RECORDING.load(Ordering::SeqCst);
            RECORDING.store(recording, Ordering::SeqCst);
            window.global::<GlobalShortcut>().set_recording(recording);
        }
    });
    let weak: Weak<AppWindow> = window.as_weak();
    shortcut.on_stop_recording(move || {
        RECORDING.store(false, Ordering::SeqCst);
        if let Some(window) = weak.upgrade() {
            window.global::<GlobalShortcut>().set_recording(false);
        }
    });
    let weak: Weak<AppWindow> = window.as_weak();
    let _ = RECORDED.set(Box::new(move |recorded: Option<Shortcut>| {
        let _ = weak.upgrade_in_event_loop(move |window: AppWindow| {
            let global: GlobalShortcut<'_> = window.global::<GlobalShortcut>();
            global.set_recording(false);
            if let Some(shortcut) = recorded {
                global.invoke_chosen(
                    shortcut.windows,
                    shortcut.control,
                    shortcut.alt,
                    shortcut.shift,
                    i32::from(shortcut.key),
                );
            }
        });
    }));
}

/// Installs the hook and serves it, which takes a thread that reads its messages.
fn watch_keyboard() {
    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), None, 0) };
    if let Err(error) = hook {
        eprintln!("Otter could not watch for its shortcut: {error}");
        return;
    }
    let mut message: MSG = MSG::default();
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {}
}

/// Keeps the shortcut, or the keys being recorded, for Otter and lets every other key pass.
unsafe extern "system" fn on_key(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    let pressed: bool =
        code == HC_ACTION as i32 && [WM_KEYDOWN, WM_SYSKEYDOWN].contains(&(message.0 as u32));
    if pressed {
        let key: u16 = unsafe { (*(data.0 as *const KBDLLHOOKSTRUCT)).vkCode } as u16;
        if !is_modifier(key) && key != UNUSED_KEY.0 && (record(key) || run(key)) {
            press_unused_key();
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, message, data) }
}

/// Takes a key as the new shortcut while recording. Escape ends the recording, and so does
/// typing in another program, whose keys are left alone. A key without Win, Ctrl or Alt
/// is not taken, as every program needs it.
fn record(key: u16) -> bool {
    if !RECORDING.load(Ordering::SeqCst) {
        return false;
    }
    let cancelled: bool = key == VK_ESCAPE.0;
    let shortcut: Shortcut = pressed_with_modifiers(key);
    let in_otter: bool = is_otter_in_front();
    if in_otter && !cancelled && !(shortcut.windows || shortcut.control || shortcut.alt) {
        return true;
    }
    RECORDING.store(false, Ordering::SeqCst);
    if let Some(recorded) = RECORDED.get() {
        recorded((in_otter && !cancelled).then_some(shortcut));
    }
    in_otter
}

/// Does what the shortcut does, if the key and the held modifiers make it.
fn run(key: u16) -> bool {
    let current: Option<Shortcut> = *CURRENT.lock().unwrap_or_else(PoisonError::into_inner);
    let matches: bool = current == Some(pressed_with_modifiers(key));
    if matches && let Some(action) = ACTION.get() {
        action();
    }
    matches
}

/// A pressed key together with the modifiers held right now.
fn pressed_with_modifiers(key: u16) -> Shortcut {
    let is_held = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0;
    Shortcut {
        windows: is_held(VK_LWIN) || is_held(VK_RWIN),
        control: is_held(VK_CONTROL),
        alt: is_held(VK_MENU),
        shift: is_held(VK_SHIFT),
        key,
    }
}

/// Whether a key is Shift, Ctrl, Alt or Windows, of either side.
fn is_modifier(key: u16) -> bool {
    [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
        .iter()
        .any(|modifier: &VIRTUAL_KEY| modifier.0 == key)
        || (VK_LSHIFT.0..=VK_RMENU.0).contains(&key)
}

/// Whether the window in front belongs to this Otter.
fn is_otter_in_front() -> bool {
    let mut process: u32 = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut process)) };
    process == std::process::id()
}

/// How a key is called, from its virtual code.
fn key_name(key: u16) -> String {
    let name: &str = match key {
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0D => "Enter",
        0x20 => "Space",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "Left",
        0x26 => "Up",
        0x27 => "Right",
        0x28 => "Down",
        0x2D => "Insert",
        0x2E => "Delete",
        0x70..=0x87 => return format!("F{}", key - 0x6F),
        _ => return typed_name(key),
    };
    name.to_string()
}

/// A key that types a character is called by it, in capitals.
fn typed_name(key: u16) -> String {
    let typed: u32 = unsafe { MapVirtualKeyW(u32::from(key), MAPVK_VK_TO_CHAR) } & 0xFFFF;
    match char::from_u32(typed) {
        Some(character) if !character.is_control() => character.to_uppercase().to_string(),
        _ => format!("Key {key}"),
    }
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
