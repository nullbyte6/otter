//! Gives the settings to the interface.

use slint::{Color, ComponentHandle, ModelRc, SharedString, VecModel};

use crate::colors::{Rgb, Scheme, blend};
use crate::fade::{Chrome, Colors, Fade};
use crate::profiles::Profile;
use crate::settings::{ACCENTS, Fonts, Settings};
use crate::themes::{self, Theme};
use crate::{AppWindow, GlobalShortcut, Look, SettingsView};

/// Gives the window the saved colors and shapes before the rest of Otter loads.
pub fn preview(window: &AppWindow) {
    let settings: Settings = Settings::read();
    show_look(window, &settings);
    let wanted: Colors = colors(&settings, &themes::load(), accent(window));
    Fade::default().show(window, wanted, false);
}

/// Gives the window the accent, shapes, typeface and motion of the settings.
fn show_look(window: &AppWindow, settings: &Settings) {
    let look: Look<'_> = window.global::<Look>();
    look.set_system_accent(settings.accent < 0);
    let chosen: Rgb = usize::try_from(settings.accent)
        .ok()
        .and_then(|index: usize| ACCENTS.get(index).copied())
        .unwrap_or(settings.custom_accent);
    look.set_chosen_accent(color(chosen));
    look.set_roundness(settings.roundness as f32 / 100.0);
    look.set_font(settings.interface_font.as_str().into());
    look.set_text_size(settings.interface_size as f32);
    look.set_animations(settings.animations);
}

/// Shows the settings in the window and in its panel.
pub fn show(window: &AppWindow, settings: &Settings, fonts: &Fonts, profiles: &[Profile]) {
    show_look(window, settings);
    let accents: Vec<Color> = ACCENTS.into_iter().map(color).collect();
    window.set_accents(ModelRc::new(VecModel::from(accents)));
    let shells: Vec<String> = profiles
        .iter()
        .map(|profile: &Profile| profile.name.clone())
        .collect();
    let folders: Vec<String> = shells
        .iter()
        .map(|name: &String| {
            settings
                .start_folders
                .get(name)
                .map(|folder: &std::path::PathBuf| folder.display().to_string())
                .unwrap_or_default()
        })
        .collect();
    window
        .global::<GlobalShortcut>()
        .set_name(settings.global_shortcut.name().into());
    window.set_profiles(names(&shells));
    window.set_start_folders(names(&folders));
    window.set_interface_fonts(names(&fonts.interface));
    window.set_terminal_fonts(names(&fonts.terminal));
    window.set_color_themes(names(&fonts.themes));
    window.set_settings(SettingsView {
        appearance: i32::from(settings.appearance),
        save_history: settings.save_history,
        hide_secrets: settings.hide_secrets,
        color_theme: place(&fonts.themes, &settings.color_theme),
        accent_cursor: settings.accent_cursor,
        default_profile: settings
            .profile(profiles)
            .map_or(0, |index: usize| index as i32),
        accent: settings.accent,
        custom_accent: color(settings.custom_accent),
        roundness: settings.roundness,
        padding: settings.padding,
        interface_size: settings.interface_size,
        interface_font: place(&fonts.interface, &settings.interface_font),
        terminal_size: settings.terminal_size,
        terminal_font: place(&fonts.terminal, &settings.terminal_font),
    });
}

/// The colors that the settings ask for: those of the chosen theme, which the bars and
/// panels follow, or else those of the appearance.
pub fn colors(settings: &Settings, themes: &[Theme], accent: Rgb) -> Colors {
    let theme: Option<&Theme> = themes
        .iter()
        .find(|theme: &&Theme| theme.name == settings.color_theme);
    let mut colors: Colors = match theme {
        Some(theme) => {
            let mix = |way: f32| blend(theme.background, theme.foreground, way);
            Colors {
                scheme: Scheme::themed(theme),
                chrome: Chrome {
                    background: theme.background,
                    bar: mix(0.08),
                    hover: mix(0.18),
                    text: theme.foreground,
                    muted: mix(0.65),
                },
            }
        }
        None => Colors {
            scheme: Scheme::new(settings.appearance, accent),
            chrome: chrome(settings.appearance),
        },
    };
    if settings.accent_cursor {
        colors.scheme.cursor = accent;
    }
    colors
}

/// The colors of the bars and panels of an appearance, from 1, light, to 5, black.
fn chrome(appearance: u8) -> Chrome {
    let (background, bar, hover): (u8, u8, u8) = match appearance {
        1 => (250, 232, 216),
        2 => (232, 214, 200),
        3 => (28, 43, 61),
        5 => (0, 17, 38),
        _ => (12, 31, 51),
    };
    let (text, muted): (u8, u8) = match appearance {
        1 | 2 => (28, 92),
        _ => (242, 153),
    };
    Chrome {
        background: [background; 3],
        bar: [bar; 3],
        hover: [hover; 3],
        text: [text; 3],
        muted: [muted; 3],
    }
}

/// The accent color in use, which may be the one of Windows.
pub fn accent(window: &AppWindow) -> Rgb {
    let accent: Color = window.global::<Look>().get_accent();
    [accent.red(), accent.green(), accent.blue()]
}

/// Names as the interface lists them.
fn names(fonts: &[String]) -> ModelRc<SharedString> {
    let names: Vec<SharedString> = fonts
        .iter()
        .map(|font: &String| SharedString::from(font.as_str()))
        .collect();
    ModelRc::new(VecModel::from(names))
}

/// Place of a font in its list.
fn place(fonts: &[String], chosen: &str) -> i32 {
    fonts
        .iter()
        .position(|font: &String| font == chosen)
        .unwrap_or(0) as i32
}

/// A color as Slint takes it.
fn color([red, green, blue]: Rgb) -> Color {
    Color::from_rgb_u8(red, green, blue)
}
