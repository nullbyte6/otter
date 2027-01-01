//! Looks, when the user asks, for a released executable that differs from the running one.
//! It is downloaded, put in the place of the running one and started.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::Value;
use sha2::{Digest, Sha256};
use slint::{ComponentHandle, Weak};
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::{AppWindow, UpdateStage, Updates};

/// Address that describes the latest release.
const LATEST_RELEASE: &str = "https://api.github.com/repos/nullbyte6/otter/releases/latest";

/// Start of the addresses that an executable is accepted from.
const DOWNLOADS: &str = "https://github.com/nullbyte6/otter/releases/download/";

/// File of a release that holds Otter.
const EXECUTABLE_NAME: &str = "otter.exe";

/// Extension of the downloaded executable while it waits to be put in place.
const NEW_EXTENSION: &str = "new.exe";

/// Extension of the replaced executable, which Windows keeps in use until Otter ends.
const OLD_EXTENSION: &str = "old.exe";

/// Longest time to reach GitHub and to hear its answer.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(15);

/// Longest time that receiving a body may take.
const BODY_TIMEOUT: Duration = Duration::from_secs(300);

/// Largest executable that is downloaded.
const SIZE_LIMIT: u64 = 256 * 1024 * 1024;

/// The executable of the latest release: its address and digest.
struct Release {
    address: String,
    digest: String,
}

/// Checks for an update when the button of the settings is pressed, and installs the one
/// found when it is pressed again.
pub fn connect(window: &AppWindow) {
    let weak: Weak<AppWindow> = window.as_weak();
    window.global::<Updates>().on_requested(move || {
        let Some(window) = weak.upgrade() else {
            return;
        };
        let updates: Updates<'_> = window.global::<Updates>();
        match updates.get_stage() {
            UpdateStage::Checking | UpdateStage::Downloading => {}
            UpdateStage::Available => {
                updates.set_stage(UpdateStage::Downloading);
                install_in_background(window.as_weak());
            }
            UpdateStage::Idle | UpdateStage::UpToDate | UpdateStage::Failed => {
                updates.set_stage(UpdateStage::Checking);
                check_in_background(window.as_weak());
            }
        }
    });
}

/// Removes the executable that an update replaced, once nothing uses it.
pub fn remove_replaced() {
    if let Ok(executable) = std::env::current_exe() {
        let _ = fs::remove_file(executable.with_extension(OLD_EXTENSION));
    }
}

/// Compares the latest release with this executable on another thread.
fn check_in_background(window: Weak<AppWindow>) {
    std::thread::spawn(move || {
        let outcome: Result<bool, String> = differs_from_release();
        let _ = window.upgrade_in_event_loop(move |window: AppWindow| match outcome {
            Ok(true) => window.global::<Updates>().set_stage(UpdateStage::Available),
            Ok(false) => window.global::<Updates>().set_stage(UpdateStage::UpToDate),
            Err(message) => show_failure(&window, message),
        });
    });
}

/// Installs the latest release on another thread and closes this Otter once the new one
/// has started.
fn install_in_background(window: Weak<AppWindow>) {
    std::thread::spawn(move || {
        let outcome: Result<(), String> = download_and_start();
        let _ = window.upgrade_in_event_loop(move |window: AppWindow| {
            let failure: Result<(), String> = outcome.and_then(|()| {
                slint::quit_event_loop().map_err(|error: slint::EventLoopError| error.to_string())
            });
            if let Err(message) = failure {
                show_failure(&window, message);
            }
        });
    });
}

/// Tells in the settings why the update stopped.
fn show_failure(window: &AppWindow, message: String) {
    let updates: Updates<'_> = window.global::<Updates>();
    updates.set_error(message.into());
    updates.set_stage(UpdateStage::Failed);
}

