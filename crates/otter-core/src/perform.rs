//! What each sequence of the shell does to the screen.

use vte::{Params, Perform};

use crate::screen::{CursorShape, Screen};
use crate::style::Style;

impl Perform for Screen {
    /// Writes a character at the cursor.
    fn print(&mut self, character: char) {
        self.write(character);
    }

    /// Follows a control character.
    fn execute(&mut self, byte: u8) {
        match byte {
            b'\r' => self.cursor.column = 0,
            b'\n' | 0x0b | 0x0c => self.line_feed(),
            0x08 => self.move_to(self.cursor.column.saturating_sub(1), self.cursor.row),
            b'\t' => self.tab(),
            _ => {}
        }
    }

    /// Follows a control sequence.
    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], _: bool, action: char) {
        if intermediates.is_empty() && action == 'm' {
            self.cursor.style.apply(params.iter());
            return;
        }
        let values: Vec<usize> = params
            .iter()
            .map(|param: &[u16]| usize::from(param[0]))
            .collect();
        match (intermediates, action) {
            ([], _) => self.standard_sequence(&values, action),
            ([b'?'], 'h' | 'l') => {
                for mode in values {
                    self.set_private_mode(mode, action == 'h');
                }
            }
            ([b' '], 'q') => self.set_cursor_shape(values.first().copied().unwrap_or(0)),
            ([b'!'], 'p') => {
                self.cursor.style = Style::default();
                self.cursor_visible = true;
                self.application_cursor_keys = false;
                self.set_scroll_region(0, self.rows);
            }
            ([b'>'], 'c') => self.replies.extend(b"\x1b[>0;0;0c"),
            _ => {}
        }
    }

    /// Keeps the title that the program gives to its window and the marks of its commands.
    fn osc_dispatch(&mut self, params: &[&[u8]], _: bool) {
        match params {
            [b"0" | b"2", title, ..] => self.title = String::from_utf8_lossy(title).into_owned(),
            [b"133", letter, rest @ ..] => self.mark(letter, rest.first().copied()),
            [b"9", b"9", path @ ..] => {
                self.folder = String::from_utf8_lossy(&path.join(&b';')).into_owned();
            }
            _ => {}
        }
    }

    /// Follows an escape sequence.
    fn esc_dispatch(&mut self, intermediates: &[u8], _: bool, byte: u8) {
        if !intermediates.is_empty() {
            return;
        }
        match byte {
            b'7' => self.save_cursor(),
            b'8' => self.restore_cursor(),
            b'D' => self.line_feed(),
            b'E' => {
                self.cursor.column = 0;
                self.line_feed();
            }
            b'M' => self.reverse_line_feed(),
            b'c' => self.reset(),
            _ => {}
        }
    }
}

impl Screen {
    /// Follows a control sequence without intermediate characters.
    fn standard_sequence(&mut self, values: &[usize], action: char) {
        let mode: usize = values.first().copied().unwrap_or(0);
        let count: usize = mode.max(1);
        let second: usize = values.get(1).copied().unwrap_or(0);
        let column: usize = self.cursor.column;
        let row: usize = self.cursor.row;
        match action {
            'A' => self.move_to(column, row.saturating_sub(count)),
            'B' | 'e' => self.move_to(column, row + count),
            'C' | 'a' => self.move_to(column + count, row),
            'D' => self.move_to(column.saturating_sub(count), row),
            'E' => self.move_to(0, row + count),
            'F' => self.move_to(0, row.saturating_sub(count)),
            'G' | '`' => self.move_to(count - 1, row),
            'd' => self.move_to(column, count - 1),
            'H' | 'f' => self.move_to(second.max(1) - 1, count - 1),
            'J' if mode == 3 => {
                self.history.clear();
                self.view_offset = 0;
            }
            'J' => self.erase_in_screen(mode),
            'K' => self.erase_in_line(mode),
            'X' => self.erase(row, column, column + count),
            'P' => self.delete_characters(count),
            '@' => self.insert_characters(count),
            'L' => self.shift_lines(count, false),
            'M' => self.shift_lines(count, true),
            'S' => self.scroll(count, true),
            'T' => self.scroll(count, false),
            'b' => self.repeat_previous(count),
            'r' => {
                let bottom: usize = if second == 0 { self.rows } else { second };
                self.set_scroll_region(count - 1, bottom - 1);
            }
            's' => self.save_cursor(),
            'u' => self.restore_cursor(),
            'n' => self.report(mode),
            'c' => self.replies.extend(b"\x1b[?1;0c"),
            _ => {}
        }
    }

    /// Answers a question about the state of the terminal.
    fn report(&mut self, question: usize) {
        match question {
            5 => self.replies.extend(b"\x1b[0n"),
            6 => {
                let column: usize = self.cursor.column.min(self.columns - 1);
                let report: String = format!("\x1b[{};{}R", self.cursor.row + 1, column + 1);
                self.replies.extend(report.into_bytes());
            }
            _ => {}
        }
    }

    /// Turns a private mode on or off.
    fn set_private_mode(&mut self, mode: usize, enabled: bool) {
        match (mode, enabled) {
            (1, _) => self.application_cursor_keys = enabled,
            (7, _) => self.autowrap = enabled,
            (25, _) => self.cursor_visible = enabled,
            (2004, _) => self.bracketed_paste = enabled,
            (47 | 1047, true) => self.enter_alternate(),
            (47 | 1047, false) => self.leave_alternate(),
            (1048, true) => self.save_cursor(),
            (1048, false) => self.restore_cursor(),
            (1049, true) => {
                self.save_cursor();
                self.enter_alternate();
            }
            (1049, false) => {
                self.leave_alternate();
                self.restore_cursor();
            }
            _ => {}
        }
    }

    /// Changes how the cursor looks.
    fn set_cursor_shape(&mut self, number: usize) {
        self.cursor_shape = match number {
            3 | 4 => CursorShape::Underline,
            5 | 6 => CursorShape::Bar,
            _ => CursorShape::Block,
        };
    }
}
