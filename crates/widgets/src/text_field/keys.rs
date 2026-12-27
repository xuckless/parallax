// Ported from flutter/flutter packages/flutter/lib/src/widgets/default_text_editing_shortcuts.dart
// (`DefaultTextEditingShortcuts`: `_commonShortcuts`, `_clipboardShortcuts`, `_androidShortcuts`, `_linuxShortcuts`,
// `_macShortcuts`, `_iOSShortcuts`, `_windowsShortcuts`, and `intentForMacOSSelector` for the Cocoa ones) @ 3.50.1
// (ae9b586f34). Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Dropped: Linux's numpad rows (GPUI names no numpad keys), the web's and macOS's "disabling" maps (Flutter hands
// those keys to the browser's or AppKit's own text editing; Parallax edits itself), Space and Enter's
// `DoNothingAndStopPropagation` (the field handles both), `continuesAtWrap` (Home/End on Android and Windows go to the
// visual line's edge like Linux's). Added: macOS's standard key bindings Flutter receives as selectors
// (`deleteBackward:` ctrl-h, `deleteForward:` ctrl-d, `deleteToEndOfParagraph:` ctrl-k, from AppKit's
// StandardKeyBinding.dict), gpui-kit's ctrl-y redo on Windows and Linux (gpui-base input/base/state.rs), and the
// Enter chords a multi-line field submits with.

//! The field's keys: one table of (which hosts, keystroke, command), Flutter's per-platform shortcuts. The host is
//! the OS whose conventions the app follows (`App::platform_info`): a browser on a Mac takes the Mac's keys, as
//! Flutter's web does (`defaultTargetPlatform`). To bind another key: a row.

use gpui::{Action, App, KeyBinding, OperatingSystem};

/// The key context a field's element sets.
pub(super) const CONTEXT: &str = "TextField";

/// The keyboard conventions a host follows: Flutter's `TargetPlatform` rows (iOS takes macOS's: `_iOSShortcuts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Apple,
    Android,
    Linux,
    Windows,
}

impl Family {
    /// Host OS → family. To add an OS: an arm.
    pub fn of(os: OperatingSystem) -> Self {
        match os {
            OperatingSystem::Mac | OperatingSystem::Ios => Family::Apple,
            OperatingSystem::Android => Family::Android,
            OperatingSystem::Windows => Family::Windows,
            OperatingSystem::Linux
            | OperatingSystem::FreeBsd
            | OperatingSystem::Illumos
            | OperatingSystem::Unknown => Family::Linux,
        }
    }
}

/// How far a command reaches from the caret: Flutter's intents' units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unit {
    /// A grapheme cluster (`ByCharacter`).
    Character,
    /// The next word's edge, past spaces (`ToNextWordBoundary`).
    Word,
    /// The visual line's start or end (`ToLineBreak`).
    LineBreak,
    /// The paragraph's start or end: up to a hard line break, on to the next paragraph's from its edge
    /// (`ToNextParagraphBoundary`).
    Paragraph,
    /// The paragraph's start or end, or just its line break when already there (AppKit's
    /// `deleteToEndOfParagraph:`, which stops at the break rather than passing it).
    ParagraphOrBreak,
    /// The line above or below, keeping the column (`VerticallyToAdjacentLine`).
    Line,
    /// A viewport above or below (`VerticallyToAdjacentPage`).
    Page,
    /// The text's start or end (`ToDocumentBoundary`).
    Document,
}

/// Which Enter chord was pressed: a single-line field submits on each; a multi-line one submits on the chord it was
/// given and inserts a line break on the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chord {
    /// Enter alone.
    Plain,
    /// Shift-Enter.
    Shift,
    /// Cmd on Apple hosts, Ctrl elsewhere.
    Secondary,
}

