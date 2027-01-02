//! The arguments of the command line: what they ask Otter to open or to tell, and the
//! sandbox that one of them turns on.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

/// What `--help` tells.
const HELP: &str = "Usage: otter [options]

Options:
  --cmd <command>    Run a command in the first tab, which stays open
  --profile <name>   Open the first tab with a shell: pwsh, \"Git Bash\", CMD or a WSL distribution
  --folder <path>    Start the first tab in a folder
  --safe             Run every tab as CMD inside the Pangolin sandbox, without network and
                     sharing only the folder of --folder
  --net              Let the sandbox of --safe reach the network
  --background       Open no window and watch for the global shortcut, as started with Windows
  --admin            Run as administrator, in a window of its own, after Windows asks
  -h, --help         Show this help
  -V, --version      Show the version";

/// The sandbox of the shells, set once by `--safe`.
static SANDBOX: OnceLock<Sandbox> = OnceLock::new();

/// What the shells inside the sandbox can reach.
pub struct Sandbox {
    pub network: bool,
    pub folder: Option<PathBuf>,
}

/// What the first tab was asked to be.
#[derive(Default)]
pub struct Options {
    pub folder: Option<PathBuf>,
    pub profile: Option<String>,
    pub command: Option<String>,
    pub admin: bool,
}

/// What Otter was started for.
pub enum Request {
    /// Open a window with a shell.
    Open(Options),
    /// Take the console that Windows started Otter for.
    Handoff,
    /// Watch for the global shortcut without a window.
    Listen,
    /// Write a text and end.
    Print(String),
}

/// Reads the arguments that follow the name of the program, turning on the sandbox when
/// they ask for it.
pub fn parse<I: IntoIterator<Item = OsString>>(arguments: I) -> Result<Request, String> {
    let mut arguments: I::IntoIter = arguments.into_iter();
    let mut options: Options = Options::default();
    let mut safe: bool = false;
    let mut network: bool = false;
    while let Some(argument) = arguments.next() {
        let name: String = argument.to_string_lossy().into_owned();
        match name.as_str() {
            "-h" | "--help" => return Ok(Request::Print(HELP.to_string())),
            "-V" | "--version" => {
                let version: &str = env!("CARGO_PKG_VERSION");
                return Ok(Request::Print(format!("Otter {version}")));
            }
            "--background" => return Ok(Request::Listen),
            "--safe" => safe = true,
            "--net" => network = true,
            "--admin" => options.admin = true,
            "--cmd" => options.command = Some(text_value(&mut arguments, &name)?),
            "--profile" => options.profile = Some(text_value(&mut arguments, &name)?),
            "--folder" => {
                let folder: OsString = value(&mut arguments, &name)?;
                options.folder = Some(menu_folder(folder.as_ref()));
            }
            _ if name.eq_ignore_ascii_case("-Embedding") => return Ok(Request::Handoff),
            _ => return Err(format!("unknown argument {name}, see --help")),
        }
    }
    if safe && options.admin {
        return Err("--admin does not work with --safe".to_string());
    }
    if safe {
        enter_sandbox(network, options.folder.as_deref())?;
    } else if network {
        return Err("--net only works with --safe".to_string());
    }
    Ok(Request::Open(options))
}

/// The sandbox of the shells, when Otter runs with `--safe`.
pub fn sandbox() -> Option<&'static Sandbox> {
    SANDBOX.get()
}

/// Turns on the sandbox. The folder is made absolute, as the sandbox may start elsewhere.
fn enter_sandbox(network: bool, folder: Option<&Path>) -> Result<(), String> {
    let folder: Option<PathBuf> = folder
        .map(std::path::absolute)
        .transpose()
        .map_err(|error: std::io::Error| error.to_string())?;
    SANDBOX.get_or_init(|| Sandbox { network, folder });
    Ok(())
}

/// Writes a text where Otter was called from.
pub fn print(text: &str) {
    attach_parent_console();
    println!("{text}");
}

/// Writes why the arguments were refused where Otter was called from.
pub fn print_error(message: &str) {
    attach_parent_console();
    eprintln!("Otter: {message}");
}

/// Joins the console of the caller, which a program with windows does not have. Output that
/// was redirected stays so.
fn attach_parent_console() {
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

/// The value that follows an option.
fn value(arguments: &mut impl Iterator<Item = OsString>, option: &str) -> Result<OsString, String> {
    arguments
        .next()
        .ok_or_else(|| format!("{option} needs a value"))
}

/// The value that follows an option, as text.
fn text_value(
    arguments: &mut impl Iterator<Item = OsString>,
    option: &str,
) -> Result<String, String> {
    value(arguments, option)?
        .into_string()
        .map_err(|_: OsString| format!("the value of {option} is not valid text"))
}

/// The folder named by the context menu. The closing backslash of a drive escapes the
/// quote after it, which then arrives as part of the name.
fn menu_folder(path: &Path) -> PathBuf {
    match path.to_str().and_then(|text: &str| text.strip_suffix('"')) {
        Some(drive) => PathBuf::from(format!("{drive}\\")),
        None => path.to_path_buf(),
    }
}
