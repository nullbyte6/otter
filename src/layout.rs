//! Splits the grid into the rectangles and the pieces of text to draw.

use otter_core::{Cell, Position, Snapshot, Style};

use crate::colors::{self, Rgb, Scheme};
use crate::quads::Quad;

/// Size of a cell of the grid.
#[derive(Clone, Copy)]
pub struct CellSize {
    pub width: f32,
    pub height: f32,
}

/// Text that shapes the same way wherever it appears.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Glyphs {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
}

/// A piece of text placed at a cell of the grid.
pub struct Piece {
    pub glyphs: Glyphs,
    pub color: Rgb,
    pub column: usize,
    pub row: usize,
    pub columns: usize,
}

/// Pieces of text of the lines.
///
/// Plain ASCII of one style goes together. Every other character goes alone, so that the
/// font that draws it cannot move what follows out of its column.
pub fn pieces(lines: &[Vec<Cell>], scheme: &Scheme) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    for (row, line) in lines.iter().enumerate() {
        let mut open: bool = false;
        for (column, cell) in line.iter().enumerate() {
            if cell.width == 0 {
                continue;
            }
            let plain: bool = cell.character.is_ascii() && cell.marks.is_empty();
            if open && plain && extends(pieces.last(), cell, scheme) {
                if let Some(piece) = pieces.last_mut() {
                    piece.glyphs.text.push(cell.character);
                    piece.columns += 1;
                }
            } else if cell.character != ' ' {
                pieces.push(piece(cell, column, row, scheme));
                open = plain;
            } else {
                open = false;
            }
        }
    }
    pieces
}

/// Whether a plain cell can join the piece before it.
fn extends(piece: Option<&Piece>, cell: &Cell, scheme: &Scheme) -> bool {
    piece.is_some_and(|piece: &Piece| {
        piece.color == colors::resolve(cell.style, scheme).0
            && piece.glyphs.bold == cell.style.bold
            && piece.glyphs.italic == cell.style.italic
    })
}

/// A piece that starts with a cell.
fn piece(cell: &Cell, column: usize, row: usize, scheme: &Scheme) -> Piece {
    let mut text: String = cell.character.to_string();
    text.push_str(&cell.marks);
    Piece {
        glyphs: Glyphs {
            text,
            bold: cell.style.bold,
            italic: cell.style.italic,
        },
        color: colors::resolve(cell.style, scheme).0,
        column,
        row,
        columns: usize::from(cell.width),
    }
}

/// Rectangles of the backgrounds and underlines of the lines, for cells in physical pixels.
pub fn quads(lines: &[Vec<Cell>], cell_size: CellSize, scheme: &Scheme) -> Vec<Quad> {
    let mut quads: Vec<Quad> = Vec::new();
    for (row, line) in lines.iter().enumerate() {
        let mut start: usize = 0;
        for run in line.chunk_by(|first: &Cell, second: &Cell| first.style == second.style) {
            let end: usize = start + run.len();
            let place: (usize, std::ops::Range<usize>) = (row, start..end);
            push_run(&mut quads, run[0].style, place, cell_size, scheme);
            start = end;
        }
    }
    quads
}

/// Rectangles over the marked cells of the visible lines.
pub fn selection_quads(
    snapshot: &Snapshot,
    (start, end): (Position, Position),
    cell: CellSize,
    scheme: &Scheme,
) -> Vec<Quad> {
    let mut quads: Vec<Quad> = Vec::new();
    for (row, line) in snapshot.lines.iter().enumerate() {
        let number: usize = snapshot.first_line + row;
        if number < start.line || number > end.line {
            continue;
        }
        let from: usize = if number == start.line {
            start.column
        } else {
            0
        };
        let to: usize = if number == end.line {
            (end.column + 1).min(line.len())
        } else {
            line.len()
        };
        quads.push(Quad {
            left: (from as f32 * cell.width).round(),
            top: (row as f32 * cell.height).round(),
            right: (to as f32 * cell.width).round(),
            bottom: ((row + 1) as f32 * cell.height).round(),
            color: scheme.selection,
        });
    }
    quads
}

/// Adds the rectangles of some columns that share a style.
fn push_run(
    quads: &mut Vec<Quad>,
    style: Style,
    (row, columns): (usize, std::ops::Range<usize>),
    cell: CellSize,
    scheme: &Scheme,
) {
    let (foreground, background): (Rgb, Rgb) = colors::resolve(style, scheme);
    let left: f32 = (columns.start as f32 * cell.width).round();
    let right: f32 = (columns.end as f32 * cell.width).round();
    let top: f32 = (row as f32 * cell.height).round();
    let bottom: f32 = ((row + 1) as f32 * cell.height).round();
    if background != scheme.background {
        quads.push(Quad {
            left,
            top,
            right,
            bottom,
            color: background,
        });
    }
    if style.underline {
        let thickness: f32 = (cell.height / 18.0).round().max(1.0);
        quads.push(Quad {
            left,
            top: bottom - thickness * 2.0,
            right,
            bottom: bottom - thickness,
            color: foreground,
        });
    }
}
