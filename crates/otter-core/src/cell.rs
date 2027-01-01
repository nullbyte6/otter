//! One position of the grid.

use crate::style::{Color, Style};

/// Character that joins the emojis around it into one.
const JOINER: char = '\u{200d}';

/// A character and how it is drawn.
///
/// A wide character takes a cell of width two followed by one of width zero. The last
/// cell of a line that continues in the next one wraps.
#[derive(Clone)]
pub struct Cell {
    pub character: char,
    pub marks: String,
    pub style: Style,
    pub width: u8,
    pub wraps: bool,
}

impl Cell {
    /// An empty cell with a background color.
    pub(crate) fn blank(background: Color) -> Self {
        Self::new(
            ' ',
            Style {
                background,
                ..Style::default()
            },
            1,
        )
    }

    /// A cell holding a character.
    pub(crate) fn new(character: char, style: Style, width: u8) -> Self {
        Self {
            character,
            marks: String::new(),
            style,
            width,
            wraps: false,
        }
    }

    /// Whether the next character belongs to this cell.
    pub(crate) fn waits_for_joined(&self) -> bool {
        self.marks.ends_with(JOINER)
    }
}
