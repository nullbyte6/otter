//! What Otter writes in the registry of the user to take part in Windows: being the
//! default terminal and the "Open in Otter" entry of the folders. The settings show both.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, Weak};
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

use crate::background;
use crate::handoff;
use crate::{AppWindow, Integration};

/// Where Windows reads which console host and terminal to use.
const STARTUP_KEY: &str = r"Console\%%Startup";

/// Value of the console host.
const CONSOLE_VALUE: &str = "DelegationConsole";

/// Value of the terminal.
const TERMINAL_VALUE: &str = "DelegationTerminal";

/// Where the classes of the user are registered.
const CLASSES: &str = r"Software\Classes";

/// Class of the console host that Otter carries, fixed when Microsoft built it.
const CONSOLE_CLASS: &str = "{2EACA947-7F5F-4CFA-BA87-8F7FBEEFBE69}";

/// Class of the library that carries the calls between the host and the terminal.
const PROXY_CLASS: &str = "{3171DE52-6EFA-4AEF-8A9F-D02BD67E7A4F}";

/// The interfaces whose calls that library carries.
const INTERFACES: [&str; 3] = [
    "{E686C757-9A35-4A1C-B3CE-0BCC8B5C69F4}",
    "{6F23DA90-15C5-4203-9DB0-64E73F1B1B00}",
    "{746E6BC0-AB05-4E38-AB14-71E86763141F}",
];

/// Value that leaves the choice of the terminal to Windows.
const LET_WINDOWS_DECIDE: &str = "{00000000-0000-0000-0000-000000000000}";

/// The entries of the context menu: of a folder, of the empty space inside one and of a drive.
const MENU_KEYS: [&str; 3] = [
    r"Software\Classes\Directory\shell\Otter",
    r"Software\Classes\Directory\Background\shell\Otter",
    r"Software\Classes\Drive\shell\Otter",
];

/// What the menu entry says.
const MENU_NAME: &str = "Open in Otter";

/// The terminal that was the default before Otter.
#[derive(Serialize, Deserialize)]
struct Previous {
    console: Option<String>,
    terminal: Option<String>,
}

/// Connects the buttons of the settings and shows what is registered. What an earlier
/// executable or console registered is pointed to the current ones.
pub fn connect(window: &AppWindow) {
    refresh_registration();
    background::refresh();
    show(window, Ok(()));
    let integration: Integration<'_> = window.global::<Integration>();
    let weak: Weak<AppWindow> = window.as_weak();
    integration.on_make_default(move || apply(&weak, make_default));
    let weak: Weak<AppWindow> = window.as_weak();
    integration.on_restore_default(move || apply(&weak, restore_default));
    let weak: Weak<AppWindow> = window.as_weak();
    integration.on_toggle_context_menu(move || apply(&weak, toggle_context_menu));
    let weak: Weak<AppWindow> = window.as_weak();
    integration.on_toggle_background(move || apply(&weak, background::toggle));
}

/// Makes a change and shows how it went.
fn apply(window: &Weak<AppWindow>, change: fn() -> io::Result<()>) {
    let outcome: io::Result<()> = change();
    if let Some(window) = window.upgrade() {
        show(&window, outcome);
    }
}

/// Tells the settings what is registered and why the last change failed, if it did.
fn show(window: &AppWindow, outcome: io::Result<()>) {
    let integration: Integration<'_> = window.global::<Integration>();
    integration.set_is_default(is_default());
    integration.set_in_context_menu(is_in_context_menu());
    integration.set_opens_when_closed(background::is_enabled());
    let error: String = outcome
        .err()
        .map(|error: io::Error| error.to_string())
        .unwrap_or_default();
    integration.set_error(error.into());
}

/// Registers again what is already in use.
fn refresh_registration() {
    let outcome: io::Result<()> = (|| {
        if is_default() {
            register_classes()?;
        }
        if is_in_context_menu() {
            add_to_context_menu()?;
        }
        Ok(())
    })();
    if let Err(error) = outcome {
        eprintln!("Otter could not register itself in Windows: {error}");
    }
}

/// Whether Windows opens its consoles in Otter.
fn is_default() -> bool {
    let ours: String = format!("{{{:?}}}", handoff::CLASS);
    read_startup(TERMINAL_VALUE).is_some_and(|class: String| class.eq_ignore_ascii_case(&ours))
}

/// Makes Otter the default terminal, remembering the one it replaces.
fn make_default() -> io::Result<()> {
    register_classes()?;
    if !is_default() {
        let previous: Previous = Previous {
            console: read_startup(CONSOLE_VALUE),
            terminal: read_startup(TERMINAL_VALUE),
        };
        fs::write(previous_file()?, serde_json::to_string(&previous)?)?;
    }
    write_startup(CONSOLE_VALUE, Some(CONSOLE_CLASS))?;
    write_startup(TERMINAL_VALUE, Some(&format!("{{{:?}}}", handoff::CLASS)))
}

