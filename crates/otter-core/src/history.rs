//! Lines that scrolled off the top of the screen.

use std::collections::VecDeque;

use crate::cell::Cell;

/// Lines kept before the oldest ones are discarded.
const LIMIT: usize = 10_000;

/// The lines above the screen, from the oldest to the newest.
#[derive(Default)]
pub(crate) struct History {
    lines: VecDeque<Vec<Cell>>,
    discarded: usize,
}

impl History {
    /// Adds a line below the others, without the cells at its end that were never written.
    pub(crate) fn push(&mut self, line: &[Cell]) {
        let used: usize = line
            .iter()
            .rposition(|cell: &Cell| !cell.is_untouched())
            .map_or(0, |last: usize| last + 1);
        self.lines.push_back(line[..used].to_vec());
        if self.lines.len() > LIMIT {
            self.lines.pop_front();
            self.discarded += 1;
        }
    }

    /// Forgets every line, which keeps its number.
    pub(crate) fn clear(&mut self) {
        self.discarded += self.lines.len();
        self.lines.clear();
    }

    /// Lines kept.
    pub(crate) fn len(&self) -> usize {
        self.lines.len()
    }

    /// Number of the oldest line kept, counting every line that ever left the screen.
    pub(crate) fn first_number(&self) -> usize {
        self.discarded
    }

    /// Whether the line with a number is still kept or on the screen.
    pub(crate) fn holds(&self, number: usize) -> bool {
        number >= self.discarded
    }

    /// A kept line, counted from the oldest.
    pub(crate) fn get(&self, index: usize) -> Option<&Vec<Cell>> {
        self.lines.get(index)
    }
}
