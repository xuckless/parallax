// Ported from flutter/flutter packages/flutter/lib/src/widgets/undo_history.dart (`_UndoStack`, `_throttle`,
// `UndoHistoryState.undo/redo/_push`) and editable_text.dart (`shouldChangeUndoStack`, `undoStackModifier`) @ 3.50.1
// (ae9b586f34). Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Dropped: the widget, its controller and listenable plumbing, `UndoManager` (iOS's system undo client), the
// `Timer`: the throttle is the time its window opened, read on the next change or undo (same pushes, no task).

//! The field's undo history, Flutter's `UndoHistory`: a list of values and an index. A change is pushed at most once
//! per 500 ms (the latest value when the window closes); composing text is not history except on Android, where
//! Gboard composes whole words; undo during an open window drops the pending value and restores the current one.

use std::time::Duration;

use parallax_ext::text_formatter::TextEditingValue;
use web_time::Instant;

/// `_kThrottleDuration`: "chosen as a best fit for the behavior of Mac, Linux, and Windows undo/redo state save
/// durations".
const THROTTLE: Duration = Duration::from_millis(500);

/// Whether composing text goes into the history: Flutter's `shouldChangeUndoStack` per platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Composing {
    /// iOS, macOS, Linux, Windows: a change while composing is not pushed.
    Skipped,
    /// Android: pushed, its composing range dropped (`undoStackModifier`), so undo never restarts the IME.
    Kept,
}

/// A change waiting for its throttle window to close (`_throttle`'s timer and argument).
#[derive(Debug, Clone, PartialEq)]
struct Pending {
    value: TextEditingValue,
    opened: Instant,
}

#[derive(Debug, Clone)]
pub(super) struct UndoHistory {
    /// `_UndoStack._list`; `index` is `_index` (the list is never empty: it starts with the field's first value).
    list: Vec<TextEditingValue>,
    index: usize,
    pending: Option<Pending>,
    /// `_lastValue`: the value last pushed or applied, so the same value is never pushed twice.
    last: TextEditingValue,
    composing: Composing,
}

impl UndoHistory {
    /// A history holding `value` (Flutter pushes the first value at once: there is nothing to throttle against).
    pub(super) fn new(value: TextEditingValue, composing: Composing) -> Self {
        Self {
            list: vec![value.clone()],
            index: 0,
            pending: None,
            last: value,
            composing,
        }
    }

    /// `_push`: the field's value changed to `value` at `now`.
    pub(super) fn push(&mut self, value: &TextEditingValue, now: Instant) {
        if *value == self.last {
            return;
        }
        // shouldChangeUndoStack.
        let composing = value.composing.as_ref().is_some_and(|range| !range.is_empty());
        if composing && self.composing == Composing::Skipped {
            return;
        }
        if value.text == self.last.text && value.composing == self.last.composing {
            return;
        }
        let value = match self.composing {
            Composing::Kept => TextEditingValue {
                composing: None,
                ..value.clone()
            },
            Composing::Skipped => value.clone(),
        };
        if value == self.last {
            return;
        }
        self.last = value.clone();
        self.flush(now);
        match &mut self.pending {
            // `_throttle`: inside the window, the latest value replaces the argument.
            Some(pending) => pending.value = value,
            None => self.pending = Some(Pending { value, opened: now }),
        }
    }

    /// `undo`: the value to show, or `None` when there is nothing to undo.
    pub(super) fn undo(&mut self, now: Instant) -> Option<TextEditingValue> {
        self.flush(now);
        let value = match self.pending.take() {
            // "Cancel ongoing push, if any": back to the current value.
            Some(_) => self.list[self.index].clone(),
            None if self.index > 0 => {
                self.index -= 1;
                self.list[self.index].clone()
            }
            None => return None,
        };
        self.applied(value)
    }

    /// `redo`: the value to show, or `None` when there is nothing to redo.
    pub(super) fn redo(&mut self, now: Instant) -> Option<TextEditingValue> {
        self.flush(now);
        if self.pending.is_some() || self.index + 1 >= self.list.len() {
            return None;
        }
        self.index += 1;
        self.applied(self.list[self.index].clone())
    }

    /// `_update`: a value the history applies is not pushed again.
    fn applied(&mut self, value: TextEditingValue) -> Option<TextEditingValue> {
        (value != self.last).then(|| {
            self.last = value.clone();
            value
        })
    }

