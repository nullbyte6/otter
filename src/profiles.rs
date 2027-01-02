//! The shells that a tab can run, found on the computer.

use std::path::PathBuf;

use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

use crate::arguments::{self, Sandbox};
use crate::shell_integration;

/// Registry key that lists the distributions of WSL.
const WSL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Lxss";

/// Registry key where the installer of Git writes its folder.
const GIT_KEY: &str = r"SOFTWARE\GitForWindows";

/// Start of the names of the distributions that Docker keeps for itself.
const DOCKER_PREFIX: &str = "docker-desktop";

/// The program that runs a shell inside a sandbox.
pub const SANDBOX_PROGRAM: &str = "pangolin.exe";

/// A shell that a tab can run.
pub struct Profile {
    pub name: String,
    pub program: String,
    pub arguments: Vec<String>,
}

/// The shells of this computer: PowerShell 7 and Git Bash when installed, the command
/// prompt and one for each distribution of WSL. The first one is the default of a new
/// installation. With `--safe` there is only the command prompt inside the sandbox.
pub fn detect() -> Vec<Profile> {
    if let Some(sandbox) = arguments::sandbox() {
        return vec![sandboxed_prompt(sandbox)];
    }
    let mut profiles: Vec<Profile> = Vec::new();
    if is_on_path("pwsh.exe") {
        profiles.push(Profile {
            name: "pwsh".to_string(),
            program: "pwsh.exe".to_string(),
            arguments: vec![
                "-NoExit".to_string(),
                "-Command".to_string(),
                shell_integration::POWERSHELL.to_string(),
            ],
        });
    }
    profiles.extend(git_bash());
    profiles.push(Profile {
        name: "CMD".to_string(),
        program: "cmd.exe".to_string(),
        arguments: Vec::new(),
    });
    profiles.extend(distributions().into_iter().map(|name: String| Profile {
        program: "wsl.exe".to_string(),
        arguments: vec!["--distribution".to_string(), name.clone()],
        name,
    }));
    profiles
}

/// The command prompt run by Pangolin, the only shell of Windows that works in its sandbox.
fn sandboxed_prompt(sandbox: &Sandbox) -> Profile {
    let mut arguments: Vec<String> = vec!["run".to_string(), "--no-config".to_string()];
    if sandbox.network {
        arguments.push("--net".to_string());
    }
    if let Some(folder) = &sandbox.folder {
        arguments.push("--workspace".to_string());
        arguments.push(folder.to_string_lossy().into_owned());
    }
    arguments.extend(["--", "cmd.exe", "/d"].map(String::from));
    Profile {
        name: "CMD".to_string(),
        program: SANDBOX_PROGRAM.to_string(),
        arguments,
    }
}

/// The place of the shell with a name, whatever its capitals.
pub fn position(profiles: &[Profile], name: &str) -> Option<usize> {
    profiles
        .iter()
        .position(|profile: &Profile| profile.name.eq_ignore_ascii_case(name))
}

/// The bash of Git for Windows, with its startup file written to the folder of Otter.
fn git_bash() -> Option<Profile> {
    let folder: String = [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER]
        .into_iter()
        .filter_map(|hive: winreg::HKEY| RegKey::predef(hive).open_subkey(GIT_KEY).ok())
        .find_map(|key: RegKey| key.get_value::<String, _>("InstallPath").ok())?;
    let program: PathBuf = PathBuf::from(folder).join("bin").join("bash.exe");
    if !program.is_file() {
        return None;
    }
    let startup: PathBuf = dirs::home_dir()?.join(".otter").join("bash_integration.sh");
    let written: std::io::Result<()> = std::fs::create_dir_all(startup.parent()?)
        .and_then(|()| std::fs::write(&startup, shell_integration::BASH.replace('\r', "")));
    if let Err(error) = written {
        eprintln!("Otter could not write the startup file of Git Bash: {error}");
        return None;
    }
    Some(Profile {
        name: "Git Bash".to_string(),
        program: program.to_string_lossy().into_owned(),
        arguments: vec![
            "--rcfile".to_string(),
            startup.to_string_lossy().replace('\\', "/"),
            "-i".to_string(),
        ],
    })
}

/// Whether a program is in one of the folders where Windows looks for programs.
pub fn is_on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths: std::ffi::OsString| {
        std::env::split_paths(&paths)
            .any(|folder: PathBuf| std::fs::symlink_metadata(folder.join(program)).is_ok())
    })
}

/// Names of the installed distributions of WSL, in alphabetical order.
fn distributions() -> Vec<String> {
    let Ok(list) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(WSL_KEY) else {
        return Vec::new();
    };
    let mut names: Vec<String> = list
        .enum_keys()
        .filter_map(Result::ok)
        .filter_map(|key: String| list.open_subkey(key).ok())
        .filter_map(|distribution: RegKey| {
            distribution.get_value::<String, _>("DistributionName").ok()
        })
        .filter(|name: &String| !name.starts_with(DOCKER_PREFIX))
        .collect();
    names.sort();
    names
}
