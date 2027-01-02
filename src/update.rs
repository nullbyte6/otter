//! Looks, when the user asks, for a newer release or a newer build of the running version.
//! It is downloaded, put in the place of the running one and started.

use std::path::PathBuf;
use std::process::Command;

use reef_core::update::{self, Release};
use slint::{ComponentHandle, Weak};

use crate::{APP, AppWindow, UpdateStage, Updates};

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

/// Compares the latest release with this executable on another thread.
fn check_in_background(window: Weak<AppWindow>) {
    std::thread::spawn(move || {
        let outcome: Result<bool, String> =
            newer_release().map(|release: Option<Release>| release.is_some());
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

/// The latest release, if it is newer than the running Otter.
fn newer_release() -> Result<Option<Release>, String> {
    update::check(&APP, env!("CARGO_PKG_VERSION"))
}

/// Puts the latest release in the place of the running Otter and starts it.
fn download_and_start() -> Result<(), String> {
    let release: Release = newer_release()?.ok_or("there is no newer release")?;
    let executable: PathBuf = update::install_release(&APP, &release, |_: f32| true)?;
    Command::new(&executable)
        .spawn()
        .map_err(|error: std::io::Error| format!("Otter was updated but did not start: {error}"))?;
    Ok(())
}
