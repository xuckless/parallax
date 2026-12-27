//! The key table on the test platform: every binding on every host family that binds it.

use gpui::TestAppContext;
use parallax_ext::text_selection::Selection;

use super::super::keys::{Chord, Command, Family, KEYS, Unit, rows};
use super::{Step, field, open, run};

/// Every row of the key table (`keys::KEYS`), on every host family that binds it: the keystroke, pressed in a
/// multi-line field holding "ab cd\nef gh" with the caret after its "e" (offset 7) and "X" on the clipboard, does
/// what its command means. Expected results are per command (Flutter's intents), so the one binding table gives one
/// row per binding per family.
#[gpui::test]
fn every_binding_on_every_family(cx: &mut TestAppContext) {
    const TEXT: &str = "ab cd\nef gh";
    // Unit → where it reaches back and forward from offset 7.
    let reach = |unit: Unit| match unit {
        Unit::Character | Unit::Word => (6, 8),
        Unit::LineBreak | Unit::Paragraph | Unit::ParagraphOrBreak => (6, 11),
        // Up keeps the column (offset 1); down from the last line is the end (Flutter's vertical run).
        Unit::Line => (1, 11),
        // A page is the field's two rows: a page up from the second row passes the first, so the start.
        Unit::Page | Unit::Document => (0, 11),
    };
    let pick = |unit, forward: bool| {
        let (back, ahead) = reach(unit);
        if forward { ahead } else { back }
    };
    // Command → (text, selection) after it.
    let expected = |command: Command| -> (String, (usize, usize)) {
        let collapsed = |offset| (TEXT.to_string(), (offset, offset));
        let text = |text: &str, offset| (text.to_string(), (offset, offset));
        match command {
            Command::Move { unit, forward } => collapsed(pick(unit, forward)),
            Command::Extend { unit, forward }
            | Command::ExtendToCaret { unit, forward }
            | Command::Expand { unit, forward } => (TEXT.to_string(), (7, pick(unit, forward))),
            Command::Delete {
                unit,
                forward: false,
            } => {
                let to = pick(unit, false);
                (format!("{}{}", &TEXT[..to], &TEXT[7..]), (to, to))
            }
            Command::Delete {
                unit,
                forward: true,
            } => {
                let to = pick(unit, true);
                (format!("{}{}", &TEXT[..7], &TEXT[to..]), (7, 7))
            }
            Command::Scroll { .. } | Command::Cut | Command::Copy | Command::Redo => collapsed(7),
            Command::Transpose => text("ab cd\nfe gh", 8),
            Command::SelectAll => (TEXT.to_string(), (0, 11)),
            Command::Paste => text("ab cd\neXf gh", 8),
            // The app's text was one undo step (Flutter's history follows the controller).
            Command::Undo => text("", 0),
            Command::Enter(Chord::Secondary) => collapsed(7),
            Command::Enter(Chord::Plain | Chord::Shift) => text("ab cd\ne\nf gh", 8),
        }
    };
    for family in [
        Family::Apple,
        Family::Android,
        Family::Linux,
        Family::Windows,
    ] {
        for (hosts, keys, command) in KEYS {
            if !hosts.contains(&family) {
                continue;
            }
            let (form, ref mut cx) = open(cx, |field| {
                field.multi_line(1, None, Some(Chord::Secondary))
            });
            cx.update(|_, cx| {
                cx.clear_key_bindings();
                super::super::keys::bind(family, cx);
            });
            run(&form, cx, &[Step::Set(TEXT)]);
            let field = field(&form, cx);
            cx.update(|window, cx| {
                field.update(cx, |field, cx| {
                    field.set_selection(Selection::collapsed(7), window, cx)
                })
            });
            cx.update(|_, cx| {
                let item = gpui::ClipboardItem::new_string("X".into());
                cx.write_clipboard(gpui::ClipboardKind::Standard, item)
            });
            cx.run_until_parked();
            cx.simulate_keystrokes(keys);
            let found = field.read_with(cx, |field, _| (field.content.clone(), field.selection));
            let (text, (base, extent)) = expected(*command);
            assert_eq!(
                found,
                (text, Selection { base, extent }),
                "{family:?} {keys} ({command:?})"
            );
        }
    }
}

