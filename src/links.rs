//! The web links on the screen, each with the letter that opens it from the keyboard.

use std::process::Command;

use otter_core::{Cell, Position, Snapshot};

/// Starts of the addresses that are taken as links.
const SCHEMES: [&str; 2] = ["https://", "http://"];

/// Characters that end a link, besides spaces.
const ENDINGS: &str = "<>\"'`|{}^\\•│";

/// Letters that open the links, the first for the lowest one.
const LETTERS: &str = "abcdefghijklmnopqrstuvwxyz";

/// A link on the screen, where it starts and the letter that opens it.
pub struct Link {
    pub letter: char,
    pub start: Position,
    pub address: String,
}

/// The links of the visible lines, lettered from the bottom up.
pub fn find(snapshot: &Snapshot) -> Vec<Link> {
    let mut text: String = String::new();
    let mut starts: Vec<(usize, Position)> = Vec::new();
    for (row, line) in snapshot.lines.iter().enumerate() {
        for (column, cell) in line.iter().enumerate().filter(|(_, cell)| cell.width > 0) {
            let position: Position = Position {
                line: snapshot.first_line + row,
                column,
            };
            starts.push((text.len(), position));
            text.push(cell.character);
        }
        if !line.last().is_some_and(|cell: &Cell| cell.wraps) {
            text.push('\n');
        }
    }
    let found: Vec<(usize, &str)> = addresses(&text);
    found
        .into_iter()
        .rev()
        .zip(LETTERS.chars())
        .filter_map(|((offset, address), letter): ((usize, &str), char)| {
            let (_, start): &(usize, Position) = starts.iter().find(|(at, _)| *at == offset)?;
            Some(Link {
                letter,
                start: *start,
                address: address.to_string(),
            })
        })
        .collect()
}

/// Opens an address in the browser of the user.
pub fn open(address: &str) -> std::io::Result<()> {
    Command::new("rundll32.exe")
        .args(["url.dll,FileProtocolHandler", address])
        .spawn()
        .map(|_| ())
}

/// The addresses of a text, each with the byte where it starts.
fn addresses(text: &str) -> Vec<(usize, &str)> {
    let mut found: Vec<(usize, &str)> = Vec::new();
    let mut end: usize = 0;
    for (offset, _) in text.match_indices("http") {
        let rest: &str = &text[offset..];
        let Some(scheme) = SCHEMES
            .iter()
            .find(|scheme: &&&str| rest.starts_with(**scheme))
        else {
            continue;
        };
        if offset < end {
            continue;
        }
        let length: usize = rest
            .find(|character: char| character.is_whitespace() || ENDINGS.contains(character))
            .unwrap_or(rest.len());
        let address: &str = trim_punctuation(&rest[..length]);
        if address.len() > scheme.len() {
            end = offset + address.len();
            found.push((offset, address));
        }
    }
    found
}

/// An address without the punctuation of the sentence around it. A closing bracket stays
/// when the address opens it.
fn trim_punctuation(mut address: &str) -> &str {
    loop {
        let unopened = |open: char, close: char| {
            address.ends_with(close)
                && address.matches(close).count() > address.matches(open).count()
        };
        if address.ends_with(['.', ',', ';', ':', '!', '?'])
            || unopened('(', ')')
            || unopened('[', ']')
        {
            address = &address[..address.len() - 1];
        } else {
            return address;
        }
    }
}
