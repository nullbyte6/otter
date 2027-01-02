//! What the user chose about the look of Otter, kept between runs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Setting;
use crate::arguments;
use crate::hotkey::Shortcut;
use crate::profiles::Profile;
use crate::themes::AUTOMATIC;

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

/// The fonts and the color themes of each list that can be chosen, never empty.
pub struct Fonts {
    pub terminal: Vec<String>,
    pub interface: Vec<String>,
    pub themes: Vec<String>,
}

/// The choices of the user. Start folders are kept by the name of their profile.
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub appearance: u8,
    pub accent: i32,
    pub custom_accent: [u8; 3],
    pub roundness: i32,
    pub padding: i32,
    pub interface_size: i32,
    pub interface_font: String,
    pub terminal_size: i32,
    pub terminal_font: String,
    pub color_theme: String,
    pub accent_cursor: bool,
    pub animations: bool,
    pub save_history: bool,
    pub hide_secrets: bool,
    pub global_shortcut: Shortcut,
    pub default_profile: String,
    pub start_folders: BTreeMap<String, PathBuf>,
}

impl Default for Settings {
    /// The look of a new installation. Empty fonts stand for the first installed one.
    fn default() -> Self {
        Self {
            appearance: 4,
            accent: 0,
            custom_accent: ACCENTS[0],
            roundness: 100,
            padding: 8,
            interface_size: 13,
            interface_font: String::new(),
            terminal_size: 15,
            terminal_font: String::new(),
            color_theme: AUTOMATIC.to_string(),
            accent_cursor: false,
            animations: true,
            save_history: true,
            hide_secrets: true,
            global_shortcut: Shortcut::default(),
            default_profile: String::new(),
            start_folders: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// Reads the saved choices, or takes the default ones, with fonts that are installed
    /// and a shell that is found. The sandbox leaves the chosen shell as it is.
    pub fn load(fonts: &Fonts, profiles: &[Profile]) -> Self {
        let mut settings: Self = Self::read();
        keep_installed(&mut settings.terminal_font, &fonts.terminal);
        keep_installed(&mut settings.interface_font, &fonts.interface);
        keep_installed(&mut settings.color_theme, &fonts.themes);
        if arguments::sandbox().is_none()
            && settings.profile(profiles).is_none()
            && let Some(first) = profiles.first()
        {
            settings.default_profile.clone_from(&first.name);
        }
        settings
    }

    /// The saved choices as they are, or the default ones.
    pub fn read() -> Self {
        settings_file()
            .and_then(|path: PathBuf| std::fs::read(path).ok())
            .and_then(|content: Vec<u8>| serde_json::from_slice(&content).ok())
            .unwrap_or_default()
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

    /// The place of the default shell among the found ones.
    pub fn profile(&self, profiles: &[Profile]) -> Option<usize> {
        profiles
            .iter()
            .position(|profile: &Profile| profile.name == self.default_profile)
    }

    /// Keeps the folder where a shell starts, or forgets it when there is none.
    pub fn set_start_folder(&mut self, profile: &str, folder: Option<&Path>) {
        match folder {
            Some(folder) => self
                .start_folders
                .insert(profile.to_string(), folder.to_path_buf()),
            None => self.start_folders.remove(profile),
        };
    }

    /// Applies a change of the panel. A font or a shell is given by its place among the
    /// ones that can be chosen.
    pub fn change(&mut self, setting: Setting, value: i32, fonts: &Fonts, profiles: &[Profile]) {
        match setting {
            Setting::Appearance => self.appearance = value.clamp(1, 5) as u8,
            Setting::Accent => self.accent = value.clamp(-1, ACCENTS.len() as i32),
            Setting::CustomAccent => {
                let [_, red, green, blue]: [u8; 4] = value.to_be_bytes();
                self.custom_accent = [red, green, blue];
            }
            Setting::Roundness => self.roundness = value.clamp(0, 150),
            Setting::Padding => self.padding = value.clamp(0, 32),
            Setting::InterfaceSize => self.interface_size = value.clamp(11, 18),
            Setting::InterfaceFont => choose(&mut self.interface_font, &fonts.interface, value),
            Setting::TerminalSize => self.terminal_size = value.clamp(10, 28),
            Setting::TerminalFont => choose(&mut self.terminal_font, &fonts.terminal, value),
            Setting::Animations => self.animations = value != 0,
            Setting::ColorTheme => choose(&mut self.color_theme, &fonts.themes, value),
            Setting::AccentCursor => self.accent_cursor = value != 0,
            Setting::SaveHistory => self.save_history = value != 0,
            Setting::HideSecrets => self.hide_secrets = value != 0,
            Setting::DefaultProfile => {
                if let Some(profile) = usize::try_from(value)
                    .ok()
                    .and_then(|index: usize| profiles.get(index))
                {
                    self.default_profile.clone_from(&profile.name);
                }
            }
        }
    }
}

/// Where the settings are kept.
fn settings_file() -> Option<PathBuf> {
    dirs::home_dir().map(|folder: PathBuf| folder.join(".otter").join("settings.json"))
}

/// Replaces a font that is not among the installed ones with the first of them.
fn keep_installed(font: &mut String, installed: &[String]) {
    if !installed.contains(font) {
        *font = installed[0].clone();
    }
}

/// Takes the font at a place of the installed ones, if there is one there.
fn choose(font: &mut String, installed: &[String], index: i32) {
    if let Some(chosen) = usize::try_from(index)
        .ok()
        .and_then(|index: usize| installed.get(index))
    {
        font.clone_from(chosen);
    }
}
