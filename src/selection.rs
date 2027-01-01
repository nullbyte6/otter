//! The text that the mouse marks.

use otter_core::Position;

/// Cells marked from where the button went down to where the pointer is.
#[derive(Clone, Copy)]
pub struct Selection {
    anchor: Position,
    head: Position,
}

impl Selection {
    /// A selection that starts and ends at a cell.
    pub fn new(anchor: Position) -> Self {
        Self {
            anchor,
            head: anchor,
        }
    }

    /// Moves the end that follows the pointer.
    pub fn extend(&mut self, head: Position) {
        self.head = head;
    }

    /// Whether the pointer never left the first cell, as in a plain click.
    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    /// First and last cells, in reading order.
    pub fn range(&self) -> (Position, Position) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }
}
