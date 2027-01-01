//! Colors of the theme and of the palette of 256 colors.

use otter_core::{Color, Style};

use crate::themes::Theme;

/// Red, green and blue.
pub type Rgb = [u8; 3];

/// Colors that a theme gives to the terminal.
#[derive(Clone, Copy, PartialEq)]
pub struct Scheme {
    pub foreground: Rgb,
    pub background: Rgb,
    pub cursor: Rgb,
    pub selection: Rgb,
    pub found: Rgb,
    basic: [Rgb; 16],
}

impl Scheme {
    /// The colors of an appearance, from 1, light, to 5, black, with the cursor of the accent
    /// and a selection tinted by it.
    pub fn new(appearance: u8, accent: Rgb) -> Self {
        let (foreground, background, basic): (Rgb, Rgb, [Rgb; 16]) = match appearance {
            1 => ([56, 58, 66], [250, 250, 250], LIGHT),
            2 => ([56, 58, 66], [232, 232, 232], LIGHT),
            3 => ([204, 204, 204], [28, 28, 28], DARK),
            5 => ([204, 204, 204], [0, 0, 0], DARK),
            _ => ([204, 204, 204], [12, 12, 12], DARK),
        };
        let selection: Rgb = blend(accent, background, 0.5);
        Self {
            foreground,
            background,
            cursor: accent,
            selection,
            found: blend(selection, background, 0.5),
            basic,
        }
    }

    /// The colors of a theme.
    pub fn themed(theme: &Theme) -> Self {
        Self {
            foreground: theme.foreground,
            background: theme.background,
            cursor: theme.cursor,
            selection: theme.selection,
            found: blend(theme.selection, theme.background, 0.5),
            basic: theme.basic,
        }
    }

    /// The colors some way, from 0 to 1, between these and others.
    pub fn toward(self, other: Self, way: f32) -> Self {
        let mix = |from: Rgb, to: Rgb| blend(from, to, way);
        Self {
            foreground: mix(self.foreground, other.foreground),
            background: mix(self.background, other.background),
            cursor: mix(self.cursor, other.cursor),
            selection: mix(self.selection, other.selection),
            found: mix(self.found, other.found),
            basic: std::array::from_fn(|index: usize| mix(self.basic[index], other.basic[index])),
        }
    }
}

/// The color some way, from 0 to 1, between two.
pub fn blend(from: Rgb, to: Rgb, way: f32) -> Rgb {
    std::array::from_fn(|channel: usize| {
        let start: f32 = f32::from(from[channel]);
        (start + (f32::from(to[channel]) - start) * way).round() as u8
    })
}

/// The sixteen basic colors of the dark themes, those of the Campbell scheme of Windows.
const DARK: [Rgb; 16] = [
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

/// The sixteen basic colors of the light theme, dark enough to read on it.
const LIGHT: [Rgb; 16] = [
    [56, 58, 66],
    [202, 18, 67],
    [50, 130, 50],
    [152, 104, 1],
    [1, 100, 188],
    [166, 38, 164],
    [9, 125, 150],
    [120, 122, 130],
    [79, 82, 94],
    [228, 86, 73],
    [80, 161, 79],
    [193, 132, 1],
    [64, 120, 242],
    [188, 63, 188],
    [15, 145, 170],
    [40, 42, 48],
];

/// Levels of each channel in the color cube of the palette.
const CUBE_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

/// Colors of the text and of the background of a style.
pub fn resolve(style: Style, scheme: &Scheme) -> (Rgb, Rgb) {
    let mut foreground: Rgb = rgb(style.foreground, scheme.foreground, scheme);
    let mut background: Rgb = rgb(style.background, scheme.background, scheme);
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
fn rgb(color: Color, default: Rgb, scheme: &Scheme) -> Rgb {
    match color {
        Color::Default => default,
        Color::Rgb(red, green, blue) => [red, green, blue],
        Color::Indexed(number) => palette(number, scheme),
    }
}

/// Entry of the palette: basic colors, then a color cube, then grays.
fn palette(number: u8, scheme: &Scheme) -> Rgb {
    match number {
        0..16 => scheme.basic[usize::from(number)],
        16..232 => {
            let position: usize = usize::from(number - 16);
            [position / 36, position / 6 % 6, position % 6].map(|level: usize| CUBE_LEVELS[level])
        }
        _ => [8 + (number - 232) * 10; 3],
    }
}
