//! What is seen of the history and the screen, and the text that it holds.

use crate::cell::Cell;
use crate::screen::{Screen, Snapshot};
use crate::style::Color;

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
        let indices: Vec<usize> = self.visible_indices();
        let mut lines: Vec<Vec<Cell>> = indices
            .iter()
            .filter_map(|index: &usize| self.line(*index))
            .map(|line: &Vec<Cell>| {
                let mut whole: Vec<Cell> = line.clone();
                if whole.len() < self.columns {
                    whole.resize(self.columns, Cell::blank(Color::Default));
                }
                whole
            })
            .collect();
        let numbers: Vec<usize> = indices
            .iter()
            .map(|index: &usize| self.history.first_number() + index)
            .collect();
        if hide_secrets {
            self.mask_secrets(&mut lines, &numbers);
        }
        let cursor: usize = self.history.len() + self.cursor.row;
        let cursor_row: Option<usize> = indices.iter().position(|index: &usize| *index == cursor);
        let selected: std::ops::Range<usize> = self.selected_lines();
        Snapshot {
            cursor_column: self.cursor.column.min(self.columns - 1),
            cursor_row: cursor_row.unwrap_or(lines.len().saturating_sub(1)),
            cursor_visible: self.cursor_visible && cursor_row.is_some(),
            cursor_shape: self.cursor_shape,
            failed_rows: rows_where(&numbers, |line: usize| self.has_failed(line)),
            selected_rows: rows_where(&numbers, |line: usize| selected.contains(&line)),
            durations: numbers
                .iter()
                .enumerate()
                .filter_map(|(row, line): (usize, &usize)| Some((row, self.shown_duration(*line)?)))
                .collect(),
            folds: numbers
                .iter()
                .enumerate()
                .filter_map(|(row, line): (usize, &usize)| Some((row, self.folded_below(*line)?)))
                .collect(),
            lines,
            numbers,
        }
    }

    /// The indexes of the lines in view, from top to bottom, without the folded ones.
    pub(crate) fn visible_indices(&self) -> Vec<usize> {
        let total: usize = self.history.len() + self.rows;
        let end: usize = total - self.view_offset;
        let mut indices: Vec<usize> = (0..end)
            .rev()
            .filter(|index: &usize| !self.is_hidden(*index))
            .take(self.rows)
            .collect();
        indices.reverse();
        let missing: usize = self.rows - indices.len();
        indices.extend(
            (end..total)
                .filter(|index: &usize| !self.is_hidden(*index))
                .take(missing),
        );
        indices
    }

    /// Moves the view some lines towards the past, or towards the present when negative,
    /// passing over the folded ones.
    pub fn scroll_view(&mut self, lines: isize) {
        if self.is_alternate() {
            return;
        }
        for _ in 0..lines.unsigned_abs() {
            loop {
                let next: usize = self
                    .view_offset
                    .saturating_add_signed(lines.signum())
                    .min(self.history.len());
                if next == self.view_offset {
                    return;
                }
                self.view_offset = next;
                let last: usize = self.history.len() + self.rows - self.view_offset - 1;
                if !self.is_hidden(last) {
                    break;
                }
            }
        }
    }

    /// Whether anything but spaces is on the screen.
    pub fn has_drawn(&self) -> bool {
        self.lines
            .iter()
            .flatten()
            .any(|cell: &Cell| cell.character != ' ')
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

/// The rows whose line number is wanted.
fn rows_where(numbers: &[usize], wanted: impl Fn(usize) -> bool) -> Vec<usize> {
    numbers
        .iter()
        .enumerate()
        .filter(|(_, line): &(usize, &usize)| wanted(**line))
        .map(|(row, _): (usize, &usize)| row)
        .collect()
}

/// Adds the characters of some cells.
fn append_cells(text: &mut String, cells: &[Cell]) {
    for cell in cells.iter().filter(|cell: &&Cell| cell.width > 0) {
        text.push(cell.character);
        text.push_str(cell.marks());
    }
}
