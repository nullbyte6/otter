//! Gives the settings to the interface.

use slint::{Color, ComponentHandle, ModelRc, VecModel};

use crate::colors::Rgb;
use crate::settings::{ACCENTS, Settings};
use crate::{AppWindow, Look, SettingsView};

/// Shows the settings in the window and in its panel.
pub fn show(window: &AppWindow, settings: &Settings) {
    let look: Look<'_> = window.global::<Look>();
    look.set_theme(i32::from(settings.theme));
    look.set_system_accent(settings.accent < 0);
    let chosen: Rgb = usize::try_from(settings.accent)
        .ok()
        .and_then(|index: usize| ACCENTS.get(index).copied())
        .unwrap_or(ACCENTS[0]);
    look.set_chosen_accent(color(chosen));
    look.set_roundness(settings.roundness as f32 / 100.0);
    look.set_font(settings.interface_font.as_str().into());
    look.set_text_size(settings.interface_size as f32);
    look.set_animations(settings.animations);
    let accents: Vec<Color> = ACCENTS.into_iter().map(color).collect();
    window.set_accents(ModelRc::new(VecModel::from(accents)));
    window.set_settings(SettingsView {
        theme: i32::from(settings.theme),
        accent: settings.accent,
        roundness: settings.roundness,
        interface_size: settings.interface_size,
        interface_font: settings.interface_font.as_str().into(),
        terminal_size: settings.terminal_size,
        terminal_font: settings.terminal_font.as_str().into(),
    });
}

/// The accent color in use, which may be the one of Windows.
pub fn accent(window: &AppWindow) -> Rgb {
    let accent: Color = window.global::<Look>().get_accent();
    [accent.red(), accent.green(), accent.blue()]
}

/// A color as Slint takes it.
fn color([red, green, blue]: Rgb) -> Color {
    Color::from_rgb_u8(red, green, blue)
}
