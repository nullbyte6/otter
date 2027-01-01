//! The commands that the palette lists, each with its shortcut, and the search over them.

use slint::{ModelRc, VecModel};

use crate::keyboard::Command;
use crate::{AppWindow, PaletteEntry};

/// Every command of the palette: its name, its shortcut and what it runs.
const ENTRIES: [(&str, &str, Command); 19] = [
    ("New tab", "Ctrl+T", Command::NewTab),
    ("Close tab", "Ctrl+W", Command::CloseTab),
    ("Next tab", "Ctrl+Tab", Command::NextTab),
    ("Previous tab", "Ctrl+Shift+Tab", Command::PreviousTab),
    ("Open a shell", "Ctrl+Shift+P", Command::Shells),
    ("Settings", "Ctrl+I", Command::Settings),
    ("Search in the terminal", "Ctrl+Shift+F", Command::Search),
    ("Command history", "Ctrl+Shift+H", Command::History),
    ("Open a link", "Ctrl+Shift+L", Command::Links),
    ("Copy", "Ctrl+Shift+C", Command::Copy),
    ("Paste", "Ctrl+V", Command::Paste),
    ("Copy the last output", "Ctrl+Shift+O", Command::CopyOutput),
    ("Previous command", "Ctrl+Shift+Up", Command::PreviousPrompt),
    ("Next command", "Ctrl+Shift+Down", Command::NextPrompt),
    ("Page up", "Shift+PageUp", Command::PageUp),
    ("Page down", "Shift+PageDown", Command::PageDown),
    ("Zoom in", "Ctrl++", Command::ZoomIn),
    ("Zoom out", "Ctrl+-", Command::ZoomOut),
    ("Reset zoom", "Ctrl+0", Command::ZoomReset),
];

/// The commands listed for what was last searched.
#[derive(Default)]
pub struct Palette {
    shown: Vec<Command>,
}

impl Palette {
    /// Lists the commands whose name or shortcut holds every word of the query.
    pub fn search(&mut self, window: &AppWindow, query: &str) {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let matches: Vec<&(&str, &str, Command)> = ENTRIES
            .iter()
            .filter(|(name, shortcut, _)| {
                let text: String = format!("{name} {shortcut}").to_lowercase();
                words.iter().all(|word: &String| text.contains(word))
            })
            .collect();
        self.shown = matches
            .iter()
            .map(|(_, _, command): &&(&str, &str, Command)| *command)
            .collect();
        let rows: Vec<PaletteEntry> = matches
            .iter()
            .map(
                |(name, shortcut, _): &&(&str, &str, Command)| PaletteEntry {
                    name: (*name).into(),
                    shortcut: (*shortcut).into(),
                },
            )
            .collect();
        window.set_palette_entries(ModelRc::new(VecModel::from(rows)));
    }

    /// The command of a listed row.
    pub fn command(&self, index: i32) -> Option<Command> {
        usize::try_from(index)
            .ok()
            .and_then(|index: usize| self.shown.get(index))
            .copied()
    }
}