/// Each host family binds the keys its users expect (the owner's list, 2026-12-02): one row per key.
#[test]
fn families_bind_the_native_keys() {
    let binds = |family, keys: &str| {
        rows(family)
            .find(|(bound, _)| *bound == keys)
            .map(|(_, command)| command)
    };
    let delete = |unit, forward| Command::Delete { unit, forward };
    let line_start = Command::Move {
        unit: Unit::LineBreak,
        forward: false,
    };
    let table: Vec<(Family, &str, Option<Command>)> = vec![
        (
            Family::Apple,
            "cmd-backspace",
            Some(delete(Unit::LineBreak, false)),
        ),
        (
            Family::Apple,
            "alt-backspace",
            Some(delete(Unit::Word, false)),
        ),
        (Family::Apple, "alt-delete", Some(delete(Unit::Word, true))),
        (
            Family::Apple,
            "cmd-delete",
            Some(delete(Unit::LineBreak, true)),
        ),
        (Family::Apple, "cmd-a", Some(Command::SelectAll)),
        (Family::Apple, "cmd-shift-z", Some(Command::Redo)),
        (Family::Apple, "ctrl-a", Some(line_start)),
        (Family::Apple, "cmd-left", Some(line_start)),
        (
            Family::Apple,
            "ctrl-k",
            Some(delete(Unit::ParagraphOrBreak, true)),
        ),
        (
            Family::Apple,
            "ctrl-h",
            Some(delete(Unit::Character, false)),
        ),
        (Family::Apple, "ctrl-d", Some(delete(Unit::Character, true))),
        (Family::Apple, "ctrl-t", Some(Command::Transpose)),
        (Family::Apple, "ctrl-c", None),
        (
            Family::Windows,
            "ctrl-backspace",
            Some(delete(Unit::Word, false)),
        ),
        (
            Family::Windows,
            "ctrl-delete",
            Some(delete(Unit::Word, true)),
        ),
        (Family::Windows, "ctrl-y", Some(Command::Redo)),
        (Family::Windows, "shift-delete", Some(Command::Cut)),
        (Family::Windows, "shift-insert", Some(Command::Paste)),
        (Family::Windows, "ctrl-insert", Some(Command::Copy)),
        (Family::Windows, "home", Some(line_start)),
        (Family::Windows, "cmd-c", None),
        (Family::Linux, "ctrl-shift-z", Some(Command::Redo)),
        (Family::Linux, "ctrl-y", Some(Command::Redo)),
        (Family::Android, "ctrl-a", Some(Command::SelectAll)),
        (Family::Android, "ctrl-y", None),
    ];
    for (family, keys, command) in table {
        assert_eq!(binds(family, keys), command, "{family:?} {keys}");
    }
}

/// The host OS picks the family: a browser on a Mac follows the Mac (Flutter's web `defaultTargetPlatform`).
#[test]
fn hosts_pick_their_family() {
    use gpui::OperatingSystem;
    let rows = [
        (OperatingSystem::Mac, Family::Apple),
        (OperatingSystem::Ios, Family::Apple),
        (OperatingSystem::Android, Family::Android),
        (OperatingSystem::Windows, Family::Windows),
        (OperatingSystem::Linux, Family::Linux),
        (OperatingSystem::FreeBsd, Family::Linux),
        (OperatingSystem::Unknown, Family::Linux),
    ];
    for (os, family) in rows {
        assert_eq!(Family::of(os), family, "{os:?}");
    }
}

/// A multi-line field holding `text` with the caret at `caret`, its keys bound for `family`.
fn field_at(
    cx: &mut TestAppContext,
    family: Family,
    text: &'static str,
    caret: usize,
) -> (gpui::Entity<super::TextField>, gpui::VisualTestContext) {
    let (form, mut cx) = open(cx, |field| field.multi_line(1, None, None));
    cx.update(|_, cx| {
        cx.clear_key_bindings();
        super::super::keys::bind(family, cx);
    });
    run(&form, &mut cx, &[Step::Set(text)]);
    let field = field(&form, &mut cx);
    cx.update(|window, cx| {
        field.update(cx, |field, cx| {
            field.set_selection(Selection::collapsed(caret), window, cx)
        })
    });
    cx.run_until_parked();
    (field, cx)
}