/// What a key does to a field: one Flutter intent each. Public so an app's Edit menu dispatches the field's own
/// `Cut`, `Copy`, `Paste`, `Undo`, `Redo` and `SelectAll` (`MenuItem::os_action`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Action)]
#[action(namespace = text_field, no_json)]
#[non_exhaustive]
pub enum Command {
    /// `ExtendSelection…Intent(collapseSelection: true)`: the caret moves (a selection collapses toward the move).
    Move {
        /// How far.
        unit: Unit,
        /// Toward the text's end.
        forward: bool,
    },
    /// `ExtendSelection…Intent(collapseSelection: false)`: the selection's moving end goes.
    Extend {
        /// How far.
        unit: Unit,
        /// Toward the text's end.
        forward: bool,
    },
    /// `…OrCaretLocationIntent` (Apple's Option-Shift): extends, stopping at the base rather than crossing it.
    ExtendToCaret {
        /// How far.
        unit: Unit,
        /// Toward the text's end.
        forward: bool,
    },
    /// `ExpandSelection…Intent` (Apple's Cmd-Shift): the end in that direction moves, the other stays.
    Expand {
        /// How far.
        unit: Unit,
        /// Toward the text's end.
        forward: bool,
    },
    /// `Delete…Intent`: the selection, or from the caret to the unit's edge.
    Delete {
        /// How far.
        unit: Unit,
        /// Toward the text's end.
        forward: bool,
    },
    /// `ScrollToDocumentBoundaryIntent` / `ScrollIntent` (Apple's Home, End, Page Up, Page Down): the view scrolls,
    /// the caret stays.
    Scroll {
        /// How far.
        unit: Unit,
        /// Toward the text's end.
        forward: bool,
    },
    /// `TransposeCharactersIntent`.
    Transpose,
    /// `SelectAllTextIntent`.
    SelectAll,
    /// `CopySelectionTextIntent.cut`.
    Cut,
    /// `CopySelectionTextIntent.copy`.
    Copy,
    /// `PasteTextIntent`.
    Paste,
    /// `UndoTextIntent`.
    Undo,
    /// `RedoTextIntent`.
    Redo,
    /// An Enter chord: submit or a line break.
    Enter(Chord),
}

use Command::{Delete, Enter, Expand, Extend, ExtendToCaret, Move, Scroll};
use Family::{Android, Apple, Linux, Windows};
use Unit::{Character, Document, Line, LineBreak, Page, Paragraph, ParagraphOrBreak, Word};

const ALL: &[Family] = &[Apple, Android, Linux, Windows];
/// Flutter's `_commonShortcuts` and `_clipboardShortcuts` hosts.
const PC: &[Family] = &[Android, Linux, Windows];
const APPLE: &[Family] = &[Apple];

macro_rules! cmd {
    ($variant:ident, $unit:ident, $forward:expr) => {
        $variant {
            unit: $unit,
            forward: $forward,
        }
    };
}