    /// The throttle's timer firing: a window opened `THROTTLE` ago pushes its latest value (`_UndoStack.push`).
    fn flush(&mut self, now: Instant) {
        let Some(pending) = self.pending.take_if(|pending| now - pending.opened >= THROTTLE) else {
            return;
        };
        if pending.value == self.list[self.index] {
            return;
        }
        self.list.truncate(self.index + 1);
        self.list.push(pending.value);
        self.index = self.list.len() - 1;
    }
}

#[cfg(test)]
mod tests {
    use parallax_ext::text_selection::Selection;

    use super::*;

    fn value(text: &str) -> TextEditingValue {
        TextEditingValue {
            text: text.into(),
            selection: Selection::collapsed(text.len()),
            composing: None,
        }
    }

    fn composing(text: &str) -> TextEditingValue {
        TextEditingValue {
            composing: Some(0..text.len()),
            ..value(text)
        }
    }

    /// What happens to the history, `ms` after it started.
    #[derive(Clone)]
    enum Step {
        Push(u64, TextEditingValue),
        Undo(u64, Option<&'static str>),
        Redo(u64, Option<&'static str>),
    }

    /// One row per Flutter `undo_history_test.dart` / `editable_text_test.dart` undo case the field can meet.
    #[test]
    fn undo_history_rows() {
        use Step::{Push, Redo, Undo};
        let rows: Vec<(&str, Composing, Vec<Step>)> = vec![
            (
                "allows undo and redo to be called using the keyboard",
                Composing::Skipped,
                vec![
                    Push(0, value("1")),
                    Push(600, value("12")),
                    Undo(1200, Some("1")),
                    Undo(1200, Some("")),
                    Undo(1200, None),
                    Redo(1200, Some("1")),
                    Redo(1200, Some("12")),
                    Redo(1200, None),
                ],
            ),
            (
                "changes within the throttle window are one undo step",
                Composing::Skipped,
                vec![
                    Push(0, value("a")),
                    Push(100, value("ab")),
                    Push(200, value("abc")),
                    Undo(800, Some("")),
                ],
            ),
            (
                "undo during the throttle window restores the current value",
                Composing::Skipped,
                vec![
                    Push(0, value("a")),
                    Undo(100, Some("")),
                    Redo(100, None),
                ],
            ),
            (
                "a push after undo drops the redo branch",
                Composing::Skipped,
                vec![
                    Push(0, value("a")),
                    Push(600, value("ab")),
                    Undo(1200, Some("a")),
                    Push(1300, value("ax")),
                    Redo(2000, None),
                    Undo(2000, Some("a")),
                ],
            ),
            (
                "does not save composing changes (except Android)",
                Composing::Skipped,
                vec![
                    Push(0, composing("n")),
                    Push(100, composing("ni")),
                    Push(200, value("に")),
                    Undo(800, Some("")),
                    Undo(800, None),
                ],
            ),
            (
                "saves composing changes on Android, without the composing range",
                Composing::Kept,
                vec![
                    Push(0, composing("hel")),
                    Push(600, composing("hello")),
                    Undo(1200, Some("hel")),
                    Undo(1200, Some("")),
                ],
            ),
            (
                "a selection-only change is not a step",
                Composing::Skipped,
                vec![
                    Push(0, value("ab")),
                    Push(
                        600,
                        TextEditingValue {
                            selection: Selection::collapsed(0),
                            ..value("ab")
                        },
                    ),
                    Undo(1200, Some("")),
                ],
            ),
        ];
        for (row, composing, steps) in rows {
            let start = Instant::now();
            let at = |ms: u64| start + Duration::from_millis(ms);
            let mut history = UndoHistory::new(value(""), composing);
            for (index, step) in steps.into_iter().enumerate() {
                let (got, want) = match step {
                    Push(ms, value) => {
                        history.push(&value, at(ms));
                        continue;
                    }
                    Undo(ms, want) => (history.undo(at(ms)), want),
                    Redo(ms, want) => (history.redo(at(ms)), want),
                };
                assert_eq!(
                    got.map(|value| value.text),
                    want.map(String::from),
                    "{row}: step {index}"
                );
            }
        }
    }
}
