//! One presentation at a time: `Idle → Presenting(token) → Done / Cancelled / Failed → Idle`. Every item's call
//! begins here and its answer comes back here, from a fallback dialog's handler, a GPUI future or (Phase 9's
//! Android and iOS lanes) a JNI or Objective-C callback that carries the token.

use std::cell::RefCell;

use futures_channel::oneshot;
use parallax::gpui::{App, AsyncApp, Hsla, Task, Window, WindowId};
use parallax::widgets::jiff::civil::DateTime;

use crate::{Error, Item, MenuItemId, PickedFile, SavedFile, ShareOutcome};

/// What a presentation answered with: one variant per kind of item.
pub(crate) enum Answer {
    Index(usize),
    MenuItem(MenuItemId),
    Date(DateTime),
    Share(ShareOutcome),
    Files(Vec<PickedFile>),
    Saved(SavedFile),
    Colour(Hsla),
}

/// How a presentation ended.
pub(crate) enum Outcome {
    Done(Answer),
    /// The person dismissed it.
    Cancelled,
    Failed(Error),
}

/// Names one presentation: answers carrying an older token are stale and dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Token(u64);

impl Token {
    /// The token as the number native code carries back (iOS's Objective-C and Swift; Android's Java holds it as a
    /// `long`, android.rs casts).
    #[cfg_attr(not(any(target_os = "ios", target_os = "android")), allow(dead_code))]
    pub(crate) fn raw(self) -> u64 {
        self.0
    }

    /// A token native code carried back; a stale or made-up one finishes nothing.
    #[cfg_attr(not(any(target_os = "ios", target_os = "android")), allow(dead_code))]
    pub(crate) fn from_raw(raw: u64) -> Self {
        Self(raw)
    }
}

enum Slot {
    Idle,
    Presenting {
        token: Token,
        item: Item,
        /// The window it shows over: a presentation whose window closed is over (cancelled).
        window: WindowId,
        reply: oneshot::Sender<Outcome>,
    },
}

/// The presentation slot. Pure: `begin` and `finish` are the only transitions.
pub(crate) struct Pending {
    slot: Slot,
    next: u64,
}

impl Pending {
    const fn new() -> Self {
        Self {
            slot: Slot::Idle,
            next: 0,
        }
    }

    /// `Idle → Presenting`: a token and where its answer arrives. `Presenting` refuses with `Busy`, unless its
    /// window is no longer among `open`: that presentation ended with its window and is cancelled first.
    fn begin(
        &mut self,
        item: Item,
        window: WindowId,
        open: &[WindowId],
    ) -> Result<(Token, oneshot::Receiver<Outcome>), Error> {
        if let Slot::Presenting { token, window, .. } = self.slot
            && !open.contains(&window)
        {
            self.finish(token, Outcome::Cancelled);
        }
        match self.slot {
            Slot::Presenting { item: up, .. } => {
                log::warn!("native-ui: {item:?} refused while {up:?} is up");
                Err(Error::Busy)
            }
            Slot::Idle => {
                let token = Token(self.next);
                self.next += 1;
                let (reply, answer) = oneshot::channel();
                self.slot = Slot::Presenting {
                    token,
                    item,
                    window,
                    reply,
                };
                Ok((token, answer))
            }
        }
    }

    /// `Presenting(token) → Idle`, delivering `outcome`. A stale token (or `Idle`) changes nothing: `false`.
    fn finish(&mut self, token: Token, outcome: Outcome) -> bool {
        match std::mem::replace(&mut self.slot, Slot::Idle) {
            Slot::Presenting {
                token: current,
                reply,
                ..
            } if current == token => {
                // The caller may have dropped its task; the slot frees all the same.
                let _ = reply.send(outcome);
                true
            }
            other => {
                self.slot = other;
                false
            }
        }
    }

    #[cfg(test)]
    fn presenting(&self) -> Option<Item> {
        match self.slot {
            Slot::Idle => None,
            Slot::Presenting { item, .. } => Some(item),
        }
    }
}

thread_local! {
    /// The app's one slot. A thread-local because the OS forces it: Android's and iOS's pickers answer through JNI
    /// and Objective-C callbacks with no GPUI context, on the main thread GPUI runs on (AGENTS.md: implicit state
    /// only where the OS forces it). Fallbacks use it too, so `Busy` holds across native and fallback items.
    // Clippy flags even the `const` form on Android (a false positive on this toolchain, as in parallax-android).
    #[allow(clippy::missing_const_for_thread_local)]
    static SLOT: RefCell<Pending> = const { RefCell::new(Pending::new()) };
}

/// Delivers a presentation's outcome (a stale token is dropped). Called on the main thread.
pub(crate) fn finish(token: Token, outcome: Outcome) {
    SLOT.with(|slot| slot.borrow_mut().finish(token, outcome));
}