/// (hosts, keystroke, command): every key a field binds. Flutter's maps in its order; the hosts column is which of
/// its maps holds the row.
pub(super) const KEYS: &[(&[Family], &str, Command)] = &[
    // _commonShortcuts (Android, Linux, Windows); Shift does not change a delete.
    (PC, "backspace", cmd!(Delete, Character, false)),
    (PC, "shift-backspace", cmd!(Delete, Character, false)),
    (PC, "ctrl-backspace", cmd!(Delete, Word, false)),
    (PC, "ctrl-shift-backspace", cmd!(Delete, Word, false)),
    (PC, "alt-backspace", cmd!(Delete, LineBreak, false)),
    (PC, "alt-shift-backspace", cmd!(Delete, LineBreak, false)),
    (PC, "ctrl-delete", cmd!(Delete, Word, true)),
    (PC, "ctrl-shift-delete", cmd!(Delete, Word, true)),
    (PC, "alt-delete", cmd!(Delete, LineBreak, true)),
    (PC, "alt-shift-delete", cmd!(Delete, LineBreak, true)),
    (PC, "delete", cmd!(Delete, Character, true)),
    (ALL, "left", cmd!(Move, Character, false)),
    (ALL, "right", cmd!(Move, Character, true)),
    (ALL, "up", cmd!(Move, Line, false)),
    (ALL, "down", cmd!(Move, Line, true)),
    (ALL, "shift-left", cmd!(Extend, Character, false)),
    (ALL, "shift-right", cmd!(Extend, Character, true)),
    (ALL, "shift-up", cmd!(Extend, Line, false)),
    (ALL, "shift-down", cmd!(Extend, Line, true)),
    (PC, "alt-left", cmd!(Move, LineBreak, false)),
    (PC, "alt-right", cmd!(Move, LineBreak, true)),
    (PC, "alt-up", cmd!(Move, Document, false)),
    (PC, "alt-down", cmd!(Move, Document, true)),
    (PC, "alt-shift-left", cmd!(Extend, LineBreak, false)),
    (PC, "alt-shift-right", cmd!(Extend, LineBreak, true)),
    (PC, "alt-shift-up", cmd!(Extend, Document, false)),
    (PC, "alt-shift-down", cmd!(Extend, Document, true)),
    (PC, "ctrl-left", cmd!(Move, Word, false)),
    (PC, "ctrl-right", cmd!(Move, Word, true)),
    (PC, "ctrl-shift-left", cmd!(Extend, Word, false)),
    (PC, "ctrl-shift-right", cmd!(Extend, Word, true)),
    (PC, "ctrl-shift-up", cmd!(Extend, Paragraph, false)),
    (PC, "ctrl-shift-down", cmd!(Extend, Paragraph, true)),
    (PC, "pageup", cmd!(Move, Page, false)),
    (PC, "pagedown", cmd!(Move, Page, true)),
    (ALL, "shift-pageup", cmd!(Extend, Page, false)),
    (ALL, "shift-pagedown", cmd!(Extend, Page, true)),
    // _clipboardShortcuts.
    (PC, "ctrl-x", Command::Cut),
    (PC, "ctrl-c", Command::Copy),
    (PC, "ctrl-v", Command::Paste),
    (PC, "shift-delete", Command::Cut),
    (PC, "ctrl-insert", Command::Copy),
    (PC, "shift-insert", Command::Paste),
    (PC, "ctrl-a", Command::SelectAll),
    (PC, "ctrl-z", Command::Undo),
    (PC, "ctrl-shift-z", Command::Redo),
    // gpui-base's redo on Windows and Linux (Windows' own convention).
    (&[Linux, Windows], "ctrl-y", Command::Redo),
    // _androidShortcuts, _linuxShortcuts, _windowsShortcuts: Home and End.
    (PC, "home", cmd!(Move, LineBreak, false)),
    (PC, "end", cmd!(Move, LineBreak, true)),
    (PC, "shift-home", cmd!(Extend, LineBreak, false)),
    (PC, "shift-end", cmd!(Extend, LineBreak, true)),
    (PC, "ctrl-home", cmd!(Move, Document, false)),
    (PC, "ctrl-end", cmd!(Move, Document, true)),
    (PC, "ctrl-shift-home", cmd!(Extend, Document, false)),
    (PC, "ctrl-shift-end", cmd!(Extend, Document, true)),
    // _macShortcuts (and _iOSShortcuts): deletes; Shift does not change one.
    (APPLE, "backspace", cmd!(Delete, Character, false)),
    (APPLE, "shift-backspace", cmd!(Delete, Character, false)),
    (APPLE, "alt-backspace", cmd!(Delete, Word, false)),
    (APPLE, "alt-shift-backspace", cmd!(Delete, Word, false)),
    (APPLE, "cmd-backspace", cmd!(Delete, LineBreak, false)),
    (APPLE, "cmd-shift-backspace", cmd!(Delete, LineBreak, false)),
    (APPLE, "delete", cmd!(Delete, Character, true)),
    (APPLE, "shift-delete", cmd!(Delete, Character, true)),
    (APPLE, "alt-delete", cmd!(Delete, Word, true)),
    (APPLE, "alt-shift-delete", cmd!(Delete, Word, true)),
    (APPLE, "cmd-delete", cmd!(Delete, LineBreak, true)),
    (APPLE, "cmd-shift-delete", cmd!(Delete, LineBreak, true)),
    // Moves.
    (APPLE, "alt-left", cmd!(Move, Word, false)),
    (APPLE, "alt-right", cmd!(Move, Word, true)),
    (APPLE, "alt-up", cmd!(Move, LineBreak, false)),
    (APPLE, "alt-down", cmd!(Move, LineBreak, true)),
    (APPLE, "alt-shift-left", cmd!(ExtendToCaret, Word, false)),
    (APPLE, "alt-shift-right", cmd!(ExtendToCaret, Word, true)),
    (APPLE, "alt-shift-up", cmd!(ExtendToCaret, Paragraph, false)),
    (
        APPLE,
        "alt-shift-down",
        cmd!(ExtendToCaret, Paragraph, true),
    ),
    (APPLE, "cmd-left", cmd!(Move, LineBreak, false)),
    (APPLE, "cmd-right", cmd!(Move, LineBreak, true)),
    (APPLE, "cmd-up", cmd!(Move, Document, false)),
    (APPLE, "cmd-down", cmd!(Move, Document, true)),
    (APPLE, "cmd-shift-left", cmd!(Expand, LineBreak, false)),
    (APPLE, "cmd-shift-right", cmd!(Expand, LineBreak, true)),
    (APPLE, "cmd-shift-up", cmd!(Expand, Document, false)),
    (APPLE, "cmd-shift-down", cmd!(Expand, Document, true)),
    (APPLE, "ctrl-t", Command::Transpose),
    (APPLE, "home", cmd!(Scroll, Document, false)),
    (APPLE, "end", cmd!(Scroll, Document, true)),
    (APPLE, "shift-home", cmd!(Expand, Document, false)),
    (APPLE, "shift-end", cmd!(Expand, Document, true)),
    (APPLE, "pageup", cmd!(Scroll, Page, false)),
    (APPLE, "pagedown", cmd!(Scroll, Page, true)),
    // Clipboard and history.
    (APPLE, "cmd-x", Command::Cut),
    (APPLE, "cmd-c", Command::Copy),
    (APPLE, "cmd-v", Command::Paste),
    (APPLE, "cmd-a", Command::SelectAll),
    (APPLE, "cmd-z", Command::Undo),
    (APPLE, "cmd-shift-z", Command::Redo),
    // Emacs keys every Cocoa text view takes (Flutter's ctrl rows, then AppKit's selectors it maps).
    (APPLE, "ctrl-e", cmd!(Move, LineBreak, true)),
    (APPLE, "ctrl-a", cmd!(Move, LineBreak, false)),
    (APPLE, "ctrl-f", cmd!(Move, Character, true)),
    (APPLE, "ctrl-b", cmd!(Move, Character, false)),
    (APPLE, "ctrl-n", cmd!(Move, Line, true)),
    (APPLE, "ctrl-p", cmd!(Move, Line, false)),
    (APPLE, "ctrl-h", cmd!(Delete, Character, false)),
    (APPLE, "ctrl-d", cmd!(Delete, Character, true)),
    (APPLE, "ctrl-k", cmd!(Delete, ParagraphOrBreak, true)),
    // Enter: a multi-line field's line break or submit.
    (ALL, "enter", Enter(Chord::Plain)),
    (ALL, "shift-enter", Enter(Chord::Shift)),
    (APPLE, "cmd-enter", Enter(Chord::Secondary)),
    (PC, "ctrl-enter", Enter(Chord::Secondary)),
];

/// The rows `family` binds.
pub(super) fn rows(family: Family) -> impl Iterator<Item = (&'static str, Command)> {
    KEYS.iter()
        .filter(move |(hosts, ..)| hosts.contains(&family))
        .map(|(_, keys, command)| (*keys, *command))
}

/// Binds `family`'s rows in the field's context.
pub(super) fn bind(family: Family, cx: &mut App) {
    cx.bind_keys(rows(family).map(|(keys, command)| KeyBinding::new(keys, command, Some(CONTEXT))));
}
