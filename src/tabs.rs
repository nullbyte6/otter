//! One tab: a shell with what is marked on its screen.

use std::path::Path;

use otter_core::Session;

use crate::selection::Selection;

/// Title of a tab whose program gave none.
const DEFAULT_TITLE: &str = "pwsh";

/// A shell and its selection.
pub struct Tab {
    pub id: i32,
    pub session: Session,
    pub selection: Option<Selection>,
}

impl Tab {
    /// What the tab bar says about the tab.
    pub fn title(&self) -> String {
        short_title(&self.session.title())
    }
}

/// A title that is the path of a program is cut to the name of the program.
fn short_title(title: &str) -> String {
    let path: &Path = Path::new(title);
    let is_program: bool = path
        .extension()
        .is_some_and(|extension: &std::ffi::OsStr| extension.eq_ignore_ascii_case("exe"));
    let name: Option<&str> = path.file_stem().and_then(std::ffi::OsStr::to_str);
    match name {
        Some(name) if is_program => name.to_string(),
        _ if title.is_empty() => DEFAULT_TITLE.to_string(),
        _ => title.to_string(),
    }
}
