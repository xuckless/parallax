//! GPUI's prompt as an Android alert (Java's `DialogModule`, ported from React Native): which answer goes on which
//! of Android's three buttons, or into a list, and which answer a tap or a dismissal means (docs/android-dialogs.md).

use gpui::PromptButton;

/// Android's dialog buttons, by their `DialogInterface.BUTTON_*` code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    Positive = -1,
    Negative = -2,
    Neutral = -3,
}

/// The order GPUI's answers fill the buttons: the first answer is the default (the right-most button on macOS, the
/// positive one here). A Cancel answer takes the negative button first, Android's place for it. Up to three answers
/// fit; more become a list (React Native's `items`).
const FILL_ORDER: [Slot; 3] = [Slot::Positive, Slot::Negative, Slot::Neutral];

/// `slot`'s place in [`FILL_ORDER`]: where [`Layout::Buttons`] keeps its answer. Reorder both together (the
/// `slot_index_table` test ties them).
fn slot_index(slot: Slot) -> usize {
    match slot {
        Slot::Positive => 0,
        Slot::Negative => 1,
        Slot::Neutral => 2,
    }
}

/// How the alert shows its answers.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Layout {
    /// The answer index on each button, in [`FILL_ORDER`]'s order.
    Buttons([Option<usize>; 3]),
    /// Every answer as a list item, in order (Android then hides the message, so `detail` is not shown); how many.
    List(usize),
}

/// An alert for one prompt.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Alert {
    pub(crate) layout: Layout,
    /// The first Cancel answer: what back or a tap outside picks. With none the alert cannot be dismissed.
    pub(crate) cancel: Option<usize>,
}

/// What Java's `nativeDialogResult` reports: React Native's `(action, which)` callback arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// `buttonClicked`: a button's `BUTTON_*` code, or a list item's index.
    Clicked(i32),
    /// `dismissed`: back, a tap outside, or the Activity going.
    Dismissed,
}

impl Outcome {
    /// Java's action string and `which`; `None` for an action `DialogModule` never sends.
    pub(crate) fn from_java(action: &str, which: i32) -> Option<Self> {
        match action {
            "buttonClicked" => Some(Self::Clicked(which)),
            "dismissed" => Some(Self::Dismissed),
            _ => None,
        }
    }
}

impl Alert {
    /// The alert for `answers`; `None` for no answers (GPUI then draws its own prompt).
    pub(crate) fn new(answers: &[PromptButton]) -> Option<Self> {
        if answers.is_empty() {
            return None;
        }
        let cancel = answers.iter().position(PromptButton::is_cancel);
        if answers.len() > FILL_ORDER.len() {
            return Some(Self {
                layout: Layout::List(answers.len()),
                cancel,
            });
        }
        let mut buttons = [None; 3];
        if let Some(cancel) = cancel {
            buttons[slot_index(Slot::Negative)] = Some(cancel);
        }
        for index in (0..answers.len()).filter(|&index| Some(index) != cancel) {
            if let Some(free) = buttons.iter_mut().find(|slot| slot.is_none()) {
                *free = Some(index);
            }
        }
        Some(Self {
            layout: Layout::Buttons(buttons),
            cancel,
        })
    }

    /// The answer on `slot`'s button, if it shows one.
    pub(crate) fn button(&self, slot: Slot) -> Option<usize> {
        match &self.layout {
            Layout::Buttons(buttons) => buttons[slot_index(slot)],
            Layout::List(_) => None,
        }
    }

