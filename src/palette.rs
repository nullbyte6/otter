//! What the palette lists: the commands, each with its shortcut, the shells that a new tab
//! can run and the settings, each with the control that changes it.

use slint::{Color, ModelRc, VecModel};

use crate::keyboard::Command;
use crate::profiles::Profile;
use crate::settings::{ACCENTS, Fonts, Settings};
use crate::{AppWindow, PaletteEntry, PaletteKind, Setting};

/// Every command of the palette: its name, its shortcut and what it runs.
const COMMANDS: [(&str, &str, Command); 22] = [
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
    (
        "Select the previous command",
        "Ctrl+Shift+Up",
        Command::PreviousPrompt,
    ),
    (
        "Select the next command",
        "Ctrl+Shift+Down",
        Command::NextPrompt,
    ),
    ("Page up", "Shift+PageUp", Command::PageUp),
    ("Page down", "Shift+PageDown", Command::PageDown),
    ("Zoom in", "Ctrl++", Command::ZoomIn),
    ("Zoom out", "Ctrl+-", Command::ZoomOut),
    ("Reset zoom", "Ctrl+0", Command::ZoomReset),
    (
        "Make Otter the default terminal",
        "",
        Command::MakeDefaultTerminal,
    ),
    (
        "Restore the previous default terminal",
        "",
        Command::RestoreDefaultTerminal,
    ),
    (
        "Add or remove \"Open in Otter\" in folders",
        "",
        Command::ToggleContextMenu,
    ),
];

/// Every setting of the palette, with its name.
const SETTINGS: [(&str, Setting); 15] = [
    ("App theme", Setting::Appearance),
    ("Terminal color theme", Setting::ColorTheme),
    ("Cursor with the accent color", Setting::AccentCursor),
    ("Accent color", Setting::Accent),
    ("Custom accent color", Setting::CustomAccent),
    ("Corner roundness", Setting::Roundness),
    ("Interface font", Setting::InterfaceFont),
    ("Interface text size", Setting::InterfaceSize),
    ("Code font", Setting::TerminalFont),
    ("Code size", Setting::TerminalSize),
    ("Padding", Setting::Padding),
    ("Default shell", Setting::DefaultProfile),
    ("Save command history", Setting::SaveHistory),
    ("Hide secrets on screen", Setting::HideSecrets),
    ("Animations", Setting::Animations),
];

/// Names of the themes, in the order of their numbers.
const THEMES: [&str; 5] = ["Light", "Soft light", "Dark", "Deep dark", "OLED black"];

/// Names of the accents, in the order of their colors.
const ACCENT_NAMES: [&str; 8] = [
    "Coral", "Teal", "Green", "Blue", "Purple", "Gold", "Orange", "Pink",
];

/// A listed row.
#[derive(Clone, Copy)]
enum Item {
    Command(Command),
    Shell(usize),
    Setting(Setting),
}

/// What the settings are read from to list them.
#[derive(Clone, Copy)]
pub struct Values<'a> {
    pub settings: &'a Settings,
    pub fonts: &'a Fonts,
    pub profiles: &'a [Profile],
}

/// The rows listed for what was last searched.
#[derive(Default)]
pub struct Palette {
    query: String,
    shown: Vec<Item>,
}

impl Palette {
    /// Lists the commands, shells and settings whose name or shortcut holds every word of
    /// the query. The word "setting" finds all the settings, and "shell" or "profile" all
    /// the shells.
    pub fn search(&mut self, window: &AppWindow, query: &str, values: Values<'_>) {
        self.query = query.to_string();
        self.list(window, values);
    }

    /// Lists again what was last searched, with the values the settings have now.
    pub fn list(&mut self, window: &AppWindow, values: Values<'_>) {
        let words: Vec<String> = self
            .query
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        let matches = |text: String| {
            let text: String = text.to_lowercase();
            words.iter().all(|word: &String| text.contains(word))
        };
        let commands = COMMANDS
            .iter()
            .filter(|(name, shortcut, _)| matches(format!("{name} {shortcut}")))
            .map(|(name, shortcut, command): &(&str, &str, Command)| {
                let row: PaletteEntry = PaletteEntry {
                    name: (*name).into(),
                    value: (*shortcut).into(),
                    ..PaletteEntry::default()
                };
                (Item::Command(*command), row)
            });
        let shells = values
            .profiles
            .iter()
            .enumerate()
            .filter(|(_, profile)| matches(format!("Open {} shell profile", profile.name)))
            .map(|(index, profile): (usize, &Profile)| {
                let row: PaletteEntry = PaletteEntry {
                    name: format!("Open {}", profile.name).into(),
                    value: "New tab".into(),
                    ..PaletteEntry::default()
                };
                (Item::Shell(index), row)
            });
        let settings = SETTINGS
            .iter()
            .filter(|(name, _)| matches(format!("{name} setting")))
            .map(|(name, setting): &(&str, Setting)| {
                (Item::Setting(*setting), describe(name, *setting, values))
            });
        let (shown, rows): (Vec<Item>, Vec<PaletteEntry>) =
            commands.chain(shells).chain(settings).unzip();
        self.shown = shown;
        window.set_palette_entries(ModelRc::new(VecModel::from(rows)));
    }

    /// The command of a listed row, if it is one.
    pub fn command(&self, index: i32) -> Option<Command> {
        match self.item(index)? {
            Item::Command(command) => Some(command),
            Item::Shell(_) | Item::Setting(_) => None,
        }
    }

