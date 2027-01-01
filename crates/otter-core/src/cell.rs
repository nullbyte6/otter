//! One position of the grid.

use crate::style::{Color, Style};

/// Character that joins the emojis around it into one.
const JOINER: char = '\u{200d}';

/// A character and how it is drawn.
///
/// A wide character takes a cell of width two followed by one of width zero. The last
/// cell of a line that continues in the next one wraps.
///
/// The marks that join the character are boxed, since few cells have any and every cell of
/// the screen and the history pays for their place.
#[derive(Clone)]
pub struct Cell {
    pub character: char,
    marks: Option<Box<str>>,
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
            marks: None,
            style,
            width,
            wraps: false,
        }
    }

    /// The characters that join the one of the cell.
    pub fn marks(&self) -> &str {
        self.marks.as_deref().unwrap_or_default()
    }

    /// Joins a character to the one of the cell.
    pub(crate) fn add_mark(&mut self, mark: char) {
        let mut marks: String = self.marks().to_string();
        marks.push(mark);
        self.marks = Some(marks.into_boxed_str());
    }

    /// Takes away the joined characters.
    pub(crate) fn clear_marks(&mut self) {
        self.marks = None;
    }

    /// Whether the next character belongs to this cell.
    pub(crate) fn waits_for_joined(&self) -> bool {
        self.marks().ends_with(JOINER)
    }

    /// Whether the cell looks like one that was never written.
    pub(crate) fn is_untouched(&self) -> bool {
        self.character == ' '
            && self.width == 1
            && !self.wraps
            && self.marks.is_none()
            && self.style == Style::default()
    }
}
