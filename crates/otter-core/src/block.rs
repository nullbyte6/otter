//! Commands of the history, each with its prompt and output, as the shell marks them.

use std::time::{Duration, Instant};

use crate::cell::Cell;
use crate::screen::Screen;
use crate::secrets::redact;
use crate::view::Position;

/// Columns at the right of a prompt that must be empty to write its duration there.
const DURATION_COLUMNS: usize = 12;

/// Shortest command whose duration is worth showing.
const SHOWN_DURATION: Duration = Duration::from_secs(1);

/// Lines of output that a record keeps, counted from the last.
const RECORDED_LINES: usize = 200;

/// A command that ended, with the folder it ran in and what it wrote.
pub struct Record {
    pub command: String,
    pub folder: String,
    pub failed: bool,
    pub duration: Duration,
    pub output: String,
}

/// A command and where it is, by the numbers of its lines.
///
/// `output` is missing until a command runs and `end`, the line after the last one, until
/// it ends.
pub(crate) struct Block {
    prompt: usize,
    output: Option<usize>,
    end: Option<usize>,
    failed: bool,
    started: Option<Instant>,
    duration: Option<Duration>,
    command: String,
    folder: String,
}

impl Screen {
    /// Takes note of a mark of OSC 133, given by its letter and what follows it: the
    /// command after `C`, as the hexadecimal digits of its UTF-8, and the result after `D`.
    ///
    /// Full screen programs have no commands, so their marks are ignored.
    pub(crate) fn mark(&mut self, letter: &[u8], value: Option<&[u8]>) {
        if self.is_alternate() {
            return;
        }
        let line: usize = self.cursor_line();
        match letter {
            b"A" => {
                self.blocks.retain(|block: &Block| {
                    block.prompt < line && self.history.holds(block.prompt)
                });
                self.blocks.push(Block {
                    prompt: line,
                    output: None,
                    end: None,
                    failed: false,
                    started: None,
                    duration: None,
                    command: String::new(),
                    folder: self.folder.clone(),
                });
            }
            b"C" => {
                if let Some(block) = self.blocks.last_mut() {
                    block.output = Some(line);
                    block.started = Some(Instant::now());
                    block.command = value.map(decode_command).unwrap_or_default();
                }
            }
            b"D" => {
                let after: usize = line + usize::from(self.cursor.column > 0);
                if let Some(block) = self.blocks.last_mut()
                    && block.output.is_some()
                    && block.end.is_none()
                {
                    block.end = Some(after);
                    block.duration = block.started.map(|started: Instant| started.elapsed());
                    block.failed = value.is_some_and(|code: &[u8]| code != b"0");
                    let record: Record = Record {
                        command: block.command.clone(),
                        folder: block.folder.clone(),
                        failed: block.failed,
                        duration: block.duration.unwrap_or_default(),
                        output: String::new(),
                    };
                    self.record(record);
                }
            }
            _ => {}
        }
    }

    /// Keeps the record of the command that just ended, with its output.
    fn record(&mut self, mut record: Record) {
        let output: String = redact(&self.last_output().unwrap_or_default());
        let lines: Vec<&str> = output.lines().collect();
        record.output = lines[lines.len().saturating_sub(RECORDED_LINES)..].join("\n");
        self.finished.push(record);
    }

    /// Moves the view so that the prompt before the first line seen, or the one after it
    /// when `forwards`, becomes the first one.
    pub fn jump_to_prompt(&mut self, forwards: bool) {
        if self.is_alternate() {
            return;
        }
        let top: usize = self.history.first_number() + self.history.len() - self.view_offset;
        let mut prompts = self.blocks.iter().map(|block: &Block| block.prompt);
        let target: Option<usize> = if forwards {
            prompts.find(|prompt: &usize| *prompt > top)
        } else {
            prompts.rfind(|prompt: &usize| *prompt < top)
        };
        match target {
            Some(prompt) => {
                let index: usize = prompt.saturating_sub(self.history.first_number());
                self.view_offset = self.history.len().saturating_sub(index);
            }
            None if forwards => self.view_offset = 0,
            None => {}
        }
    }

    /// What the last command that ended wrote, if it wrote anything.
    pub fn last_output(&self) -> Option<String> {
        let (output, end): (usize, usize) = self
            .blocks
            .iter()
            .rev()
            .find_map(|block: &Block| Some((block.output?, block.end?)))?;
        let last: usize = end.checked_sub(1).filter(|last: &usize| *last >= output)?;
        let text: String = self.text_between(
            Position {
                line: output,
                column: 0,
            },
            Position {
                line: last,
                column: self.columns - 1,
            },
        );
        Some(text.trim_end_matches('\n').to_string()).filter(|text: &String| !text.is_empty())
    }

    /// Whether a line belongs to a command that failed.
    pub(crate) fn has_failed(&self, line: usize) -> bool {
        self.blocks.iter().any(|block: &Block| {
            block.failed
                && block
                    .end
                    .is_some_and(|end: usize| (block.prompt..end).contains(&line))
        })
    }

    /// The duration of the command whose prompt is on a line, when it was long and there
    /// is room to write it.
    pub(crate) fn shown_duration(&self, line: usize) -> Option<Duration> {
        let duration: Duration = self
            .blocks
            .iter()
            .find(|block: &&Block| block.prompt == line)?
            .duration
            .filter(|duration: &Duration| *duration >= SHOWN_DURATION)?;
        let cells: &Vec<Cell> = self.line(line.checked_sub(self.history.first_number())?)?;
        let free: bool = cells
            .iter()
            .skip(cells.len().saturating_sub(DURATION_COLUMNS))
            .all(|cell: &Cell| cell.character == ' ');
        free.then_some(duration)
    }

    /// Number of the line of the cursor.
    fn cursor_line(&self) -> usize {
        self.history.first_number() + self.history.len() + self.cursor.row
    }
}

/// The command written as hexadecimal digits of its UTF-8.
fn decode_command(digits: &[u8]) -> String {
    let bytes: Vec<u8> = digits
        .as_chunks::<2>()
        .0
        .iter()
        .filter_map(|pair: &[u8; 2]| {
            let text: &str = std::str::from_utf8(pair).ok()?;
            u8::from_str_radix(text, 16).ok()
        })
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}
