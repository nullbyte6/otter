//! Finds the tokens, keys and passwords of a text, and hides those that the screen shows.

use std::ops::Range;
use std::sync::LazyLock;

use regex::{Captures, Regex, RegexSet};

use crate::cell::Cell;
use crate::screen::Screen;
use crate::view::Position;

/// Character drawn in place of each one of a secret.
const MASK: char = '•';

/// Lines above the visible ones that are read, so that a key that starts there is known.
const LOOKBACK: usize = 100;

/// Shapes of the secrets. When one has a group called `s`, only that part is secret.
const PATTERNS: [&str; 11] = [
    r"\bgh[pousr]_[A-Za-z0-9]{36,}",
    r"\bgithub_pat_[A-Za-z0-9_]{50,}",
    r"\bsk-[A-Za-z0-9_-]{20,}",
    r"\bhf_[A-Za-z0-9]{30,}",
    r"\bAIza[0-9A-Za-z_-]{35}",
    r"\bAKIA[0-9A-Z]{16}\b",
    r"\bxox[abprs]-[A-Za-z0-9-]{10,}",
    r"\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}",
    r"(?s)-----BEGIN [A-Z ]*PRIVATE KEY-----(?P<s>.*?)(?:-----END|\z)",
    r#"(?i)(?:password|passwd|secret|token|api[_-]?key|access[_-]?key)["']?[ \t]*[=:][ \t]*["']?(?P<s>[^\s"'$%(){}<>]{6,})"#,
    r"(?i)(?:\bbearer[ \t]+|://[^/\s:@]+:)(?P<s>[A-Za-z0-9._~+/=!*-]{8,})",
];

/// The compiled shapes.
static SHAPES: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    PATTERNS
        .iter()
        .filter_map(|pattern: &&str| Regex::new(pattern).ok())
        .collect()
});

/// All the shapes at once, to tell quickly that a text holds no secret.
static ANY_SHAPE: LazyLock<Option<RegexSet>> = LazyLock::new(|| RegexSet::new(PATTERNS).ok());

/// The parts of a text that are secrets, as ranges of bytes in order and apart.
fn find_secrets(text: &str) -> Vec<Range<usize>> {
    if ANY_SHAPE
        .as_ref()
        .is_some_and(|shapes: &RegexSet| !shapes.is_match(text))
    {
        return Vec::new();
    }
    let mut found: Vec<Range<usize>> = SHAPES
        .iter()
        .flat_map(|shape: &Regex| shape.captures_iter(text))
        .filter_map(|captures: Captures<'_>| {
            let secret: regex::Match<'_> = captures.name("s").or_else(|| captures.get(0))?;
            Some(secret.range())
        })
        .filter(|range: &Range<usize>| !range.is_empty())
        .collect();
    found.sort_by_key(|range: &Range<usize>| range.start);
    let mut apart: Vec<Range<usize>> = Vec::new();
    for range in found {
        match apart.last_mut() {
            Some(last) if range.start < last.end => last.end = last.end.max(range.end),
            _ => apart.push(range),
        }
    }
    apart
}

/// A text with its secrets replaced, as it can be kept.
pub fn redact(text: &str) -> String {
    let mut redacted: String = text.to_string();
    for range in find_secrets(text).into_iter().rev() {
        redacted.replace_range(range, &MASK.to_string().repeat(8));
    }
    redacted
}

impl Screen {
    /// Masks the secrets of the visible lines that were not revealed. `first` is the index
    /// of the first of them.
    pub(crate) fn mask_secrets(&self, lines: &mut [Vec<Cell>], numbers: &[usize]) {
        let (Some(first), Some(last)) = (numbers.first(), numbers.last()) else {
            return;
        };
        let start: usize = first - self.history.first_number();
        let end: usize = last - self.history.first_number() + 1;
        for secret in self.secrets(start, end) {
            if secret
                .first()
                .is_none_or(|start: &Position| self.revealed.contains(start))
            {
                continue;
            }
            for position in secret {
                if let Some(cell) = numbers
                    .binary_search(&position.line)
                    .ok()
                    .and_then(|row: usize| lines.get_mut(row))
                    .and_then(|line: &mut Vec<Cell>| line.get_mut(position.column))
                {
                    cell.character = MASK;
                    cell.clear_marks();
                }
            }
        }
    }

    /// Reveals the secret under a position, or hides it again. Returns whether there is one.
    pub fn toggle_secret(&mut self, position: Position) -> bool {
        let Some(index) = position.line.checked_sub(self.history.first_number()) else {
            return false;
        };
        let start: Option<Position> = self
            .secrets(index, index + 1)
            .into_iter()
            .find(|secret: &Vec<Position>| secret.contains(&position))
            .and_then(|secret: Vec<Position>| secret.first().copied());
        let Some(start) = start else {
            return false;
        };
        if !self.revealed.remove(&start) {
            self.revealed.insert(start);
        }
        true
    }

    /// The cells of each secret of some lines, given by their indexes.
    fn secrets(&self, from: usize, to: usize) -> Vec<Vec<Position>> {
        let mut text: String = String::new();
        self.read_lines(from, to, |character: char, _| text.push(character));
        let found: Vec<Range<usize>> = find_secrets(&text);
        if found.is_empty() {
            return Vec::new();
        }
        let mut cells: Vec<(usize, Position)> = Vec::new();
        let mut offset: usize = 0;
        self.read_lines(from, to, |character: char, position: Option<Position>| {
            cells.extend(position.map(|position: Position| (offset, position)));
            offset += character.len_utf8();
        });
        found
            .into_iter()
            .map(|range: Range<usize>| {
                cells
                    .iter()
                    .filter(|(offset, _)| range.contains(offset))
                    .map(|(_, position): &(usize, Position)| *position)
                    .collect()
            })
            .collect()
    }

    /// Gives the characters of some lines and of those before them, each with its cell, and
    /// a new line, without one, where a line does not continue in the next.
    fn read_lines(&self, from: usize, to: usize, mut read: impl FnMut(char, Option<Position>)) {
        for index in from.saturating_sub(LOOKBACK)..to {
            let Some(line) = self.line(index) else {
                continue;
            };
            let number: usize = self.history.first_number() + index;
            for (column, cell) in line.iter().enumerate().filter(|(_, cell)| cell.width > 0) {
                let position: Position = Position {
                    line: number,
                    column,
                };
                read(cell.character, Some(position));
            }
            if !line.last().is_some_and(|cell: &Cell| cell.wraps) {
                read('\n', None);
            }
        }
    }
}
