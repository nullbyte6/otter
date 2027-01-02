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
const INCLUDED: [(&str, [u32; 4], [u32; 16]); 22] = [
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
        "GitHub Dark",
        [0x0d1117, 0xf0f6fc, 0x2f81f7, 0x1e4273],
        [
            0x2f3742, 0xff7b72, 0x3fb950, 0xd29922, 0x58a6ff, 0xbe8fff, 0x39c5cf, 0xf0f6fc,
            0x656c76, 0xffa198, 0x56d364, 0xe3b341, 0x79c0ff, 0xd2a8ff, 0x56d4dd, 0xffffff,
        ],
    ),
    (
        "GitHub Dark Dimmed",
        [0x212830, 0xd1d7e0, 0x539bf5, 0x2e4d78],
        [
            0x2f3742, 0xf47067, 0x57ab5a, 0xc69026, 0x539bf5, 0xb083f0, 0x39c5cf, 0xf0f6fc,
            0x656c76, 0xff938a, 0x6bc46d, 0xdaaa3f, 0x6cb6ff, 0xdcbdfb, 0x56d4dd, 0xcdd9e5,
        ],
    ),
    (
        "GitHub Light",
        [0xffffff, 0x1f2328, 0x0969da, 0xbbdfff],
        [
            0x1f2328, 0xcf222e, 0x116329, 0x4d2d00, 0x0969da, 0x8250df, 0x1b7c83, 0x59636e,
            0x393f46, 0xa40e26, 0x1a7f37, 0x633c01, 0x218bff, 0xa475f9, 0x3192aa, 0x818b98,
        ],
    ),
    (
        "GitHub Light Dimmed",
        [0xeff2f5, 0x1f2328, 0x0969da, 0xb1d7f9],
        [
            0x1f2328, 0xcf222e, 0x116329, 0x4d2d00, 0x0969da, 0x8250df, 0x1b7c83, 0x59636e,
            0x393f46, 0xa40e26, 0x1a7f37, 0x633c01, 0x218bff, 0xa475f9, 0x3192aa, 0x818b98,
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
    (
        "Catppuccin Latte",
        [0xeff1f5, 0x4c4f69, 0xdc8a78, 0xacb0be],
        [
            0x5c5f77, 0xd20f39, 0x40a02b, 0xdf8e1d, 0x1e66f5, 0xea76cb, 0x179299, 0xacb0be,
            0x6c6f85, 0xd20f39, 0x40a02b, 0xdf8e1d, 0x1e66f5, 0xea76cb, 0x179299, 0xbcc0cc,
        ],
    ),
    (
        "Catppuccin Frappé",
        [0x303446, 0xc6d0f5, 0xf2d5cf, 0x626880],
        [
            0x51576d, 0xe78284, 0xa6d189, 0xe5c890, 0x8caaee, 0xf4b8e4, 0x81c8be, 0xb5bfe2,
            0x626880, 0xe78284, 0xa6d189, 0xe5c890, 0x8caaee, 0xf4b8e4, 0x81c8be, 0xa5adce,
        ],
    ),
    (
        "Catppuccin Macchiato",
        [0x24273a, 0xcad3f5, 0xf4dbd6, 0x5b6078],
        [
            0x494d64, 0xed8796, 0xa6da95, 0xeed49f, 0x8aadf4, 0xf5bde6, 0x8bd5ca, 0xb8c0e0,
            0x5b6078, 0xed8796, 0xa6da95, 0xeed49f, 0x8aadf4, 0xf5bde6, 0x8bd5ca, 0xa5adcb,
        ],
    ),
    (
        "Everforest Dark",
        [0x2d353b, 0xd3c6aa, 0xd3c6aa, 0x475258],
        [
            0x475258, 0xe67e80, 0xa7c080, 0xdbbc7f, 0x7fbbb3, 0xd699b6, 0x83c092, 0xd3c6aa,
            0x859289, 0xe67e80, 0xa7c080, 0xdbbc7f, 0x7fbbb3, 0xd699b6, 0x83c092, 0xe4dac5,
        ],
    ),
    (
        "Gruvbox Light",
        [0xfbf1c7, 0x3c3836, 0x3c3836, 0xd5c4a1],
        [
            0xfbf1c7, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0x7c6f64,
            0x928374, 0x9d0006, 0x79740e, 0xb57614, 0x076678, 0x8f3f71, 0x427b58, 0x3c3836,
        ],
    ),
    (
        "Kanagawa",
        [0x1f1f28, 0xdcd7ba, 0xc8c093, 0x2d4f67],
        [
            0x16161d, 0xc34043, 0x76946a, 0xc0a36e, 0x7e9cd8, 0x957fb8, 0x6a9589, 0xc8c093,
            0x727169, 0xe82424, 0x98bb6c, 0xe6c384, 0x7fb4ca, 0x938aa9, 0x7aa89f, 0xdcd7ba,
        ],
    ),
    (
        "Monokai",
        [0x272822, 0xf8f8f2, 0xf8f8f0, 0x49483e],
        [
            0x272822, 0xf92672, 0xa6e22e, 0xf4bf75, 0x66d9ef, 0xae81ff, 0xa1efe4, 0xf8f8f2,
            0x75715e, 0xf92672, 0xa6e22e, 0xf4bf75, 0x66d9ef, 0xae81ff, 0xa1efe4, 0xf9f8f5,
        ],
    ),
    (
        "One Dark",
        [0x282c34, 0xabb2bf, 0x528bff, 0x3e4451],
        [
            0x282c34, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xabb2bf,
            0x5c6370, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xffffff,
        ],
    ),
    (
        "Rosé Pine",
        [0x191724, 0xe0def4, 0x524f67, 0x403d52],
        [
            0x26233a, 0xeb6f92, 0x31748f, 0xf6c177, 0x9ccfd8, 0xc4a7e7, 0xebbcba, 0xe0def4,
            0x6e6a86, 0xeb6f92, 0x31748f, 0xf6c177, 0x9ccfd8, 0xc4a7e7, 0xebbcba, 0xe0def4,
        ],
    ),
    (
        "Rosé Pine Dawn",
        [0xfaf4ed, 0x575279, 0x9893a5, 0xdfdad9],
        [
            0xf2e9e1, 0xb4637a, 0x286983, 0xea9d34, 0x56949f, 0x907aa9, 0xd7827e, 0x575279,
            0x9893a5, 0xb4637a, 0x286983, 0xea9d34, 0x56949f, 0x907aa9, 0xd7827e, 0x575279,
        ],
    ),
    (
        "Tokyo Night Storm",
        [0x24283b, 0xc0caf5, 0xc0caf5, 0x364a82],
        [
            0x1d202f, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xa9b1d6,
            0x414868, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xc0caf5,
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
