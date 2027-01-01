//! What is seen of the history and the screen, and the text that it holds.

use crate::cell::Cell;
use crate::screen::{Screen, Snapshot};

/// A cell, by the number of its line and its column.
///
/// The number of a line does not change while it scrolls into the history.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

impl Screen {
    /// Copies the visible cells and the state of the cursor, masking the secrets when
    /// `hide_secrets`.
    pub fn snapshot(&self, hide_secrets: bool) -> Snapshot {
        let first: usize = self.history.len() - self.view_offset;
        let mut lines: Vec<Vec<Cell>> = (first..first + self.rows)
            .filter_map(|index: usize| self.line(index).cloned())
            .collect();
        if hide_secrets {
            self.mask_secrets(&mut lines, first);
        }
        let cursor_row: usize = self.cursor.row + self.view_offset;
        Snapshot {
            lines,
            first_line: self.history.first_number() + first,
            cursor_column: self.cursor.column.min(self.columns - 1),
            cursor_row: cursor_row.min(self.rows - 1),
            cursor_visible: self.cursor_visible && cursor_row < self.rows,
            cursor_shape: self.cursor_shape,
            failed_rows: (0..self.rows)
                .filter(|row: &usize| self.has_failed(self.history.first_number() + first + row))
                .collect(),
            durations: (0..self.rows)
                .filter_map(|row: usize| {
                    let line: usize = self.history.first_number() + first + row;
                    Some((row, self.shown_duration(line)?))
                })
                .collect(),
        }
    }

    /// Moves the view some lines towards the past, or towards the present when negative.
    pub fn scroll_view(&mut self, lines: isize) {
        if !self.is_alternate() {
            self.view_offset = self
                .view_offset
                .saturating_add_signed(lines)
                .min(self.history.len());
        }
    }

    /// Text from one cell to another, both included.
    ///
    /// Lines that the terminal wrapped are joined and the spaces at the end of the others
    /// are left out.
    pub fn text_between(&self, start: Position, end: Position) -> String {
        let mut text: String = String::new();
        for number in start.line..=end.line {
            let Some(line) = number
                .checked_sub(self.history.first_number())
                .and_then(|index: usize| self.line(index))
            else {
                continue;
            };
            let from: usize = if number == start.line {
                start.column.min(line.len())
            } else {
                0
            };
            let to: usize = if number == end.line {
                (end.column + 1).clamp(from, line.len())
            } else {
                line.len()
            };
            append_cells(&mut text, &line[from..to]);
            let wrapped: bool = line.last().is_some_and(|cell: &Cell| cell.wraps);
            if number != end.line && !wrapped {
                text.truncate(text.trim_end_matches(' ').len());
                text.push('\n');
            }
        }
        text.trim_end_matches(' ').to_string()
    }

    /// A line of the history or of the screen, counted from the oldest kept.
    pub(crate) fn line(&self, index: usize) -> Option<&Vec<Cell>> {
        match index.checked_sub(self.history.len()) {
            Some(row) => self.lines.get(row),
            None => self.history.get(index),
        }
    }
}

/// Adds the characters of some cells.
fn append_cells(text: &mut String, cells: &[Cell]) {
    for cell in cells.iter().filter(|cell: &&Cell| cell.width > 0) {
        text.push(cell.character);
        text.push_str(&cell.marks);
    }
}
