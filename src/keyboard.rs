//! Translation of the keys of Slint to the bytes that a terminal sends.

use slint::platform::Key;

/// Modifier keys held during a key press.
#[derive(Clone, Copy)]
pub struct Modifiers {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Modifiers {
    /// Number that stands for the held keys inside a sequence, 1 when there are none.
    fn code(self) -> u8 {
        1 + u8::from(self.shift) + 2 * u8::from(self.alt) + 4 * u8::from(self.control)
    }
}

/// What a key asks of the terminal instead of the shell.
#[derive(Clone, Copy)]
pub enum Command {
    Copy,
    Paste,
    PageUp,
    PageDown,
    NewTab,
    CloseTab,
    NextTab,
    PreviousTab,
    Search,
    PreviousPrompt,
    NextPrompt,
    CopyOutput,
    History,
    Links,
    Settings,
    Shells,
    Palette,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    MakeDefaultTerminal,
    RestoreDefaultTerminal,
    ToggleContextMenu,
}

/// What a key asks while a command is selected.
#[derive(Clone, Copy)]
pub enum BlockAction {
    Previous,
    Next,
    Edit,
    Run,
    CopyCommand,
    CopyOutput,
    Fold,
    Leave,
}

/// The action of a key on the selected command, if it has one.
pub fn block_action(text: &str) -> Option<BlockAction> {
    let character: char = text.chars().next()?.to_ascii_lowercase();
    let is = |key: Key| char::from(key) == character;
    match character {
        'r' => Some(BlockAction::Run),
        'c' => Some(BlockAction::CopyCommand),
        'o' => Some(BlockAction::CopyOutput),
        ' ' => Some(BlockAction::Fold),
        _ if is(Key::UpArrow) => Some(BlockAction::Previous),
        _ if is(Key::DownArrow) => Some(BlockAction::Next),
        _ if is(Key::Return) => Some(BlockAction::Edit),
        _ if is(Key::Escape) => Some(BlockAction::Leave),
        _ => None,
    }
}

/// Command of a key press, if it is a shortcut of the terminal.
///
/// Control with C copies only while there is a selection, so that it can still interrupt.
/// A full screen program keeps Control with K, T and W; Otter then takes the last two only
/// with Shift. A modifier pressed on its own is never a shortcut.
pub fn command(
    text: &str,
    modifiers: Modifiers,
    has_selection: bool,
    full_screen: bool,
) -> Option<Command> {
    let character: char = text.chars().next()?.to_ascii_lowercase();
    if is_modifier(character) {
        return None;
    }
    let is = |key: Key| char::from(key) == character;
    let control: bool = modifiers.control && !modifiers.alt;
    match character {
        'k' if control && !modifiers.shift && !full_screen => Some(Command::Palette),
        't' if control && (modifiers.shift || !full_screen) => Some(Command::NewTab),
        'w' if control && (modifiers.shift || !full_screen) => Some(Command::CloseTab),
        'f' | '\u{6}' if control && modifiers.shift => Some(Command::Search),
        'o' | '\u{f}' if control && modifiers.shift => Some(Command::CopyOutput),
        'h' | '\u{8}' if control && modifiers.shift => Some(Command::History),
        'l' | '\u{c}' if control && modifiers.shift => Some(Command::Links),
        'p' if control && modifiers.shift => Some(Command::Shells),
        'i' if control && !modifiers.shift => Some(Command::Settings),
        '+' | '=' if control => Some(Command::ZoomIn),
        '-' | '_' | '\u{1f}' if control => Some(Command::ZoomOut),
        '0' if control => Some(Command::ZoomReset),
        _ if control && modifiers.shift && is(Key::UpArrow) => Some(Command::PreviousPrompt),
        _ if control && modifiers.shift && is(Key::DownArrow) => Some(Command::NextPrompt),
        _ if control && modifiers.shift && (is(Key::Tab) || is(Key::Backtab)) => {
            Some(Command::PreviousTab)
        }
        _ if control && is(Key::Tab) => Some(Command::NextTab),
        'c' | '\u{3}' if control && (modifiers.shift || has_selection) => Some(Command::Copy),
        'v' if control => Some(Command::Paste),
        _ if modifiers.shift && is(Key::Insert) => Some(Command::Paste),
        _ if modifiers.shift && is(Key::PageUp) => Some(Command::PageUp),
        _ if modifiers.shift && is(Key::PageDown) => Some(Command::PageDown),
        _ => None,
    }
}

/// How the sequence of a special key is written.
#[derive(Clone, Copy)]
enum Sequence {
    /// An arrow, Home or End, named by its last letter.
    Cursor(char),
    /// One of the first four function keys.
    Function(char),
    /// A key named by a number followed by a tilde.
    Numbered(u8),
}

/// Bytes for a key press, empty for keys that send nothing.
///
/// `application_cursor` is the mode in which full screen programs ask for other arrows.
pub fn encode(text: &str, modifiers: Modifiers, application_cursor: bool) -> Vec<u8> {
    let Some(character) = text.chars().next() else {
        return Vec::new();
    };
    if let Some(sequence) = special_key(character) {
        return write_sequence(sequence, modifiers, application_cursor);
    }
    if let Some(bytes) = editing_key(character, modifiers) {
        return bytes;
    }
    if is_modifier(character) {
        return Vec::new();
    }
    typed_text(text, character, modifiers)
}

/// Sequence of an arrow, function or navigation key.
fn special_key(character: char) -> Option<Sequence> {
    let keys: [(Key, Sequence); 22] = [
        (Key::UpArrow, Sequence::Cursor('A')),
        (Key::DownArrow, Sequence::Cursor('B')),
        (Key::RightArrow, Sequence::Cursor('C')),
        (Key::LeftArrow, Sequence::Cursor('D')),
        (Key::Home, Sequence::Cursor('H')),
        (Key::End, Sequence::Cursor('F')),
        (Key::F1, Sequence::Function('P')),
        (Key::F2, Sequence::Function('Q')),
        (Key::F3, Sequence::Function('R')),
        (Key::F4, Sequence::Function('S')),
        (Key::Insert, Sequence::Numbered(2)),
        (Key::Delete, Sequence::Numbered(3)),
        (Key::PageUp, Sequence::Numbered(5)),
        (Key::PageDown, Sequence::Numbered(6)),
        (Key::F5, Sequence::Numbered(15)),
        (Key::F6, Sequence::Numbered(17)),
        (Key::F7, Sequence::Numbered(18)),
        (Key::F8, Sequence::Numbered(19)),
        (Key::F9, Sequence::Numbered(20)),
        (Key::F10, Sequence::Numbered(21)),
        (Key::F11, Sequence::Numbered(23)),
        (Key::F12, Sequence::Numbered(24)),
    ];
    keys.into_iter()
        .find(|(key, _): &(Key, Sequence)| char::from(*key) == character)
        .map(|(_, sequence): (Key, Sequence)| sequence)
}

/// Writes the sequence of a special key with the held modifiers.
fn write_sequence(sequence: Sequence, modifiers: Modifiers, application_cursor: bool) -> Vec<u8> {
    let code: u8 = modifiers.code();
    let text: String = match sequence {
        Sequence::Cursor(letter) if code == 1 && application_cursor => format!("\x1bO{letter}"),
        Sequence::Cursor(letter) if code == 1 => format!("\x1b[{letter}"),
        Sequence::Function(letter) if code == 1 => format!("\x1bO{letter}"),
        Sequence::Cursor(letter) | Sequence::Function(letter) => {
            format!("\x1b[1;{code}{letter}")
        }
        Sequence::Numbered(number) if code == 1 => format!("\x1b[{number}~"),
        Sequence::Numbered(number) => format!("\x1b[{number};{code}~"),
    };
    text.into_bytes()
}

/// Bytes of Enter, Backspace and the backwards Tab.
fn editing_key(character: char, modifiers: Modifiers) -> Option<Vec<u8>> {
    let is = |key: Key| char::from(key) == character;
    let bytes: &[u8] = if is(Key::Return) {
        b"\r"
    } else if is(Key::Backspace) && modifiers.control {
        b"\x08"
    } else if is(Key::Backspace) {
        b"\x7f"
    } else if is(Key::Backtab) || (is(Key::Tab) && modifiers.shift) {
        b"\x1b[Z"
    } else {
        return None;
    };
    Some(bytes.to_vec())
}

/// Bytes of a key that writes text, changed by Control or Alt.
///
/// Control with Alt is how AltGr arrives, so that combination keeps the text.
fn typed_text(text: &str, character: char, modifiers: Modifiers) -> Vec<u8> {
    if modifiers.control && !modifiers.alt {
        if character.is_ascii_alphabetic() || ['[', '\\', ']'].contains(&character) {
            return vec![character.to_ascii_lowercase() as u8 & 0x1f];
        }
        if character == ' ' {
            return vec![0];
        }
    }
    let mut bytes: Vec<u8> = text.as_bytes().to_vec();
    if modifiers.alt && !modifiers.control {
        bytes.insert(0, 0x1b);
    }
    bytes
}

/// Whether the character stands for a modifier key pressed on its own.
pub fn is_modifier(character: char) -> bool {
    ('\u{10}'..='\u{18}').contains(&character)
}
