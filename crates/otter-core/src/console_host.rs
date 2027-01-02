//! The pseudoconsole of Microsoft that Otter carries, much faster with long output than the
//! one that comes with Windows.

use std::io;
use std::path::{Path, PathBuf};

/// Version of the carried files, which names the folder where they are written.
const VERSION: &str = "1.25.261218001";

/// The library, the program that hosts the consoles, which it looks for beside itself, the
/// library that lets Windows hand consoles over to a terminal, and the license of all three.
#[cfg(target_arch = "x86_64")]
const FILES: [(&str, &[u8]); 4] = [
    ("conpty.dll", include_bytes!("../conpty/conpty.dll")),
    (
        "OpenConsole.exe",
        include_bytes!("../conpty/OpenConsole.exe"),
    ),
    (
        "OpenConsoleProxy.dll",
        include_bytes!("../conpty/OpenConsoleProxy.dll"),
    ),
    ("LICENSE", include_bytes!("../conpty/LICENSE")),
];

/// Where the carried files are written under a folder.
pub fn carried_console_folder(folder: &Path) -> PathBuf {
    folder.join(VERSION)
}

/// Writes the carried pseudoconsole under a folder and loads it, so that the sessions
/// started afterwards use it. Without it they use the one of Windows.
#[cfg(target_arch = "x86_64")]
pub fn use_carried_console(folder: &Path) -> io::Result<()> {
    let folder: PathBuf = carried_console_folder(folder);
    std::fs::create_dir_all(&folder)?;
    for (name, content) in FILES {
        let path: PathBuf = folder.join(name);
        if std::fs::read(&path).ok().as_deref() != Some(content) {
            std::fs::write(&path, content)?;
        }
    }
    load_library(&folder.join("conpty.dll"))
}

/// Only the files for 64-bit Intel and AMD processors are carried.
#[cfg(not(target_arch = "x86_64"))]
pub fn use_carried_console(_: &Path) -> io::Result<()> {
    Ok(())
}

/// Loads a library for the rest of the run. Whoever asks for it afterwards by its name
/// alone receives this one.
#[cfg(target_arch = "x86_64")]
fn load_library(path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let library: windows_sys::Win32::Foundation::HMODULE = unsafe { LoadLibraryW(wide.as_ptr()) };
    if library.is_null() {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
