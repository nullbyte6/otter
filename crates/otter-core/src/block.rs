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
    folded: bool,
}

impl Block {
    /// Lines of output that folding hides.
    fn hideable(&self) -> usize {
        match (self.output, self.end) {
            (Some(output), Some(end)) => end.saturating_sub(output),
            _ => 0,
        }
    }

    /// Whether a line is part of the output.
    fn hides(&self, line: usize) -> bool {
        matches!((self.output, self.end), (Some(output), Some(end)) if (output..end).contains(&line))
    }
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
                    folded: false,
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

    /// Selects the command before the selected one, or the one after it when `forwards`,
    /// and brings it into view. Going past the newest one ends the selection.
    ///
    /// Without a selection, the newest command that starts in view or above it is taken.
    pub fn select_block(&mut self, forwards: bool) {
        if self.is_alternate() {
            return;
        }
        let bottom: usize =
            self.history.first_number() + self.history.len() + self.rows - self.view_offset;
        let mut prompts = self
            .blocks
            .iter()
            .filter(|block: &&Block| block.end.is_some() && self.history.holds(block.prompt))
            .map(|block: &Block| block.prompt);
        let target: Option<usize> = match self.selected {
            Some(current) if forwards => prompts.find(|prompt: &usize| *prompt > current),
            Some(current) => prompts
                .rfind(|prompt: &usize| *prompt < current)
                .or(Some(current)),
            None if forwards => None,
            None => prompts.rfind(|prompt: &usize| *prompt < bottom),
        };
        if self.selected.is_some() && target.is_none() {
            self.view_offset = 0;
        }
        self.selected = target;
        self.show_selected();
    }

    /// Ends the selection of a command.
    pub fn clear_block(&mut self) {
        self.selected = None;
    }

    /// Ends the selection and returns the view to the present.
    pub fn leave_block(&mut self) {
        self.selected = None;
        self.view_offset = 0;
    }

    /// Hides the output of the selected command, or shows it again.
    pub fn toggle_fold(&mut self) {
        let selected: Option<usize> = self.selected;
        if let Some(block) = self
            .blocks
            .iter_mut()
            .find(|block: &&mut Block| Some(block.prompt) == selected)
        {
            block.folded = !block.folded && block.hideable() > 0;
        }
        self.show_selected();
    }

    /// Whether a command is selected.
    pub fn has_selected_block(&self) -> bool {
        !self.is_alternate() && self.selected_block().is_some()
    }

    /// Whether a command has started and not ended.
    pub fn is_busy(&self) -> bool {
        self.blocks
            .last()
            .is_some_and(|block: &Block| block.output.is_some() && block.end.is_none())
    }

    /// The text of the selected command.
    pub fn selected_command(&self) -> Option<String> {
        self.selected_block()
            .map(|block: &Block| block.command.clone())
            .filter(|command: &String| !command.is_empty())
    }

    /// What the selected command wrote, if it wrote anything.
    pub fn selected_output(&self) -> Option<String> {
        self.output_of(self.selected_block()?)
    }

    /// What the last command that ended wrote, if it wrote anything.
    pub fn last_output(&self) -> Option<String> {
        let last: &Block = self
            .blocks
            .iter()
            .rev()
            .find(|block: &&Block| block.output.is_some() && block.end.is_some())?;
        self.output_of(last)
    }

    /// What the command of a block wrote, if it ended and wrote anything.
    fn output_of(&self, block: &Block) -> Option<String> {
        let (output, end): (usize, usize) = (block.output?, block.end?);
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

    /// The block of the selected command, while its lines are kept.
    fn selected_block(&self) -> Option<&Block> {
        let selected: usize = self.selected?;
        self.blocks
            .iter()
            .find(|block: &&Block| block.prompt == selected && self.history.holds(selected))
    }

    /// Moves the view so that the prompt of the selected command is seen.
    fn show_selected(&mut self) {
        let Some(prompt) = self.selected else {
            return;
        };
        let index: usize = prompt.saturating_sub(self.history.first_number());
        if !self.visible_indices().contains(&index) {
            self.view_offset = self.history.len().saturating_sub(index);
        }
    }

    /// Whether a line is part of a folded output, given by its index.
    pub(crate) fn is_hidden(&self, index: usize) -> bool {
        let line: usize = self.history.first_number() + index;
        !self.is_alternate()
            && self
                .block_at(line)
                .is_some_and(|block: &Block| block.folded && block.hides(line))
    }

    /// Shows the output that a line is part of.
    pub(crate) fn unfold(&mut self, line: usize) {
        let count: usize = self
            .blocks
            .partition_point(|block: &Block| block.prompt <= line);
        if let Some(block) = self.blocks[..count].last_mut()
            && block.hides(line)
        {
            block.folded = false;
        }
    }

    /// The lines of the selected command, by their numbers, the last one excluded.
    pub(crate) fn selected_lines(&self) -> std::ops::Range<usize> {
        match self.selected_block() {
            Some(block) if !self.is_alternate() => block.prompt..block.end.unwrap_or(block.prompt),
            _ => 0..0,
        }
    }

    /// How many lines are folded below a line, when it is the one of a folded command.
    pub(crate) fn folded_below(&self, line: usize) -> Option<usize> {
        self.block_at(line)
            .filter(|block: &&Block| block.folded && block.output == Some(line + 1))
            .map(Block::hideable)
    }

    /// The last block whose prompt is on a line or above it.
    fn block_at(&self, line: usize) -> Option<&Block> {
        let count: usize = self
            .blocks
            .partition_point(|block: &Block| block.prompt <= line);
        self.blocks[..count].last()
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
            .skip(self.columns.saturating_sub(DURATION_COLUMNS))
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
