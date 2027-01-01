//! Typefaces that the user drops in the fonts folder, made available to the interface and
//! to the terminal.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use glyphon::{FontSystem, fontdb};
use slint::fontique_012::fontique::{Blob, Collection};
use slint::fontique_012::shared_collection;

/// Extensions of the files that hold typefaces.
const EXTENSIONS: [&str; 3] = ["ttf", "otf", "ttc"];

/// A family read from the fonts folder.
pub struct UserFont {
    pub name: String,
    pub monospaced: bool,
}

/// Creates the fonts folder if it is missing and registers what it holds, returning the
/// families in alphabetical order.
pub fn load(font_system: &mut FontSystem) -> Vec<UserFont> {
    let Some(folder) = dirs::home_dir().map(|home: PathBuf| home.join(".otter").join("fonts"))
    else {
        return Vec::new();
    };
    if let Err(error) = std::fs::create_dir_all(&folder) {
        eprintln!("Otter could not create the fonts folder: {error}");
    }
    let mut families: Vec<UserFont> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry: std::fs::DirEntry| entry.path())
        .filter(|path: &PathBuf| is_font(path))
        .filter_map(|path: PathBuf| std::fs::read(path).ok())
        .flat_map(|data: Vec<u8>| register(font_system, data))
        .collect();
    families.sort_by(|first: &UserFont, second: &UserFont| first.name.cmp(&second.name));
    families.dedup_by(|first: &mut UserFont, second: &mut UserFont| first.name == second.name);
    families
}

/// Whether the file is one of the kinds that hold typefaces.
fn is_font(path: &Path) -> bool {
    path.extension().is_some_and(|extension: &std::ffi::OsStr| {
        EXTENSIONS
            .iter()
            .any(|known: &&str| extension.eq_ignore_ascii_case(known))
    })
}

/// Gives the fonts in the data of a file to Slint and to the terminal.
fn register(font_system: &mut FontSystem, data: Vec<u8>) -> Vec<UserFont> {
    let data: Arc<Vec<u8>> = Arc::new(data);
    let mut collection: Collection = shared_collection();
    collection.register_fonts(Blob::new(data.clone()), None);
    let database: &mut fontdb::Database = font_system.db_mut();
    let faces: Vec<fontdb::ID> = database
        .load_font_source(fontdb::Source::Binary(data))
        .into_iter()
        .collect();
    faces
        .into_iter()
        .filter_map(|id: fontdb::ID| database.face(id))
        .filter_map(|face: &fontdb::FaceInfo| {
            let (name, _) = face.families.first()?;
            Some(UserFont {
                name: name.clone(),
                monospaced: face.monospaced,
            })
        })
        .collect()
}