impl Outcome {
    /// The call's answer: `pick` takes this item's kind of answer, `cancelled` is what a dismissal answers.
    fn answer<T>(self, pick: fn(Answer) -> Option<T>, cancelled: T) -> Result<T, Error> {
        match self {
            Outcome::Done(answer) => pick(answer)
                .ok_or_else(|| Error::Os("the presentation answered another kind of value".into())),
            Outcome::Cancelled => Ok(cancelled),
            Outcome::Failed(error) => Err(error),
        }
    }
}

/// Presents `item`: begins (or answers `Busy`), lets `open` show it with the token its answer must carry, and
/// returns the task that waits for that answer. An error from `open` ends the presentation with it.
pub(crate) fn present<T: 'static>(
    window: &mut Window,
    cx: &mut App,
    item: Item,
    open: impl FnOnce(Token, &mut Window, &mut App) -> Result<(), Error>,
    pick: fn(Answer) -> Option<T>,
    cancelled: T,
) -> Task<Result<T, Error>> {
    let open_windows: Vec<WindowId> = cx.windows().iter().map(|w| w.window_id()).collect();
    let shown_over = window.window_handle().window_id();
    let begun = SLOT.with(|slot| slot.borrow_mut().begin(item, shown_over, &open_windows));
    let (token, answer) = match begun {
        Ok(begun) => begun,
        Err(error) => return Task::ready(Err(error)),
    };
    if let Err(error) = open(token, window, cx) {
        finish(token, Outcome::Failed(error));
    }
    cx.spawn(async move |_: &mut AsyncApp| {
        answer
            .await
            .unwrap_or(Outcome::Cancelled)
            .answer(pick, cancelled)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A step on the slot and what it must return.
    enum Step {
        /// Begin `item` over window 1 while windows `open` are open.
        Begin(Item, &'static [u64], Result<u64, Error>),
        Finish(u64, bool),
    }

    const ONE: &[u64] = &[1];

    #[test]
    fn slot_rows() {
        use Step::*;
        // (name, steps from a fresh slot, the item presenting after them)
        let rows: [(&str, Vec<Step>, Option<Item>); 6] = [
            (
                "idle begins",
                vec![Begin(Item::Alert, ONE, Ok(0))],
                Some(Item::Alert),
            ),
            (
                "a second begin is busy",
                vec![
                    Begin(Item::Alert, ONE, Ok(0)),
                    Begin(Item::Share, ONE, Err(Error::Busy)),
                ],
                Some(Item::Alert),
            ),
            (
                "finish frees the slot",
                vec![
                    Begin(Item::Alert, ONE, Ok(0)),
                    Finish(0, true),
                    Begin(Item::Share, ONE, Ok(1)),
                ],
                Some(Item::Share),
            ),
            (
                "a stale token changes nothing",
                vec![
                    Begin(Item::Alert, ONE, Ok(0)),
                    Finish(0, true),
                    Begin(Item::Share, ONE, Ok(1)),
                    Finish(0, false),
                ],
                Some(Item::Share),
            ),
            (
                "a closed window's presentation is cancelled by the next",
                vec![
                    Begin(Item::Alert, ONE, Ok(0)),
                    Begin(Item::Share, &[2], Ok(1)),
                    Finish(0, false),
                ],
                Some(Item::Share),
            ),
            ("finish while idle is refused", vec![Finish(0, false)], None),
        ];
        for (name, steps, presenting) in rows {
            let mut slot = Pending::new();
            for step in steps {
                match step {
                    Begin(item, open, want) => {
                        let open: Vec<WindowId> =
                            open.iter().map(|&id| WindowId::from(id)).collect();
                        let got = slot
                            .begin(item, WindowId::from(1), &open)
                            .map(|(Token(t), _)| t);
                        assert_eq!(got, want, "{name}: begin {item:?}");
                    }
                    Finish(token, want) => {
                        assert_eq!(
                            slot.finish(Token(token), Outcome::Cancelled),
                            want,
                            "{name}: finish {token}"
                        );
                    }
                }
            }
            assert_eq!(slot.presenting(), presenting, "{name}");
        }
    }

    #[test]
    fn outcome_rows() {
        let pick = |answer| match answer {
            Answer::Index(i) => Some(Some(i)),
            _ => None,
        };
        // (name, outcome, answer)
        let rows = [
            ("done", Outcome::Done(Answer::Index(2)), Ok(Some(2))),
            ("cancelled", Outcome::Cancelled, Ok(None)),
            (
                "failed",
                Outcome::Failed(Error::NoWindow),
                Err(Error::NoWindow),
            ),
            (
                "another kind",
                Outcome::Done(Answer::Colour(Hsla::default())),
                Err(Error::Os(
                    "the presentation answered another kind of value".into(),
                )),
            ),
        ];
        for (name, outcome, want) in rows {
            assert_eq!(outcome.answer(pick, None), want, "{name}");
        }
    }
}
