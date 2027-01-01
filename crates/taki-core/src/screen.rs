//! Grid of characters that the output of the shell draws on.

use vte::{Params, Perform};

/// Width of the tab stops, in columns.
const TAB_WIDTH: usize = 8;

/// What the screen shows at one moment.
pub struct Snapshot {
    pub lines: Vec<String>,
    pub cursor_column: usize,
    pub cursor_row: usize,
}

/// Visible screen of the terminal.
///
/// A cursor column equal to the number of columns means that the next character wraps.
pub struct Screen {
    columns: usize,
    rows: usize,
    cells: Vec<Vec<char>>,
    cursor_column: usize,
    cursor_row: usize,
    replies: Vec<u8>,
}

impl Screen {
    /// Creates an empty screen.
    pub fn new(columns: usize, rows: usize) -> Self {
        Self {
            columns,
            rows,
            cells: vec![vec![' '; columns]; rows],
            cursor_column: 0,
            cursor_row: 0,
            replies: Vec::new(),
        }
    }

    /// Changes the size, keeping the line of the cursor visible.
    pub fn resize(&mut self, columns: usize, rows: usize) {
        let dropped: usize = (self.cursor_row + 1).saturating_sub(rows);
        self.cells.drain(..dropped);
        self.cells.resize(rows, Vec::new());
        for line in &mut self.cells {
            line.resize(columns, ' ');
        }
        self.columns = columns;
        self.rows = rows;
        self.cursor_row -= dropped;
        self.cursor_column = self.cursor_column.min(columns - 1);
    }

    /// Copies the text and the cursor position.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            lines: self
                .cells
                .iter()
                .map(|line: &Vec<char>| line.iter().collect())
                .collect(),
            cursor_column: self.cursor_column.min(self.columns - 1),
            cursor_row: self.cursor_row,
        }
    }

    /// Takes the answers that the shell is waiting for.
    pub fn take_replies(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.replies)
    }

    /// Moves the cursor, without leaving the screen.
    fn move_to(&mut self, column: usize, row: usize) {
        self.cursor_column = column.min(self.columns - 1);
        self.cursor_row = row.min(self.rows - 1);
    }

    /// Moves the cursor one line down, scrolling at the bottom.
    fn line_feed(&mut self) {
        if self.cursor_row + 1 < self.rows {
            self.cursor_row += 1;
        } else {
            self.delete_lines(0, 1);
        }
    }

    /// Moves the cursor one line up, scrolling at the top.
    fn reverse_line_feed(&mut self) {
        if self.cursor_row > 0 {
            self.cursor_row -= 1;
        } else {
            self.insert_lines(0, 1);
        }
    }

    /// Removes lines starting at `row`, adding empty ones at the bottom.
    fn delete_lines(&mut self, row: usize, count: usize) {
        let count: usize = count.min(self.rows - row);
        self.cells.drain(row..row + count);
        self.cells.resize(self.rows, vec![' '; self.columns]);
    }

    /// Adds empty lines at `row`, dropping the ones that leave the bottom.
    fn insert_lines(&mut self, row: usize, count: usize) {
        for _ in 0..count.min(self.rows - row) {
            self.cells.insert(row, vec![' '; self.columns]);
        }
        self.cells.truncate(self.rows);
    }

    /// Empties the columns of a line between `start` and `end`.
    fn erase(&mut self, row: usize, start: usize, end: usize) {
        let end: usize = end.min(self.columns);
        self.cells[row][start.min(end)..end].fill(' ');
    }

    /// Erases part of the current line: after, before or all of it.
    fn erase_in_line(&mut self, mode: usize) {
        let column: usize = self.cursor_column.min(self.columns - 1);
        match mode {
            0 => self.erase(self.cursor_row, column, self.columns),
            1 => self.erase(self.cursor_row, 0, column + 1),
            _ => self.erase(self.cursor_row, 0, self.columns),
        }
    }

    /// Erases part of the screen: after, before or all of it.
    fn erase_in_screen(&mut self, mode: usize) {
        let rows: std::ops::Range<usize> = match mode {
            0 => self.cursor_row + 1..self.rows,
            1 => 0..self.cursor_row,
            _ => 0..self.rows,
        };
        for row in rows {
            self.erase(row, 0, self.columns);
        }
        if mode < 2 {
            self.erase_in_line(mode);
        }
    }

    /// Removes characters at the cursor, moving the rest of the line left.
    fn delete_characters(&mut self, count: usize) {
        let column: usize = self.cursor_column.min(self.columns - 1);
        let line: &mut Vec<char> = &mut self.cells[self.cursor_row];
        line.drain(column..(column + count).min(self.columns));
        line.resize(self.columns, ' ');
    }

    /// Adds spaces at the cursor, moving the rest of the line right.
    fn insert_characters(&mut self, count: usize) {
        let column: usize = self.cursor_column.min(self.columns - 1);
        let line: &mut Vec<char> = &mut self.cells[self.cursor_row];
        for _ in 0..count.min(self.columns - column) {
            line.insert(column, ' ');
        }
        line.truncate(self.columns);
    }
}

impl Perform for Screen {
    /// Writes a character at the cursor.
    fn print(&mut self, character: char) {
        if self.cursor_column >= self.columns {
            self.cursor_column = 0;
            self.line_feed();
        }
        self.cells[self.cursor_row][self.cursor_column] = character;
        self.cursor_column += 1;
    }

    /// Follows a control character.
    fn execute(&mut self, byte: u8) {
        match byte {
            b'\r' => self.cursor_column = 0,
            b'\n' => self.line_feed(),
            0x08 => {
                self.move_to(self.cursor_column.saturating_sub(1), self.cursor_row);
            }
            b'\t' => {
                let next: usize = (self.cursor_column / TAB_WIDTH + 1) * TAB_WIDTH;
                self.move_to(next, self.cursor_row);
            }
            _ => {}
        }
    }

    /// Follows a control sequence. Colors and private modes are ignored for now.
    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], _: bool, action: char) {
        if !intermediates.is_empty() {
            return;
        }
        let values: Vec<usize> = params
            .iter()
            .map(|param: &[u16]| usize::from(param[0]))
            .collect();
        let mode: usize = values.first().copied().unwrap_or(0);
        let count: usize = mode.max(1);
        let column: usize = self.cursor_column;
        let row: usize = self.cursor_row;
        match action {
            'A' => self.move_to(column, row.saturating_sub(count)),
            'B' => self.move_to(column, row + count),
            'C' => self.move_to(column + count, row),
            'D' => self.move_to(column.saturating_sub(count), row),
            'G' => self.move_to(count - 1, row),
            'd' => self.move_to(column, count - 1),
            'H' | 'f' => {
                let target: usize = values.get(1).copied().unwrap_or(0).max(1);
                self.move_to(target - 1, count - 1);
            }
            'J' => self.erase_in_screen(mode),
            'K' => self.erase_in_line(mode),
            'X' => self.erase(row, column, column + count),
            'P' => self.delete_characters(count),
            '@' => self.insert_characters(count),
            'L' => self.insert_lines(row, count),
            'M' => self.delete_lines(row, count),
            'n' if mode == 6 => {
                let report: String =
                    format!("\x1b[{};{}R", row + 1, column.min(self.columns - 1) + 1);
                self.replies.extend(report.into_bytes());
            }
            'c' => self.replies.extend(b"\x1b[?1;0c"),
            _ => {}
        }
    }

    /// Follows an escape sequence.
    fn esc_dispatch(&mut self, intermediates: &[u8], _: bool, byte: u8) {
        if intermediates.is_empty() && byte == b'M' {
            self.reverse_line_feed();
        }
    }
}
