//! Color themes of the terminal: those that come with Otter and those of the themes folder,
//! written as the color schemes of Windows Terminal are.

use std::path::PathBuf;

use serde::Deserialize;

use crate::colors::Rgb;

/// Name of the choice that makes the terminal follow the look of the application.
pub const AUTOMATIC: &str = "Automatic";

/// A color theme of the terminal.
#[derive(Clone)]
pub struct Theme {
    pub name: String,
    pub background: Rgb,
    pub foreground: Rgb,
    pub cursor: Rgb,
    pub selection: Rgb,
    pub basic: [Rgb; 16],
}

/// A theme as its file writes it, with each color as `#rrggbb`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Scheme {
    name: Option<String>,
    background: String,
    foreground: String,
    cursor_color: Option<String>,
    selection_background: Option<String>,
    black: String,
    red: String,
    green: String,
    yellow: String,
    blue: String,
    purple: String,
    cyan: String,
    white: String,
    bright_black: String,
    bright_red: String,
    bright_green: String,
    bright_yellow: String,
    bright_blue: String,
    bright_purple: String,
    bright_cyan: String,
    bright_white: String,
}

/// The themes that come with Otter: name, background, foreground, cursor, selection and
/// the sixteen basic colors.
const INCLUDED: [(&str, [u32; 4], [u32; 16]); 7] = [
    (
        "Catppuccin Mocha",
        [0x1e1e2e, 0xcdd6f4, 0xf5e0dc, 0x585b70],
        [
            0x45475a, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xbac2de,
            0x585b70, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xa6adc8,
        ],
    ),
    (
        "Dracula",
        [0x282a36, 0xf8f8f2, 0xf8f8f2, 0x44475a],
        [
            0x21222c, 0xff5555, 0x50fa7b, 0xf1fa8c, 0xbd93f9, 0xff79c6, 0x8be9fd, 0xf8f8f2,
            0x6272a4, 0xff6e6e, 0x69ff94, 0xffffa5, 0xd6acff, 0xff92df, 0xa4ffff, 0xffffff,
        ],
    ),
    (
        "Gruvbox Dark",
        [0x282828, 0xebdbb2, 0xebdbb2, 0x504945],
        [
            0x282828, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0xa89984,
            0x928374, 0xfb4934, 0xb8bb26, 0xfabd2f, 0x83a598, 0xd3869b, 0x8ec07c, 0xebdbb2,
        ],
    ),
    (
        "Nord",
        [0x2e3440, 0xd8dee9, 0xd8dee9, 0x434c5e],
        [
            0x3b4252, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x88c0d0, 0xe5e9f0,
            0x4c566a, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x8fbcbb, 0xeceff4,
        ],
    ),
    (
        "Tokyo Night",
        [0x1a1b26, 0xc0caf5, 0xc0caf5, 0x33467c],
        [
            0x15161e, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xa9b1d6,
            0x414868, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xc0caf5,
        ],
    ),
    (
        "Solarized Dark",
        [0x002b36, 0x839496, 0x93a1a1, 0x073642],
        [
            0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xeee8d5,
            0x586e75, 0xcb4b16, 0x859900, 0xb58900, 0x268bd2, 0x6c71c4, 0x2aa198, 0xfdf6e3,
        ],
    ),
    (
        "Solarized Light",
        [0xfdf6e3, 0x657b83, 0x586e75, 0xeee8d5],
        [
            0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xeee8d5,
            0x002b36, 0xcb4b16, 0x586e75, 0x657b83, 0x839496, 0x6c71c4, 0x93a1a1, 0xfdf6e3,
        ],
    ),
];

/// The included themes followed by those of the themes folder, which is created if missing.
pub fn load() -> Vec<Theme> {
    let mut themes: Vec<Theme> = INCLUDED.iter().map(included).collect();
    let Some(folder) = dirs::home_dir().map(|home: PathBuf| home.join(".otter").join("themes"))
    else {
        return themes;
    };
    if let Err(error) = std::fs::create_dir_all(&folder) {
        eprintln!("Otter could not create the themes folder: {error}");
    }
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry: std::fs::DirEntry| entry.path())
        .filter(|path: &PathBuf| path.extension().is_some_and(|kind| kind == "json"))
        .collect();
    paths.sort();
    for path in paths {
        match read(&path) {
            Some(theme) if themes.iter().all(|known: &Theme| known.name != theme.name) => {
                themes.push(theme);
            }
            Some(_) => {}
            None => eprintln!("Otter could not read the theme {}", path.display()),
        }
    }
    themes
}

/// One of the included themes.
fn included(
    (name, [background, foreground, cursor, selection], basic): &(&str, [u32; 4], [u32; 16]),
) -> Theme {
    Theme {
        name: (*name).to_string(),
        background: rgb(*background),
        foreground: rgb(*foreground),
        cursor: rgb(*cursor),
        selection: rgb(*selection),
        basic: basic.map(rgb),
    }
}

/// The theme of a file, named after the file when it does not say its name.
fn read(path: &std::path::Path) -> Option<Theme> {
    let scheme: Scheme = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let foreground: Rgb = parse(&scheme.foreground)?;
    let background: Rgb = parse(&scheme.background)?;
    let written: [&String; 16] = [
        &scheme.black,
        &scheme.red,
        &scheme.green,
        &scheme.yellow,
        &scheme.blue,
        &scheme.purple,
        &scheme.cyan,
        &scheme.white,
        &scheme.bright_black,
        &scheme.bright_red,
        &scheme.bright_green,
        &scheme.bright_yellow,
        &scheme.bright_blue,
        &scheme.bright_purple,
        &scheme.bright_cyan,
        &scheme.bright_white,
    ];
    let mut basic: [Rgb; 16] = [[0; 3]; 16];
    for (color, text) in basic.iter_mut().zip(written) {
        *color = parse(text)?;
    }
    let name: String = match scheme.name {
        Some(name) => name,
        None => path.file_stem()?.to_string_lossy().into_owned(),
    };
    Some(Theme {
        name,
        background,
        foreground,
        cursor: scheme
            .cursor_color
            .as_deref()
            .and_then(parse)
            .unwrap_or(foreground),
        selection: scheme
            .selection_background
            .as_deref()
            .and_then(parse)
            .unwrap_or(basic[8]),
        basic,
    })
}

/// A color written as `#rrggbb`.
fn parse(text: &str) -> Option<Rgb> {
    let digits: &str = text
        .strip_prefix('#')
        .filter(|digits: &&str| digits.len() == 6)?;
    u32::from_str_radix(digits, 16).ok().map(rgb)
}

/// The color of a number written as `0xrrggbb`.
fn rgb(number: u32) -> Rgb {
    let [_, red, green, blue]: [u8; 4] = number.to_be_bytes();
    [red, green, blue]
}