    /// The answer `outcome` picked; `None` when it picked none (dismissed with no Cancel answer, or a code this alert
    /// does not show).
    pub(crate) fn answer(&self, outcome: Outcome) -> Option<usize> {
        match (outcome, &self.layout) {
            (Outcome::Dismissed, _) => self.cancel,
            (Outcome::Clicked(which), Layout::Buttons(_)) => FILL_ORDER
                .into_iter()
                .find(|&slot| slot as i32 == which)
                .and_then(|slot| self.button(slot)),
            (Outcome::Clicked(which), Layout::List(count)) => {
                usize::try_from(which).ok().filter(|index| index < count)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(label: &'static str) -> PromptButton {
        PromptButton::ok(label)
    }
    fn cancel(label: &'static str) -> PromptButton {
        PromptButton::cancel(label)
    }
    fn other(label: &'static str) -> PromptButton {
        PromptButton::new(label)
    }

    #[test]
    fn layout_table() {
        // (row name, answers, buttons [positive, negative, neutral] or None for a list, cancel)
        let rows = [
            (
                "one answer: positive",
                vec![ok("OK")],
                Some([Some(0), None, None]),
                None,
            ),
            (
                "Ok, Cancel: Cancel on negative",
                vec![ok("OK"), cancel("Cancel")],
                Some([Some(0), Some(1), None]),
                Some(1),
            ),
            (
                "Cancel first: still negative, the next answer positive",
                vec![cancel("Cancel"), ok("OK")],
                Some([Some(1), Some(0), None]),
                Some(0),
            ),
            (
                "Save, Don't Save, Cancel: Don't Save neutral",
                vec![ok("Save"), other("Don't Save"), cancel("Cancel")],
                Some([Some(0), Some(2), Some(1)]),
                Some(2),
            ),
            (
                "three without Cancel: in fill order, not dismissable",
                vec![other("A"), other("B"), other("C")],
                Some([Some(0), Some(1), Some(2)]),
                None,
            ),
            (
                "Cancel alone: negative",
                vec![cancel("Close")],
                Some([None, Some(0), None]),
                Some(0),
            ),
            (
                "four answers: a list, Cancel still dismisses",
                vec![other("A"), other("B"), cancel("Cancel"), other("D")],
                None,
                Some(2),
            ),
        ];
        for (name, answers, buttons, cancel) in rows {
            let layout = buttons.map_or(Layout::List(answers.len()), Layout::Buttons);
            assert_eq!(
                Alert::new(&answers),
                Some(Alert { layout, cancel }),
                "{name}"
            );
        }
        assert_eq!(Alert::new(&[]), None, "no answers: GPUI draws its own");
    }

    #[test]
    fn slot_index_table() {
        // (slot, its place in FILL_ORDER)
        let rows = [(Slot::Positive, 0), (Slot::Negative, 1), (Slot::Neutral, 2)];
        for (slot, index) in rows {
            assert_eq!(slot_index(slot), index, "{slot:?}");
            assert_eq!(FILL_ORDER[index], slot, "FILL_ORDER[{index}] is {slot:?}");
        }
    }

    #[test]
    fn answer_table() {
        let buttons = Alert::new(&[ok("Save"), other("Don't Save"), cancel("Cancel")]);
        let no_cancel = Alert::new(&[ok("OK")]);
        let list = Alert::new(&[other("A"), other("B"), other("C"), other("D")]);
        // (row name, alert, Java's action and which, the answer GPUI gets)
        let rows = [
            ("positive", &buttons, ("buttonClicked", -1), Some(0)),
            ("negative", &buttons, ("buttonClicked", -2), Some(2)),
            ("neutral", &buttons, ("buttonClicked", -3), Some(1)),
            ("dismissed: Cancel", &buttons, ("dismissed", 0), Some(2)),
            (
                "dismissed, no Cancel: none",
                &no_cancel,
                ("dismissed", 0),
                None,
            ),
            (
                "a button it lacks: none",
                &no_cancel,
                ("buttonClicked", -3),
                None,
            ),
            ("list item", &list, ("buttonClicked", 3), Some(3)),
            (
                "list item out of range: none",
                &list,
                ("buttonClicked", 4),
                None,
            ),
            (
                "list, button code: none",
                &list,
                ("buttonClicked", -1),
                None,
            ),
        ];
        for (name, alert, (action, which), answer) in rows {
            let alert = alert.as_ref().expect("every row's alert has answers");
            let outcome = Outcome::from_java(action, which).expect("a DialogModule action");
            assert_eq!(alert.answer(outcome), answer, "{name}");
        }
        assert_eq!(Outcome::from_java("other", 0), None, "unknown action");
    }
}
