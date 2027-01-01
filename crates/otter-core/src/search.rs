//! Looks for a text in the history and the screen.

use crate::cell::Cell;
use crate::screen::Screen;
use crate::view::Position;

/// A character of a logical line and the cells that show it.
struct Letter {
    character: char,
    first: Position,
    last: Position,
}

impl Screen {
    /// Places where a text appears, from the oldest to the newest, ignoring case. Each one
    /// goes from its first cell to its last.
    ///
    /// Lines that the terminal wrapped are searched as one. Full screen programs have no
    /// history, so only their screen is searched.
    pub fn find(&self, query: &str) -> Vec<(Position, Position)> {
        let wanted: Vec<char> = query.chars().map(lowercase).collect();
        let mut matches: Vec<(Position, Position)> = Vec::new();
        if wanted.is_empty() {
            return matches;
        }
        let start: usize = if self.is_alternate() {
            self.history.len()
        } else {
            0
        };
        let mut letters: Vec<Letter> = Vec::new();
        for index in start..self.history.len() + self.rows {
            let Some(line) = self.line(index) else {
                continue;
            };
            append_letters(&mut letters, line, self.history.first_number() + index);
            if !line.last().is_some_and(|cell: &Cell| cell.wraps) {
                find_in(&letters, &wanted, &mut matches);
                letters.clear();
            }
        }
        find_in(&letters, &wanted, &mut matches);
        matches
    }

    /// Moves the view so that a line is seen, leaving it in the middle when it was not.
    pub fn reveal(&mut self, line: usize) {
        self.unfold(line);
        let Some(index) = line.checked_sub(self.history.first_number()) else {
            return;
        };
        let first: usize = self.history.len() - self.view_offset;
        if !self.is_alternate() && !(first..first + self.rows).contains(&index) {
            let wanted: usize = index.saturating_sub(self.rows / 2);
            self.view_offset = self.history.len().saturating_sub(wanted);
        }
    }
}

/// A character without its case.
fn lowercase(character: char) -> char {
    character.to_lowercase().next().unwrap_or(character)
}

/// Adds the characters of a line.
fn append_letters(letters: &mut Vec<Letter>, line: &[Cell], number: usize) {
    for (column, cell) in line.iter().enumerate().filter(|(_, cell)| cell.width > 0) {
        letters.push(Letter {
            character: lowercase(cell.character),
            first: Position {
                line: number,
                column,
            },
            last: Position {
                line: number,
                column: column + usize::from(cell.width) - 1,
            },
        });
    }
}

/// Adds the places of a logical line where the wanted characters appear.
fn find_in(letters: &[Letter], wanted: &[char], matches: &mut Vec<(Position, Position)>) {
    let mut from: usize = 0;
    while from + wanted.len() <= letters.len() {
        let found: &[Letter] = &letters[from..from + wanted.len()];
        let equal: bool = found
            .iter()
            .zip(wanted)
            .all(|(letter, character): (&Letter, &char)| letter.character == *character);
        if equal {
            matches.push((found[0].first, found[found.len() - 1].last));
            from += wanted.len();
        } else {
            from += 1;
        }
    }
}
