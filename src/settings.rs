//! What the user chose about the look of Otter, kept between runs.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::Setting;

/// Accent colors offered besides the one of Windows: the coral of Koi and its others.
pub const ACCENTS: [[u8; 3]; 8] = [
    [255, 122, 110],
    [13, 148, 136],
    [22, 140, 70],
    [37, 99, 235],
    [124, 58, 237],
    [202, 138, 4],
    [217, 100, 20],
    [219, 39, 119],
];

/// Fonts offered for the terminal when installed. The first ones have the icons of prompts.
pub const TERMINAL_FONTS: [&str; 6] = [
    "JetBrainsMonoNL NFM",
    "JetBrainsMono NFM",
    "CaskaydiaMono NFM",
    "Cascadia Mono",
    "Cascadia Code",
    "Consolas",
];

/// Fonts offered for the interface when installed.
pub const INTERFACE_FONTS: [&str; 6] = [
    "Segoe UI",
    "Inter",
    "Bahnschrift",
    "Verdana",
    "Cascadia Mono",
    "JetBrainsMonoNL NFM",
];

/// The fonts of each list that are installed, never empty.
pub struct Fonts {
    pub terminal: Vec<&'static str>,
    pub interface: Vec<&'static str>,
}

/// The choices of the user.
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: u8,
    pub accent: i32,
    pub roundness: i32,
    pub interface_size: i32,
    pub interface_font: String,
    pub terminal_size: i32,
    pub terminal_font: String,
    pub animations: bool,
}

impl Default for Settings {
    /// The look of a new installation. Empty fonts stand for the first installed one.
    fn default() -> Self {
        Self {
            theme: 0,
            accent: 0,
            roundness: 100,
            interface_size: 13,
            interface_font: String::new(),
            terminal_size: 15,
            terminal_font: String::new(),
            animations: true,
        }
    }
}

impl Settings {
    /// Reads the saved choices, or takes the default ones, with fonts that are installed.
    pub fn load(fonts: &Fonts) -> Self {
        let mut settings: Self = settings_file()
            .and_then(|path: PathBuf| std::fs::read(path).ok())
            .and_then(|content: Vec<u8>| serde_json::from_slice(&content).ok())
            .unwrap_or_default();
        keep_installed(&mut settings.terminal_font, &fonts.terminal);
        keep_installed(&mut settings.interface_font, &fonts.interface);
        settings
    }

    /// Writes the choices to the settings file.
    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = settings_file() else {
            return Ok(());
        };
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(path, serde_json::to_vec_pretty(self)?)
    }

    /// Applies a change of the panel.
    ///
    /// The theme and the accent take `value` as it is. The others move one step towards
    /// its sign, and the animations switch.
    pub fn change(&mut self, setting: Setting, value: i32, fonts: &Fonts) {
        let step: i32 = value.signum();
        match setting {
            Setting::Theme => self.theme = value.clamp(0, 2) as u8,
            Setting::Accent => self.accent = value.clamp(-1, ACCENTS.len() as i32 - 1),
            Setting::Roundness => self.roundness = (self.roundness + 10 * step).clamp(0, 150),
            Setting::InterfaceSize => {
                self.interface_size = (self.interface_size + step).clamp(11, 18);
            }
            Setting::InterfaceFont => {
                self.interface_font = neighbor(&fonts.interface, &self.interface_font, step);
            }
            Setting::TerminalSize => {
                self.terminal_size = (self.terminal_size + step).clamp(10, 28);
            }
            Setting::TerminalFont => {
                self.terminal_font = neighbor(&fonts.terminal, &self.terminal_font, step);
            }
            Setting::Animations => self.animations = !self.animations,
        }
    }
}

/// Where the settings are kept.
fn settings_file() -> Option<PathBuf> {
    dirs::config_dir().map(|folder: PathBuf| folder.join("Otter").join("settings.json"))
}

/// Replaces a font that is not among the installed ones with the first of them.
fn keep_installed(font: &mut String, installed: &[&str]) {
    if !installed.contains(&font.as_str()) {
        *font = installed[0].to_string();
    }
}

/// The font some places away in a list, going around the ends.
fn neighbor(fonts: &[&str], current: &str, places: i32) -> String {
    let index: i32 = fonts
        .iter()
        .position(|font: &&str| *font == current)
        .unwrap_or(0) as i32;
    let next: i32 = (index + places).rem_euclid(fonts.len() as i32);
    fonts[next as usize].to_string()
}