/// Paragraph keys next to a character wider than a byte (the review's panic: "café" and ctrl-k before the é), and
/// AppKit's ctrl-k at a line break: (row, family, text, caret, keys, expected text, expected (base, extent)).
#[gpui::test]
fn paragraph_keys_beside_wide_characters(cx: &mut TestAppContext) {
    type Row = (
        &'static str,
        Family,
        &'static str,
        usize,
        &'static str,
        &'static str,
        (usize, usize),
    );
    let rows: [Row; 10] = [
        (
            "mac ctrl-k before é deletes to the paragraph's end",
            Family::Apple,
            "café",
            3,
            "ctrl-k",
            "caf",
            (3, 3),
        ),
        (
            "mac alt-shift-up after é extends to the paragraph's start",
            Family::Apple,
            "café",
            5,
            "alt-shift-up",
            "café",
            (5, 0),
        ),
        (
            "linux ctrl-shift-up after é extends to the paragraph's start",
            Family::Linux,
            "café",
            5,
            "ctrl-shift-up",
            "café",
            (5, 0),
        ),
        (
            "windows ctrl-shift-up after é",
            Family::Windows,
            "x\ncafé",
            7,
            "ctrl-shift-up",
            "x\ncafé",
            (7, 2),
        ),
        (
            "android ctrl-shift-down before 日 extends to the paragraph's end",
            Family::Android,
            "日本\n語",
            0,
            "ctrl-shift-down",
            "日本\n語",
            (0, 6),
        ),
        (
            "linux ctrl-shift-up at a paragraph's start, before an emoji, goes to the one before",
            Family::Linux,
            "a\n👍🏽",
            2,
            "ctrl-shift-up",
            "a\n👍🏽",
            (2, 0),
        ),
        (
            "linux ctrl-shift-down before a line break after 語 goes on to the next paragraph's end",
            Family::Linux,
            "語\nאב",
            3,
            "ctrl-shift-down",
            "語\nאב",
            (3, 8),
        ),
        (
            "mac ctrl-k at a line break deletes only it (NSTextView's deleteToEndOfParagraph:)",
            Family::Apple,
            "ab\ncd",
            2,
            "ctrl-k",
            "abcd",
            (2, 2),
        ),
        (
            "mac ctrl-k mid-paragraph stops before its line break",
            Family::Apple,
            "ab\ncd",
            1,
            "ctrl-k",
            "a\ncd",
            (1, 1),
        ),
        (
            "mac ctrl-k at the text's end deletes nothing",
            Family::Apple,
            "ab\né",
            5,
            "ctrl-k",
            "ab\né",
            (5, 5),
        ),
    ];
    for (name, family, text, caret, keys, expected, (base, extent)) in rows {
        let (field, ref mut cx) = field_at(cx, family, text, caret);
        cx.simulate_keystrokes(keys);
        let found = field.read_with(cx, |field, _| (field.content.clone(), field.selection));
        assert_eq!(
            found,
            (expected.to_string(), Selection { base, extent }),
            "{name}"
        );
    }
}

/// Every unit, both ways, from every grapheme boundary of text in several scripts (and with the text obscured):
/// moving, extending and deleting never panic and always land on a grapheme boundary. (row = script, unit; CRLF is
/// stored as `\n`, so its row checks the normalized text.)
#[gpui::test]
fn units_keep_grapheme_boundaries_in_every_script(cx: &mut TestAppContext) {
    use unicode_segmentation::UnicodeSegmentation as _;
    let scripts = [
        ("ASCII", "ab cd\nef gh"),
        ("accented", "café naïve\nde\u{301}ja\u{300} é"),
        ("emoji", "👨‍👩‍👧 👍🏽 x\n🇫🇷é"),
        ("CJK", "日本語 中文\n漢字です"),
        ("RTL", "שלום עולם\nمرحبا بك"),
        ("CRLF", "ab\r\ncd\r\né"),
    ];
    let units = [
        Unit::Character,
        Unit::Word,
        Unit::LineBreak,
        Unit::Paragraph,
        Unit::ParagraphOrBreak,
        Unit::Line,
        Unit::Page,
        Unit::Document,
    ];
    let commands = |unit, forward| {
        [
            Command::Move { unit, forward },
            Command::Extend { unit, forward },
            Command::ExtendToCaret { unit, forward },
            Command::Expand { unit, forward },
            Command::Delete { unit, forward },
        ]
    };
    for (script, text) in scripts {
        for secure in [false, true] {
            let (field, ref mut cx) = field_at(cx, Family::Linux, text, 0);
            cx.update(|window, cx| {
                field.update(cx, |field, cx| field.set_secure(secure, window, cx))
            });
            cx.run_until_parked();
            let stored = field.read_with(cx, |field, _| field.content.clone());
            let carets: Vec<usize> = stored
                .grapheme_indices(true)
                .map(|(index, _)| index)
                .chain([stored.len()])
                .collect();
            for unit in units {
                for forward in [false, true] {
                    for command in commands(unit, forward) {
                        for &caret in &carets {
                            let (content, selection) = cx.update(|window, cx| {
                                field.update(cx, |field, cx| {
                                    field.selection = Selection::collapsed(caret);
                                    field.command(command, window, cx);
                                    (field.content.clone(), field.selection)
                                })
                            });
                            // A delete's range, in the text before it: from the caret it leaves, as long as what
                            // went. (What is left may join clusters: a combining mark after the gap.)
                            let removed = stored.len() - content.len();
                            let ends = match removed {
                                0 => [selection.base, selection.extent],
                                _ => [selection.extent, selection.extent + removed],
                            };
                            assert!(
                                ends.iter().all(|end| carets.contains(end)),
                                "{script} {unit:?} (secure {secure}): {command:?} from {caret} gave \
                                 {selection:?} in {content:?}"
                            );
                            if removed > 0 {
                                // Back to the text, drawn again: the next command reads its layout.
                                cx.update(|window, cx| {
                                    field.update(cx, |field, _| field.content = stored.clone());
                                    window.refresh();
                                });
                                cx.run_until_parked();
                            }
                        }
                    }
                }
            }
        }
    }
}