/// Gives the consoles back to the terminal that had them before Otter, and removes the
/// classes of Otter. Does nothing when Otter is not the default.
fn restore_default() -> io::Result<()> {
    if !is_default() {
        return Ok(());
    }
    let previous: Previous = fs::read_to_string(previous_file()?)
        .ok()
        .and_then(|text: String| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| Previous {
            console: Some(LET_WINDOWS_DECIDE.to_string()),
            terminal: Some(LET_WINDOWS_DECIDE.to_string()),
        });
    write_startup(CONSOLE_VALUE, previous.console.as_deref())?;
    write_startup(TERMINAL_VALUE, previous.terminal.as_deref())?;
    unregister_classes()
}

/// A value of the choice of terminal.
fn read_startup(name: &str) -> Option<String> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(STARTUP_KEY)
        .and_then(|key: RegKey| key.get_value(name))
        .ok()
}

/// Writes a value of the choice of terminal, or removes it when there is none.
fn write_startup(name: &str, value: Option<&str>) -> io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(STARTUP_KEY)?;
    match value {
        Some(value) => key.set_value(name, &value),
        None => ignore_missing(key.delete_value(name)),
    }
}

/// File that keeps the terminal that Otter replaced.
fn previous_file() -> io::Result<PathBuf> {
    let folder: PathBuf = otter_folder()?;
    fs::create_dir_all(&folder)?;
    Ok(folder.join("previous_terminal.json"))
}

/// The folder of Otter in the folder of the user.
fn otter_folder() -> io::Result<PathBuf> {
    dirs::home_dir()
        .map(|home: PathBuf| home.join(".otter"))
        .ok_or_else(|| io::Error::other("there is no user folder"))
}

/// Tells COM where the console host, the terminal and the library between them are.
fn register_classes() -> io::Result<()> {
    let carried: PathBuf = otter_core::carried_console_folder(&otter_folder()?.join("conpty"));
    let proxy: PathBuf = carried.join("OpenConsoleProxy.dll");
    let host: PathBuf = carried.join("OpenConsole.exe");
    let terminal: PathBuf = std::env::current_exe()?;

    let library: RegKey = create_class(&format!(r"CLSID\{PROXY_CLASS}\InprocServer32"))?;
    library.set_value("", &proxy.as_os_str())?;
    library.set_value("ThreadingModel", &"Both")?;
    for interface in INTERFACES {
        create_class(&format!(r"Interface\{interface}\ProxyStubClsid32"))?
            .set_value("", &PROXY_CLASS)?;
    }
    register_server(CONSOLE_CLASS, &host)?;
    register_server(&format!("{{{:?}}}", handoff::CLASS), &terminal)
}

/// Registers the program that serves a class.
fn register_server(class: &str, program: &Path) -> io::Result<()> {
    create_class(&format!(r"CLSID\{class}\LocalServer32"))?
        .set_value("", &format!("\"{}\"", program.display()))
}

/// Removes what `register_classes` wrote.
fn unregister_classes() -> io::Result<()> {
    let terminal: String = format!("{{{:?}}}", handoff::CLASS);
    let classes: [String; 3] = [PROXY_CLASS, CONSOLE_CLASS, &terminal]
        .map(|class: &str| format!(r"{CLASSES}\CLSID\{class}"));
    let interfaces: [String; 3] =
        INTERFACES.map(|interface: &str| format!(r"{CLASSES}\Interface\{interface}"));
    for key in classes.iter().chain(&interfaces) {
        delete_key(key)?;
    }
    Ok(())
}

/// A key among the classes of the user.
fn create_class(path: &str) -> io::Result<RegKey> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(format!(r"{CLASSES}\{path}"))?;
    Ok(key)
}

/// Removes a key with everything inside it.
fn delete_key(path: &str) -> io::Result<()> {
    ignore_missing(RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(path))
}

/// Removing what is not there is not a failure.
fn ignore_missing(outcome: io::Result<()>) -> io::Result<()> {
    match outcome {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Whether the folders offer to open Otter.
fn is_in_context_menu() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(MENU_KEYS[0])
        .is_ok()
}

/// Adds the menu entry, or removes it when it is there.
fn toggle_context_menu() -> io::Result<()> {
    if is_in_context_menu() {
        MENU_KEYS.into_iter().try_for_each(delete_key)
    } else {
        add_to_context_menu()
    }
}

/// Offers Otter in the menu of folders and drives.
fn add_to_context_menu() -> io::Result<()> {
    let program: PathBuf = std::env::current_exe()?;
    for path in MENU_KEYS {
        let (entry, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(path)?;
        entry.set_value("", &MENU_NAME)?;
        entry.set_value("Icon", &program.as_os_str())?;
        let (command, _) = entry.create_subkey("command")?;
        command.set_value("", &format!("\"{}\" --folder \"%V\"", program.display()))?;
    }
    Ok(())
}
