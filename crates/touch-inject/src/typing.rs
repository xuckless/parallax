//! Ported from AutomateThePlanet/appium-novawindows-driver lib/winapi/user32.ts (`charToKeyboardEvents`, its
//! printable-character part) and lib/winapi/types/scancode.ts @ 9fa30b6164abf54f0314eb519c4bc6224c8ee279.
//! Copyright the appium-novawindows-driver authors. Apache-2.0, see third_party/appium/LICENSE.
//!
//! How Appium's Windows driver types text: a lower-case letter or a digit is its key's scan code (so it also works in
//! shortcuts), any other character (`@`, upper case, punctuation) is sent as itself (`KEYEVENTF_UNICODE`), whatever
//! the keyboard layout. Dropped: its special keys (Appium's private-use key characters; `key` sends virtual keys).

/// One keystroke `SendInput` sends for a character: down, then up.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Stroke {
    /// A set 1 scan code (`KEYEVENTF_SCANCODE`).
    Scan(u16),
    /// A UTF-16 code unit sent as a character (`KEYEVENTF_UNICODE`).
    Unicode(u16),
}

/// scancode.ts's rows for the characters sent by scan code, `ScanCode.N1` … `ScanCode.M`. To send another character
/// by scan code, add its row.
const SCAN_CODES: [(char, u16); 36] = [
    ('1', 0x02),
    ('2', 0x03),
    ('3', 0x04),
    ('4', 0x05),
    ('5', 0x06),
    ('6', 0x07),
    ('7', 0x08),
    ('8', 0x09),
    ('9', 0x0A),
    ('0', 0x0B),
    ('q', 0x10),
    ('w', 0x11),
    ('e', 0x12),
    ('r', 0x13),
    ('t', 0x14),
    ('y', 0x15),
    ('u', 0x16),
    ('i', 0x17),
    ('o', 0x18),
    ('p', 0x19),
    ('a', 0x1E),
    ('s', 0x1F),
    ('d', 0x20),
    ('f', 0x21),
    ('g', 0x22),
    ('h', 0x23),
    ('j', 0x24),
    ('k', 0x25),
    ('l', 0x26),
    ('z', 0x2C),
    ('x', 0x2D),
    ('c', 0x2E),
    ('v', 0x2F),
    ('b', 0x30),
    ('n', 0x31),
    ('m', 0x32),
];

/// The keystrokes that type `text`, one per character (a character outside the BMP: one per UTF-16 unit).
pub fn strokes(text: &str) -> Vec<Stroke> {
    text.chars()
        .flat_map(|c| match SCAN_CODES.iter().find(|(key, _)| *key == c) {
            Some((_, code)) => vec![Stroke::Scan(*code)],
            None => c
                .encode_utf16(&mut [0; 2])
                .iter()
                .map(|unit| Stroke::Unicode(*unit))
                .collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appium_typing_rule() {
        let rows: [(&str, &str, Vec<Stroke>); 4] = [
            ("a letter by scan code", "a", vec![Stroke::Scan(0x1E)]),
            ("a digit by scan code", "2", vec![Stroke::Scan(0x03)]),
            ("@ as itself", "@", vec![Stroke::Unicode(0x40)]),
            (
                "upper case and an emoji as themselves",
                "A😀",
                vec![
                    Stroke::Unicode(0x41),
                    Stroke::Unicode(0xD83D),
                    Stroke::Unicode(0xDE00),
                ],
            ),
        ];
        for (name, text, want) in rows {
            assert_eq!(strokes(text), want, "{name}");
        }
    }
}
