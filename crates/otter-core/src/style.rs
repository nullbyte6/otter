//! Colors and attributes of the text, as the SGR sequence sets them.

/// Color of a character or of its background.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Color {
    /// The one that the theme gives.
    #[default]
    Default,
    /// An entry of the palette of 256 colors.
    Indexed(u8),
    /// A color given by its red, green and blue.
    Rgb(u8, u8, u8),
}

/// How a cell is drawn.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Style {
    pub foreground: Color,
    pub background: Color,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
    pub inverse: bool,
    pub hidden: bool,
}

impl Style {
    /// Applies the parameters of an SGR sequence.
    ///
    /// Each parameter is a group, longer than one when it has colon separated parts.
    pub(crate) fn apply<'a>(&mut self, mut groups: impl Iterator<Item = &'a [u16]>) {
        while let Some(group) = groups.next() {
            match group[0] {
                0 => *self = Self::default(),
                1 => self.bold = true,
                2 => self.dim = true,
                3 => self.italic = true,
                4 => self.underline = group.get(1) != Some(&0),
                7 => self.inverse = true,
                8 => self.hidden = true,
                22 => (self.bold, self.dim) = (false, false),
                23 => self.italic = false,
                24 => self.underline = false,
                27 => self.inverse = false,
                28 => self.hidden = false,
                code @ 30..=37 => self.foreground = indexed(code - 30),
                38 => self.foreground = extended_color(group, &mut groups),
                39 => self.foreground = Color::Default,
                code @ 40..=47 => self.background = indexed(code - 40),
                48 => self.background = extended_color(group, &mut groups),
                49 => self.background = Color::Default,
                code @ 90..=97 => self.foreground = indexed(code - 90 + 8),
                code @ 100..=107 => self.background = indexed(code - 100 + 8),
                _ => {}
            }
        }
    }
}

/// Palette color of a number, limited to the palette.
fn indexed(number: u16) -> Color {
    Color::Indexed(u8::try_from(number).unwrap_or(u8::MAX))
}

/// Color of the 256 palette or RGB that follows a 38 or 48, in either of its forms.
fn extended_color<'a>(group: &[u16], groups: &mut impl Iterator<Item = &'a [u16]>) -> Color {
    let parts: Vec<u16> = if group.len() > 1 {
        group[1..].to_vec()
    } else {
        let kind: u16 = groups.next().map_or(0, |next: &[u16]| next[0]);
        let length: usize = if kind == 2 { 3 } else { 1 };
        std::iter::once(kind)
            .chain(groups.take(length).map(|next: &[u16]| next[0]))
            .collect()
    };
    let channel = |value: u16| -> u8 { u8::try_from(value).unwrap_or(u8::MAX) };
    match parts.as_slice() {
        [5, number] => indexed(*number),
        [2, .., red, green, blue] => Color::Rgb(channel(*red), channel(*green), channel(*blue)),
        _ => Color::Default,
    }
}
