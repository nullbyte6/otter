//! The dialog that chooses the start folder of a shell.

use std::path::PathBuf;
use std::pin::Pin;

use rfd::{AsyncFileDialog, FileHandle};
use slint::ComponentHandle;
use slint::winit_030::WinitWindowAccessor;

use crate::AppWindow;

/// The dialog while the user chooses.
type PickedFolder = Pin<Box<dyn Future<Output = Option<FileHandle>>>>;

/// Asks for a folder and hands it to `chosen`, which does not run if the user cancels.
pub fn pick(window: &AppWindow, chosen: impl FnOnce(PathBuf) + 'static) {
    let dialog: Option<PickedFolder> =
        window
            .window()
            .with_winit_window(|parent: &slint::winit_030::winit::window::Window| {
                Box::pin(AsyncFileDialog::new().set_parent(parent).pick_folder()) as PickedFolder
            });
    let Some(dialog) = dialog else {
        return;
    };
    let spawned: Result<slint::JoinHandle<()>, slint::EventLoopError> =
        slint::spawn_local(async move {
            if let Some(folder) = dialog.await {
                chosen(folder.path().to_path_buf());
            }
        });
    if let Err(error) = spawned {
        eprintln!("Otter could not open the folder dialog: {error}");
    }
}
