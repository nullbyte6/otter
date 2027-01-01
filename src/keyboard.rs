//! Translation of the keys of Slint to the bytes that a terminal sends.

use slint::platform::Key;

/// Bytes for a key press, empty for keys that send nothing.
pub fn encode(text: &str, control: bool, alt: bool) -> Vec<u8> {
    let Some(character) = text.chars().next() else {
        return Vec::new();
    };
    if let Some(sequence) = special_key(character) {
        return sequence.to_vec();
    }
    if is_modifier(character) {
        return Vec::new();
    }
    if control && !alt && character.is_ascii_alphabetic() {
        return vec![character.to_ascii_lowercase() as u8 & 0x1f];
    }
    text.as_bytes().to_vec()
}

/// Sequence of a key that does not send its own text.
fn special_key(character: char) -> Option<&'static [u8]> {
    let keys: [(Key, &[u8]); 11] = [
        (Key::Return, b"\r"),
        (Key::Backspace, b"\x7f"),
        (Key::Delete, b"\x1b[3~"),
        (Key::UpArrow, b"\x1b[A"),
        (Key::DownArrow, b"\x1b[B"),
        (Key::RightArrow, b"\x1b[C"),
        (Key::LeftArrow, b"\x1b[D"),
        (Key::Home, b"\x1b[H"),
        (Key::End, b"\x1b[F"),
        (Key::PageUp, b"\x1b[5~"),
        (Key::PageDown, b"\x1b[6~"),
    ];
    keys.into_iter()
        .find(|(key, _): &(Key, &[u8])| char::from(*key) == character)
        .map(|(_, sequence): (Key, &[u8])| sequence)
}

/// Whether the character stands for a modifier key pressed on its own.
fn is_modifier(character: char) -> bool {
    ('\u{10}'..='\u{18}').contains(&character)
}
