//! Colors of the theme and of the palette of 256 colors.

use otter_core::{Color, Style};

/// Red, green and blue.
pub type Rgb = [u8; 3];

/// Color of the text when none is set.
const FOREGROUND: Rgb = [204, 204, 204];

/// Color of the window.
pub const BACKGROUND: Rgb = [12, 12, 12];

/// Background of the marked text.
pub const SELECTION: Rgb = [38, 79, 120];

/// The sixteen basic colors, those of the Campbell scheme of Windows.
const BASIC: [Rgb; 16] = [
    [12, 12, 12],
    [197, 15, 31],
    [19, 161, 14],
    [193, 156, 0],
    [0, 55, 218],
    [136, 23, 152],
    [58, 150, 221],
    [204, 204, 204],
    [118, 118, 118],
    [231, 72, 86],
    [22, 198, 12],
    [249, 241, 165],
    [59, 120, 255],
    [180, 0, 158],
    [97, 214, 214],
    [242, 242, 242],
];

/// Levels of each channel in the color cube of the palette.
const CUBE_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

/// Colors of the text and of the background of a style.
pub fn resolve(style: Style) -> (Rgb, Rgb) {
    let mut foreground: Rgb = rgb(style.foreground, FOREGROUND);
    let mut background: Rgb = rgb(style.background, BACKGROUND);
    if style.inverse {
        std::mem::swap(&mut foreground, &mut background);
    }
    if style.dim {
        foreground = foreground.map(|channel: u8| (u16::from(channel) * 2 / 3) as u8);
    }
    if style.hidden {
        foreground = background;
    }
    (foreground, background)
}

/// Color of the screen, or `default` when none is set.
fn rgb(color: Color, default: Rgb) -> Rgb {
    match color {
        Color::Default => default,
        Color::Rgb(red, green, blue) => [red, green, blue],
        Color::Indexed(number) => palette(number),
    }
}

/// Entry of the palette: basic colors, then a color cube, then grays.
fn palette(number: u8) -> Rgb {
    match number {
        0..16 => BASIC[usize::from(number)],
        16..232 => {
            let position: usize = usize::from(number - 16);
            [position / 36, position / 6 % 6, position % 6].map(|level: usize| CUBE_LEVELS[level])
        }
        _ => [8 + (number - 232) * 10; 3],
    }
}
