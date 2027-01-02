//! Moves a downloaded Otter into the `bin` folder of `NB6_HOME`, which the programs of
//! NullByte6 share and the `PATH` of the user gets. The copy is started from there and
//! removes the download. An Otter built by Cargo stays where it is.

use std::borrow::Cow;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
};
use windows_core::w;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, RegType};
use winreg::{RegKey, RegValue};

/// Variable that names the shared folder.
const HOME_VARIABLE: &str = "NB6_HOME";

/// Name of the shared folder inside the folder of the user, unless `NB6_HOME` says another.
const HOME_NAME: &str = ".nb6";

/// Entry of the shared executables in the `PATH` of the user.
const PATH_ENTRY: &str = r"%NB6_HOME%\bin";

/// Name of the installed executable, whatever the downloaded one was called.
const EXECUTABLE_NAME: &str = "otter.exe";

/// Extension of a replaced executable, the same that an update leaves behind.
const OLD_EXTENSION: &str = "old.exe";

/// Variable that tells the installed Otter which download to remove.
const DOWNLOAD_VARIABLE: &str = "OTTER_DOWNLOAD";

/// Attempts to remove the download while the Otter that ran from it ends.
const REMOVAL_ATTEMPTS: u32 = 20;

/// Pause between those attempts.
const REMOVAL_PAUSE: Duration = Duration::from_millis(100);

/// Installs this executable and starts it from its new place. Returns whether it did, and
/// so this one has to end. A failure leaves this one running where it is.
pub fn hand_over() -> bool {
    install().unwrap_or_else(|error: io::Error| {
        eprintln!("Otter could not install itself: {error}");
        false
    })
}

/// Removes the download that this Otter was installed from, if it was just installed. It
/// changes the environment, so it has to run before any other thread starts.
pub fn remove_download() {
    let Some(download) = std::env::var_os(DOWNLOAD_VARIABLE) else {
        return;
    };
    unsafe { std::env::remove_var(DOWNLOAD_VARIABLE) };
    for _ in 0..REMOVAL_ATTEMPTS {
        if fs::remove_file(&download).is_ok() {
            return;
        }
        std::thread::sleep(REMOVAL_PAUSE);
    }
}

/// Prepares the shared folder and, when this executable is outside it, copies it there and
/// starts the copy with the same arguments.
fn install() -> io::Result<bool> {
    let executable: PathBuf = std::env::current_exe()?;
    if is_built_by_cargo(&executable) {
        return Ok(false);
    }
    let environment: RegKey = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags("Environment", KEY_READ | KEY_SET_VALUE)?;
    let home: PathBuf = shared_folder(&environment)?;
    let folder: PathBuf = home.join("bin");
    fs::create_dir_all(&folder)?;
    add_to_path(&environment, &folder)?;
    let installed: PathBuf = folder.join(EXECUTABLE_NAME);
    if is_same_file(&executable, &installed) {
        return Ok(false);
    }
    if is_newer(&executable, &installed) {
        copy_over(&executable, &installed)?;
    }
    Command::new(installed)
        .args(std::env::args_os().skip(1))
        .env(HOME_VARIABLE, home)
        .env(DOWNLOAD_VARIABLE, executable)
        .spawn()?;
    Ok(true)
}

/// Whether the executable is in a target folder of Cargo or was installed by it.
fn is_built_by_cargo(executable: &Path) -> bool {
    let in_target: bool = executable
        .ancestors()
        .skip(1)
        .any(|folder: &Path| folder.join("CACHEDIR.TAG").is_file());
    let installed_by_cargo: bool = executable
        .ancestors()
        .nth(2)
        .is_some_and(|folder: &Path| folder.join(".crates.toml").is_file());
    in_target || installed_by_cargo
}

/// The folder that `NB6_HOME` names, which is set to the usual one the first time.
fn shared_folder(environment: &RegKey) -> io::Result<PathBuf> {
    if let Ok(folder) = environment.get_value::<String, _>(HOME_VARIABLE) {
        return Ok(PathBuf::from(folder));
    }
    let folder: PathBuf = dirs::home_dir()
        .ok_or_else(|| io::Error::other("there is no user folder"))?
        .join(HOME_NAME);
    environment.set_value(HOME_VARIABLE, &folder.as_os_str())?;
    announce_environment();
    Ok(folder)
}

/// Adds the shared executables to the `PATH` of the user, unless they are there already.
fn add_to_path(environment: &RegKey, folder: &Path) -> io::Result<()> {
    let path: String = match environment.get_value("Path") {
        Ok(path) => path,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    let written_out: String = folder.display().to_string();
    let is_listed: bool = path.split(';').any(|entry: &str| {
        let entry: &str = entry.trim_end_matches('\\');
        entry.eq_ignore_ascii_case(PATH_ENTRY) || entry.eq_ignore_ascii_case(&written_out)
    });
    if is_listed {
        return Ok(());
    }
    let mut entries: Vec<&str> = path
        .split(';')
        .filter(|entry: &&str| !entry.is_empty())
        .collect();
    entries.push(PATH_ENTRY);
    write_expandable(environment, "Path", &entries.join(";"))?;
    announce_environment();
    Ok(())
}

/// Writes a value whose `%variables%` Windows expands.
fn write_expandable(environment: &RegKey, name: &str, text: &str) -> io::Result<()> {
    let bytes: Vec<u8> = text
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    let value: RegValue<'_> = RegValue {
        bytes: Cow::Owned(bytes),
        vtype: RegType::REG_EXPAND_SZ,
    };
    environment.set_raw_value(name, &value)
}

/// Tells the programs that are open that the environment of the user changed.
fn announce_environment() {
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(w!("Environment").as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            1000,
            None,
        );
    }
}

/// Whether both paths lead to one file.
fn is_same_file(first: &Path, second: &Path) -> bool {
    match (fs::canonicalize(first), fs::canonicalize(second)) {
        (Ok(first), Ok(second)) => first == second,
        _ => false,
    }
}

/// Whether the first file was written after the second, or the second does not exist.
fn is_newer(first: &Path, second: &Path) -> bool {
    let written = |path: &Path| {
        fs::metadata(path)
            .and_then(|metadata: fs::Metadata| metadata.modified())
            .ok()
    };
    written(second).is_none() || written(first) > written(second)
}

/// Copies an executable over the installed one, which is renamed first because Windows does
/// not let a running one be overwritten. It is put back if the copy fails.
fn copy_over(executable: &Path, installed: &Path) -> io::Result<()> {
    let replaced: PathBuf = installed.with_extension(OLD_EXTENSION);
    let _ = fs::remove_file(&replaced);
    if installed.exists() {
        fs::rename(installed, &replaced)?;
    }
    if let Err(error) = fs::copy(executable, installed) {
        let _ = fs::rename(&replaced, installed);
        return Err(error);
    }
    Ok(())
}