/// Whether the released executable is not the one that is running.
fn differs_from_release() -> Result<bool, String> {
    let release: Release = latest_release()?;
    let own: Vec<u8> = fs::read(current_executable()?).map_err(describe_file)?;
    Ok(sha256(&own) != release.digest)
}

/// Downloads the released executable, checks it against its digest, puts it in the place
/// of the running one and starts it.
fn download_and_start() -> Result<(), String> {
    let release: Release = latest_release()?;
    let bytes: Vec<u8> = get(&release.address)?;
    if sha256(&bytes) != release.digest {
        return Err("the downloaded file does not match the release".to_string());
    }
    let executable: PathBuf = current_executable()?;
    let downloaded: PathBuf = executable.with_extension(NEW_EXTENSION);
    fs::write(&downloaded, bytes).map_err(describe_file)?;
    install(&downloaded, &executable)?;
    Command::new(&executable)
        .spawn()
        .map_err(|error: std::io::Error| format!("Otter was updated but did not start: {error}"))?;
    Ok(())
}

/// Puts the downloaded executable where the running one is, which is renamed because
/// Windows does not let it be overwritten. It is put back if the new one cannot take its
/// place.
fn install(downloaded: &Path, executable: &Path) -> Result<(), String> {
    let replaced: PathBuf = executable.with_extension(OLD_EXTENSION);
    let _ = fs::remove_file(&replaced);
    fs::rename(executable, &replaced).map_err(describe_file)?;
    if let Err(error) = fs::rename(downloaded, executable) {
        let _ = fs::rename(&replaced, executable);
        return Err(describe_file(error));
    }
    Ok(())
}

/// Asks GitHub for the executable of the latest release.
fn latest_release() -> Result<Release, String> {
    let body: Vec<u8> = get(LATEST_RELEASE)?;
    let release: Value =
        serde_json::from_slice(&body).map_err(|error: serde_json::Error| error.to_string())?;
    let executable: &Value = release["assets"]
        .as_array()
        .and_then(|assets: &Vec<Value>| {
            assets
                .iter()
                .find(|asset: &&Value| asset["name"] == EXECUTABLE_NAME)
        })
        .ok_or("the release has no otter.exe")?;
    let address: &str = executable["browser_download_url"]
        .as_str()
        .filter(|address: &&str| address.starts_with(DOWNLOADS))
        .ok_or("the release has no download address")?;
    let digest: &str = executable["digest"]
        .as_str()
        .ok_or("the release has no digest")?;
    Ok(Release {
        address: address.to_string(),
        digest: digest.to_string(),
    })
}

/// The body that an address answers with, using the certificates of Windows.
fn get(address: &str) -> Result<Vec<u8>, String> {
    let tls: TlsConfig = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    let agent: Agent = Agent::config_builder()
        .tls_config(tls)
        .user_agent("Otter")
        .timeout_connect(Some(ANSWER_TIMEOUT))
        .timeout_recv_response(Some(ANSWER_TIMEOUT))
        .timeout_recv_body(Some(BODY_TIMEOUT))
        .build()
        .into();
    let mut response: ureq::http::Response<ureq::Body> =
        agent
            .get(address)
            .call()
            .map_err(|error: ureq::Error| match error {
                ureq::Error::StatusCode(404) => "no published release was found".to_string(),
                other => other.to_string(),
            })?;
    response
        .body_mut()
        .with_config()
        .limit(SIZE_LIMIT)
        .read_to_vec()
        .map_err(|error: ureq::Error| error.to_string())
}

/// Path of the running executable.
fn current_executable() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(describe_file)
}

/// The SHA-256 of some bytes, written as the releases give it.
fn sha256(bytes: &[u8]) -> String {
    let digits: String = Sha256::digest(bytes)
        .iter()
        .map(|byte: &u8| format!("{byte:02x}"))
        .collect();
    format!("sha256:{digits}")
}

/// A failure of the file system as a message.
fn describe_file(error: std::io::Error) -> String {
    error.to_string()
}
