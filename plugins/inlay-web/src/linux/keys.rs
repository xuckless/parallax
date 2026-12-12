//! A key the window heard, as WPE takes it: an XKB keycode (the evdev code plus 8) and a keysym, which WebKit reads back
//! as `KeyboardEvent.code` and `key`, and types from. GPUI gives a key's name and what it types, so the code is the one
//! the key has on a US keyboard.
//!
//! Ported from expo/exact host/linux/web/src/keys.rs @ dab971559dfb6d46160f9fb068a512146c95b8cc. Copyright (c) 2026 650
//! Industries, Inc. (Expo). MIT, see third_party/exact/LICENSE.

use parallax::gpui::{Keystroke, Modifiers};

/// What XKB adds to an evdev code.
const XKB: u32 = 8;

/// GPUI's name of a key that types nothing (or not only its character), its evdev code, its keysym. To add a key: a row.
const NAMED: [(&str, u32, u32); 31] = [
    ("escape", 1, 0xff1b),
    ("backspace", 14, 0xff08),
    ("tab", 15, 0xff09),
    ("enter", 28, 0xff0d),
    ("space", 57, 0x20),
    ("capslock", 58, 0xffe5),
    ("f1", 59, 0xffbe),
    ("f2", 60, 0xffbf),
    ("f3", 61, 0xffc0),
    ("f4", 62, 0xffc1),
    ("f5", 63, 0xffc2),
    ("f6", 64, 0xffc3),
    ("f7", 65, 0xffc4),
    ("f8", 66, 0xffc5),
    ("f9", 67, 0xffc6),
    ("f10", 68, 0xffc7),
    ("f11", 87, 0xffc8),
    ("f12", 88, 0xffc9),
    ("home", 102, 0xff50),
    ("up", 103, 0xff52),
    ("pageup", 104, 0xff55),
    ("left", 105, 0xff51),
    ("right", 106, 0xff53),
    ("end", 107, 0xff57),
    ("down", 108, 0xff54),
    ("pagedown", 109, 0xff56),
    ("insert", 110, 0xff63),
    ("delete", 111, 0xffff),
    ("menu", 127, 0xff67),
    ("back", 158, 0x1008_ff26),
    ("forward", 159, 0x1008_ff27),
];

/// The rows of a US keyboard: the evdev code of the first key, what the keys type, and with Shift.
const ROWS: [(u32, &str, &str); 6] = [
    (2, "1234567890-=", "!@#$%^&*()_+"),
    (16, "qwertyuiop[]", "QWERTYUIOP{}"),
    (30, "asdfghjkl;'", "ASDFGHJKL:\""),
    (41, "`", "~"),
    (43, "\\", "|"),
    (44, "zxcvbnm,./", "ZXCVBNM<>?"),
];

/// A modifier's own key, the left one.
pub struct Modifier {
    pub held: fn(&Modifiers) -> bool,
    pub keycode: u32,
    pub keysym: u32,
    /// Its `WPEModifiers` bit.
    bit: u32,
}

pub const MODIFIERS: [Modifier; 4] = [
    Modifier {
        held: |held| held.control,
        keycode: 29 + XKB,
        keysym: 0xffe3,
        bit: 1,
    },
    Modifier {
        held: |held| held.shift,
        keycode: 42 + XKB,
        keysym: 0xffe1,
        bit: 1 << 1,
    },
    Modifier {
        held: |held| held.alt,
        keycode: 56 + XKB,
        keysym: 0xffe9,
        bit: 1 << 2,
    },
    Modifier {
        held: |held| held.platform,
        keycode: 125 + XKB,
        keysym: 0xffe7,
        bit: 1 << 3,
    },
];

/// `WPEModifiers`.
pub fn modifiers(held: &Modifiers) -> u32 {
    MODIFIERS
        .iter()
        .filter(|modifier| (modifier.held)(held))
        .fold(0, |bits, modifier| bits | modifier.bit)
}

/// The keycode and keysym; 0 for what is unknown.
pub fn key(stroke: &Keystroke) -> (u32, u32) {
    let name = stroke.key.as_str();
    if let Some((_, code, keysym)) = NAMED.iter().find(|(named, ..)| *named == name) {
        return (code + XKB, *keysym);
    }
    let row = ROWS.iter().find_map(|(first, plain, shifted)| {
        let at = plain.find(name).or_else(|| shifted.find(name))?;
        Some((first + at as u32, shifted.get(at..at + 1)?))
    });
    let typed = match (&stroke.key_char, row) {
        (Some(typed), _) => typed.as_str(),
        // With Control or Alt it types nothing, but the page still reads the key.
        (None, Some((_, shifted))) if stroke.modifiers.shift => shifted,
        (None, _) => name,
    };
    (row.map_or(0, |(code, _)| code + XKB), keysym(typed))
}

/// The keysym of a character: its own (Latin-1 by its code point, the rest as `0x01000000` plus it, as
/// `xkb_utf32_to_keysym` gives); 0 (`NoSymbol`) for anything else.
fn keysym(key: &str) -> u32 {
    let mut chars = key.chars();
    match (chars.next().map(u32::from), chars.next()) {
        (Some(c @ (0x20..=0x7e | 0xa0..=0xff)), None) => c,
        (None, _) | (_, Some(_)) | (Some(0..=0x1f | 0x7f..=0x9f), None) => 0,
        (Some(c), None) => 0x0100_0000 + c,
    }
}
