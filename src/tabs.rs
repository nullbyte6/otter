//! One tab: a shell with what is marked on its screen.

use std::path::Path;

use otter_core::Session;
use slint::{Model, VecModel};

use crate::TabInfo;
use crate::elevation;
use crate::selection::Selection;

/// A shell, the name of its profile and its selection.
pub struct Tab {
    pub id: i32,
    pub profile: String,
    pub session: Session,
    pub selection: Option<Selection>,
}

impl Tab {
    /// What the tab bar says about the tab.
    pub fn title(&self) -> String {
        short_title(&self.session.title(), &self.profile)
    }
}

/// Brings the rows of the tab bar up to date, keeping those of the tabs that stay open so
/// that they are not drawn again from nothing. The rows of the closed tabs stay, marked as
/// closing, until the bar has animated them and removes them.
pub fn update_bar(bar: &VecModel<TabInfo>, tabs: &[Tab], active: usize) {
    for (row, shown) in bar.iter().enumerate() {
        if !shown.closing && !tabs.iter().any(|tab: &Tab| tab.id == shown.id) {
            let closing: TabInfo = TabInfo {
                active: false,
                closing: true,
                ..shown
            };
            bar.set_row_data(row, closing);
        }
    }
    let elevated: bool = elevation::is_elevated();
    for (index, tab) in tabs.iter().enumerate() {
        let info: TabInfo = TabInfo {
            id: tab.id,
            title: tab.title().into(),
            active: index == active,
            closing: false,
            elevated,
        };
        match row_of(bar, tab.id) {
            Some(row) if bar.row_data(row).as_ref() != Some(&info) => bar.set_row_data(row, info),
            Some(_) => {}
            None => bar.push(info),
        }
    }
}

/// Removes the row of a tab that has finished closing.
pub fn remove_row(bar: &VecModel<TabInfo>, id: i32) {
    if let Some(row) = row_of(bar, id) {
        bar.remove(row);
    }
}

/// The row that shows a tab.
fn row_of(bar: &VecModel<TabInfo>, id: i32) -> Option<usize> {
    bar.iter().position(|shown: TabInfo| shown.id == id)
}

/// A title that is the path of a program is cut to the name of the program. A program that
/// gave none is called like its profile.
fn short_title(title: &str, profile: &str) -> String {
    let path: &Path = Path::new(title);
    let is_program: bool = path
        .extension()
        .is_some_and(|extension: &std::ffi::OsStr| extension.eq_ignore_ascii_case("exe"));
    let name: Option<&str> = path.file_stem().and_then(std::ffi::OsStr::to_str);
    match name {
        Some(name) if is_program => name.to_string(),
        _ if title.is_empty() => profile.to_string(),
        _ => title.to_string(),
    }
}
