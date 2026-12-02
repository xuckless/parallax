// Ported from flutter/flutter packages/flutter/test/services/text_formatter_test.dart @ 3.50.1 (ae9b586f34): its
// length limiting rows. Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

use parallax_platform::behaviour::MaxLengthEnforcement::{
    self, Enforced, TruncateAfterCompositionEnds,
};

use super::{TextEditingValue, limit_length, truncate};
use crate::text_selection::Selection;

fn value(text: &str, (base, extent): (usize, usize)) -> TextEditingValue {
    TextEditingValue {
        text: text.to_string(),
        selection: Selection { base, extent },
        composing: None,
    }
}

/// "test provided formatters"' new value: `a1b(2c3\nd4)e5f6`, the parentheses the selection.
fn provided() -> TextEditingValue {
    value("a1b2c3\nd4e5f6", (3, 9))
}

/// `formatEditUpdate` rows: (Flutter test, old, new, max length, enforcement, expected). Flutter's tests run as
/// Android (`Enforced`) unless they say; its UTF-16 offsets are UTF-8 bytes here.
#[test]
fn format_edit_update_rows() {
    let empty = TextEditingValue::default;
    let unicorns = "\u{1f984}".repeat(4);
    type Row = (
        &'static str,
        TextEditingValue,
        TextEditingValue,
        usize,
        MaxLengthEnforcement,
        TextEditingValue,
    );
    let rows: [Row; 13] = [
        (
            "test length limiting formatter",
            empty(),
            provided(),
            6,
            Enforced,
            value("a1b2c3", (3, 6)),
        ),
        (
            "test length limiting formatter with zero-length string",
            empty(),
            value("", (0, 0)),
            1,
            Enforced,
            value("", (0, 0)),
        ),
        (
            "test length limiting formatter with non-BMP Unicode scalar values",
            empty(),
            value(&unicorns, (16, 16)),
            2,
            Enforced,
            value(&"\u{1f984}".repeat(2), (8, 8)),
        ),
        (
            "test length limiting formatter with complex Unicode characters: unicorn and space",
            empty(),
            value("\u{1F984}\u{0020}", (4, 4)),
            1,
            Enforced,
            value("\u{1F984}", (4, 4)),
        ),
        (
            "test length limiting formatter with complex Unicode characters: X and Y",
            empty(),
            value("\u{0058}\u{0059}", (1, 1)),
            1,
            Enforced,
            value("\u{0058}", (1, 1)),
        ),
        (
            "test length limiting formatter when selection is off the end",
            empty(),
            provided(),
            2,
            Enforced,
            value("a1", (2, 2)),
        ),
        (
            "Passes through when under limit",
            value("aaa", (0, 0)),
            value("aaab", (0, 0)),
            10,
            Enforced,
            value("aaab", (0, 0)),
        ),
        (
            "Uses old value when at the limit",
            value("aaaaaaaaaa", (0, 0)),
            value("aaaaabbbbbaaaaa", (0, 0)),
            10,
            Enforced,
            value("aaaaaaaaaa", (0, 0)),
        ),
        (
            "Truncates newValue when oldValue already over limit",
            value(&"a".repeat(20), (0, 0)),
            value(&"b".repeat(20), (0, 0)),
            10,
            Enforced,
            value(&"b".repeat(10), (0, 0)),
        ),
        (
            "composing past the limit waits for the composition to end (truncateAfterCompositionEnds)",
            value("ab", (2, 2)),
            TextEditingValue {
                composing: Some(2..5),
                ..value("abcde", (5, 5))
            },
            3,
            TruncateAfterCompositionEnds,
            TextEditingValue {
                composing: Some(2..5),
                ..value("abcde", (5, 5))
            },
        ),
        (
            "empty composing range does not exempt new value from truncation",
            value("ab", (2, 2)),
            TextEditingValue {
                composing: Some(5..5),
                ..value("abcde", (5, 5))
            },
            3,
            TruncateAfterCompositionEnds,
            value("abc", (3, 3)),
        ),
        (
            "out-of-bounds composing range does not exempt new value from truncation",
            value("ab", (2, 2)),
            TextEditingValue {
                composing: Some(2..99),
                ..value("abcde", (5, 5))
            },
            3,
            TruncateAfterCompositionEnds,
            TextEditingValue {
                composing: Some(2..3),
                ..value("abc", (3, 3))
            },
        ),
        (
            "empty composing range on old value at limit still keeps old value",
            TextEditingValue {
                composing: Some(3..3),
                ..value("abc", (3, 3))
            },
            value("abcd", (4, 4)),
            3,
            TruncateAfterCompositionEnds,
            TextEditingValue {
                composing: Some(3..3),
                ..value("abc", (3, 3))
            },
        ),
    ];
    for (name, old, new, max_length, enforcement, expected) in rows {
        assert_eq!(
            limit_length(old, new, max_length, enforcement),
            expected,
            "{name}"
        );
    }
}

/// `truncate` rows: (Flutter test, value, max length, expected text and caret).
#[test]
fn truncate_rows() {
    let rows = [
        (
            "Removes characters from the end",
            value("01234567890", (0, 0)),
            10,
            ("0123456789", 0),
        ),
        (
            "Counts surrogate pairs as single characters",
            value("😆01234567890", (15, 15)),
            10,
            ("😆012345678", 13),
        ),
        (
            "Counts grapheme clusters as single characters",
            value("👨‍👩‍👦01234567890", (29, 29)),
            10,
            ("👨‍👩‍👦012345678", 27),
        ),
        (
            "a composing range past the cut ends at it",
            TextEditingValue {
                composing: Some(1..5),
                ..value("abcde", (5, 5))
            },
            3,
            ("abc", 3),
        ),
    ];
    for (name, value, max_length, (text, caret)) in rows {
        let truncated = truncate(value.clone(), max_length);
        assert_eq!(
            (truncated.text.as_str(), truncated.selection),
            (text, Selection::collapsed(caret)),
            "{name}"
        );
        let composing = value
            .composing
            .map(|composing| composing.start..composing.end.min(text.len()));
        assert_eq!(truncated.composing, composing, "{name}: composing");
    }
}
