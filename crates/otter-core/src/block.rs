//! Commands of the history, each with its prompt and output, as the shell marks them.

use crate::screen::Screen;
use crate::view::Position;

/// A command and where it is, by the numbers of its lines.
///
/// `output` is missing until a command runs and `end`, the line after the last one, until
/// it ends.
pub(crate) struct Block {
    prompt: usize,
    output: Option<usize>,
    end: Option<usize>,
    failed: bool,
}

impl Screen {
    /// Takes note of a mark of OSC 133, given by its letter and what follows it.
    ///
    /// Full screen programs have no commands, so their marks are ignored.
    pub(crate) fn mark(&mut self, letter: &[u8], result: Option<&[u8]>) {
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
                });
            }
            b"C" => {
                if let Some(block) = self.blocks.last_mut() {
                    block.output = Some(line);
                }
            }
            b"D" => {
                let after: usize = line + usize::from(self.cursor.column > 0);
                if let Some(block) = self.blocks.last_mut()
                    && block.output.is_some()
                    && block.end.is_none()
                {
                    block.end = Some(after);
                    block.failed = result.is_some_and(|code: &[u8]| code != b"0");
                }
            }
            _ => {}
        }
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

    /// Number of the line of the cursor.
    fn cursor_line(&self) -> usize {
        self.history.first_number() + self.history.len() + self.cursor.row
    }
}
