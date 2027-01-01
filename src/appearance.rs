//! Gives the settings to the interface.

use slint::{Color, ComponentHandle, ModelRc, SharedString, VecModel};

use crate::colors::Rgb;
use crate::profiles::Profile;
use crate::settings::{ACCENTS, Fonts, Settings};
use crate::{AppWindow, Look, SettingsView};

/// Shows the settings in the window and in its panel.
pub fn show(window: &AppWindow, settings: &Settings, fonts: &Fonts, profiles: &[Profile]) {
    let look: Look<'_> = window.global::<Look>();
    look.set_appearance(i32::from(settings.appearance));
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
    window.set_profiles(names(&shells));
    window.set_start_folders(names(&folders));
    window.set_interface_fonts(names(&fonts.interface));
    window.set_terminal_fonts(names(&fonts.terminal));
    window.set_settings(SettingsView {
        appearance: i32::from(settings.appearance),
        save_history: settings.save_history,
        hide_secrets: settings.hide_secrets,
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