    /// The place of the shell of a listed row, if it is one.
    pub fn shell(&self, index: i32) -> Option<usize> {
        match self.item(index)? {
            Item::Shell(shell) => Some(shell),
            Item::Command(_) | Item::Setting(_) => None,
        }
    }

    /// The setting of a listed row, if it is one.
    pub fn setting(&self, index: i32) -> Option<Setting> {
        match self.item(index)? {
            Item::Setting(setting) => Some(setting),
            Item::Command(_) | Item::Shell(_) => None,
        }
    }

    /// A listed row.
    fn item(&self, index: i32) -> Option<Item> {
        usize::try_from(index)
            .ok()
            .and_then(|index: usize| self.shown.get(index))
            .copied()
    }
}

/// The value that a setting takes when moved some places back or forwards. A switch goes
/// off backwards and on forwards, and is flipped by zero places.
pub fn moved(setting: Setting, places: i32, values: Values<'_>) -> Option<i32> {
    let settings: &Settings = values.settings;
    let switch = |on: bool| match places {
        0 => i32::from(!on),
        _ => i32::from(places > 0),
    };
    let place = |fonts: &[String], chosen: &str| {
        let index: usize = fonts
            .iter()
            .position(|font: &String| font == chosen)
            .unwrap_or(0);
        index as i32 + places
    };
    let value: i32 = match setting {
        Setting::Appearance => i32::from(settings.appearance) + places,
        Setting::Accent => settings.accent + places,
        Setting::Roundness => settings.roundness + places * 10,
        Setting::Padding => settings.padding + places * 2,
        Setting::InterfaceSize => settings.interface_size + places,
        Setting::TerminalSize => settings.terminal_size + places,
        Setting::InterfaceFont => place(&values.fonts.interface, &settings.interface_font),
        Setting::TerminalFont => place(&values.fonts.terminal, &settings.terminal_font),
        Setting::DefaultProfile => settings.profile(values.profiles)? as i32 + places,
        Setting::Animations => switch(settings.animations),
        Setting::SaveHistory => switch(settings.save_history),
        Setting::HideSecrets => switch(settings.hide_secrets),
        Setting::AccentCursor => switch(settings.accent_cursor),
        Setting::ColorTheme => place(&values.fonts.themes, &settings.color_theme),
        Setting::CustomAccent => return None,
    };
    Some(value)
}

/// The color written as six hexadecimal digits, with or without `#`, as one number.
pub fn parse_color(text: &str) -> Option<i32> {
    let digits: &str = text.trim().trim_start_matches('#');
    let valid: bool =
        digits.len() == 6 && digits.chars().all(|digit: char| digit.is_ascii_hexdigit());
    valid
        .then(|| i32::from_str_radix(digits, 16).ok())
        .flatten()
}

/// How the palette shows a setting.
fn describe(name: &str, setting: Setting, values: Values<'_>) -> PaletteEntry {
    let settings: &Settings = values.settings;
    let [red, green, blue]: [u8; 3] = settings.custom_accent;
    let (kind, value, checked): (PaletteKind, String, bool) = match setting {
        Setting::Appearance => {
            let theme: usize = usize::from(settings.appearance.saturating_sub(1));
            let name: &str = THEMES.get(theme).copied().unwrap_or_default();
            (PaletteKind::Stepper, name.to_string(), false)
        }
        Setting::Accent => (PaletteKind::Stepper, accent_name(settings.accent), false),
        Setting::CustomAccent => {
            let digits: String = format!("#{red:02x}{green:02x}{blue:02x}");
            (PaletteKind::Color, digits, false)
        }
        Setting::Roundness => (
            PaletteKind::Stepper,
            format!("{}%", settings.roundness),
            false,
        ),
        Setting::Padding => (PaletteKind::Stepper, pixels(settings.padding), false),
        Setting::InterfaceSize => (PaletteKind::Stepper, pixels(settings.interface_size), false),
        Setting::TerminalSize => (PaletteKind::Stepper, pixels(settings.terminal_size), false),
        Setting::InterfaceFont => (PaletteKind::Stepper, settings.interface_font.clone(), false),
        Setting::TerminalFont => (PaletteKind::Stepper, settings.terminal_font.clone(), false),
        Setting::DefaultProfile => (
            PaletteKind::Stepper,
            settings.default_profile.clone(),
            false,
        ),
        Setting::Animations => (PaletteKind::Toggle, String::new(), settings.animations),
        Setting::SaveHistory => (PaletteKind::Toggle, String::new(), settings.save_history),
        Setting::HideSecrets => (PaletteKind::Toggle, String::new(), settings.hide_secrets),
        Setting::AccentCursor => (PaletteKind::Toggle, String::new(), settings.accent_cursor),
        Setting::ColorTheme => (PaletteKind::Stepper, settings.color_theme.clone(), false),
    };
    PaletteEntry {
        name: name.into(),
        value: value.into(),
        kind,
        checked,
        tint: Color::from_rgb_u8(red, green, blue),
    }
}

/// Name of an accent: the one of Windows, one of the offered ones or the custom one.
fn accent_name(accent: i32) -> String {
    let name: &str = match usize::try_from(accent) {
        Ok(index) if index < ACCENTS.len() => ACCENT_NAMES[index],
        Ok(_) => "Custom",
        Err(_) => "Windows",
    };
    name.to_string()
}

/// A size in logical pixels.
fn pixels(size: i32) -> String {
    format!("{size} px")
}
