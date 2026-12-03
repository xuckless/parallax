//! One presentation at a time: `Idle → Presenting(token) → Done / Cancelled / Failed → Idle`. Every item's call
//! begins here and its answer comes back here, from a fallback dialog's handler, a GPUI future, or a JNI or
//! Objective-C callback that carries the token.
//!
//! A presentation always ends, so a caller's task always resolves and the slot never stays `Busy`: its window
//! closing cancels it, and whatever shows it owns a [`Guard`] whose drop cancels it (a fallback dialog closed by
//! the app, a menu layer dropped with its window's root).

use std::any::Any;
use std::cell::RefCell;

use futures_channel::oneshot;
use parallax::gpui::{App, AsyncApp, Hsla, Task, Window, WindowId};
use parallax::widgets::jiff::civil::DateTime;

use crate::route::{Drawn, require};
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

impl Outcome {
    /// A choice, or a dismissal when there is none.
    pub(crate) fn chosen(answer: Option<Answer>) -> Self {
        match answer {
            Some(answer) => Outcome::Done(answer),
            None => Outcome::Cancelled,
        }
    }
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

/// Owns a presentation for whatever shows it (a fallback dialog, the menu layer's open menu): answers through it,
/// and dropping it before an answer cancels the presentation. After an answer its token is stale, so the drop
/// changes nothing. Dropped while its presentation is still opening (the dialog could not open), it leaves the
/// answer to the opening's result.
pub(crate) struct Guard(Token);

impl Guard {
    pub(crate) fn new(token: Token) -> Self {
        Self(token)
    }

    pub(crate) fn token(&self) -> Token {
        self.0
    }

    pub(crate) fn finish(&self, outcome: Outcome) {
        finish(self.0, outcome);
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        let held = SLOT.with(|slot| slot.borrow_mut().abandon(self.0));
        drop(held);
    }
}

/// What a presentation keeps alive until it ends (a window-closed subscription, macOS's delegates, which AppKit
/// holds weakly); dropped when it ends.
type Held = Vec<Box<dyn Any>>;

/// How far a presentation's `open` got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    /// `open` is running.
    Opening,
    /// `open` is running and its guard went: the opening's result answers (its error, else a dismissal).
    OpeningAbandoned,
    /// Up, waiting for its answer.
    Up,
}

enum Slot {
    Idle,
    Presenting {
        token: Token,
        item: Item,
        /// The window it shows over: a presentation whose window closed is over (cancelled).
        window: WindowId,
        reply: oneshot::Sender<Outcome>,
        held: Held,
        shown: Shown,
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
    ) -> Result<(Token, oneshot::Receiver<Outcome>, Held), Error> {
        let mut ended = Held::new();
        if let Slot::Presenting { token, window, .. } = self.slot
            && !open.contains(&window)
        {
            ended = self.finish(token, Outcome::Cancelled).unwrap_or_default();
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
                    held: Held::new(),
                    shown: Shown::Opening,
                };
                Ok((token, answer, ended))
            }
        }
    }

    /// `Presenting(token) → Idle`, delivering `outcome`; what the presentation held comes back, for the caller to
    /// drop once the slot is no longer borrowed. A stale token (or `Idle`) changes nothing: `None`.
    fn finish(&mut self, token: Token, outcome: Outcome) -> Option<Held> {
        match std::mem::replace(&mut self.slot, Slot::Idle) {
            Slot::Presenting {
                token: current,
                reply,
                held,
                ..
            } if current == token => {
                // The caller may have dropped its task; the slot frees all the same.
                let _ = reply.send(outcome);
                Some(held)
            }
            other => {
                self.slot = other;
                None
            }
        }
    }

    /// Keeps `thing` until the presentation `token` ends; a stale token hands it back, to drop at once.
    fn hold(&mut self, token: Token, thing: Box<dyn Any>) -> Option<Box<dyn Any>> {
        match &mut self.slot {
            Slot::Presenting {
                token: current,
                held,
                ..
            } if *current == token => {
                held.push(thing);
                None
            }
            Slot::Presenting { .. } | Slot::Idle => Some(thing),
        }
    }

    /// How far `token`'s presentation got; `None` for a stale token.
    fn shown(&self, token: Token) -> Option<Shown> {
        match self.slot {
            Slot::Presenting {
                token: current,
                shown,
                ..
            } if current == token => Some(shown),
            Slot::Presenting { .. } | Slot::Idle => None,
        }
    }

    fn set_shown(&mut self, next: Shown) {
        if let Slot::Presenting { shown, .. } = &mut self.slot {
            *shown = next;
        }
    }

    /// `token`'s guard went without an answer: an `Up` presentation is cancelled; one still opening waits for the
    /// opening's result (`opened`).
    fn abandon(&mut self, token: Token) -> Option<Held> {
        match self.shown(token)? {
            Shown::Up => self.finish(token, Outcome::Cancelled),
            Shown::Opening | Shown::OpeningAbandoned => {
                self.set_shown(Shown::OpeningAbandoned);
                None
            }
        }
    }

    /// `token`'s `open` returned: its error ends the presentation; a success is `Up`, or cancelled when its guard
    /// already went (nothing is left to answer).
    fn opened(&mut self, token: Token, result: Result<(), Error>) -> Option<Held> {
        match (result, self.shown(token)?) {
            (Err(error), _) => self.finish(token, Outcome::Failed(error)),
            (Ok(()), Shown::OpeningAbandoned) => self.finish(token, Outcome::Cancelled),
            (Ok(()), Shown::Opening | Shown::Up) => {
                self.set_shown(Shown::Up);
                None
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

/// Delivers a presentation's outcome (a stale token is dropped). Called on the main thread. What the presentation
/// held is dropped after the slot is released, so a drop that answers again (a [`Guard`]) finds the token stale.
pub(crate) fn finish(token: Token, outcome: Outcome) {
    let held = SLOT.with(|slot| slot.borrow_mut().finish(token, outcome));
    drop(held);
}

/// Keeps `thing` alive until the presentation `token` ends (dropped at once when it already has).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn hold(token: Token, thing: impl Any) {
    let stale = SLOT.with(|slot| slot.borrow_mut().hold(token, Box::new(thing)));
    drop(stale);
}

impl Outcome {
    /// The call's answer: `pick` takes this item's kind of answer, `cancelled` is what a dismissal answers.
    fn answer<T>(self, pick: fn(Answer) -> Option<T>, cancelled: T) -> Result<T, Error> {
        match self {
            Outcome::Done(answer) => pick(answer).ok_or_else(|| {
                Error::Os(
                    "a bug in parallax-native-ui: an item answered another kind of value".into(),
                )
            }),
            Outcome::Cancelled => Ok(cancelled),
            Outcome::Failed(error) => Err(error),
        }
    }
}

/// Presents `item` in `window`: asks the route who draws it (or answers its error), begins (or answers `Busy`),
/// lets `open` show it with the token its answer must carry, and returns the task that waits for that answer. An
/// error from `open` ends the presentation with it; the window closing cancels it.
pub(crate) fn present<T: 'static>(
    window: &mut Window,
    cx: &mut App,
    item: Item,
    open: impl FnOnce(Drawn, Token, &mut Window, &mut App) -> Result<(), Error>,
    pick: fn(Answer) -> Option<T>,
    cancelled: T,
) -> Task<Result<T, Error>> {
    let drawn = match require(item, window) {
        Ok(drawn) => drawn,
        Err(error) => return Task::ready(Err(error)),
    };
    let open_windows: Vec<WindowId> = cx.windows().iter().map(|w| w.window_id()).collect();
    let shown_over = window.window_handle().window_id();
    let begun = SLOT.with(|slot| slot.borrow_mut().begin(item, shown_over, &open_windows));
    let (token, answer) = match begun {
        Ok((token, answer, ended)) => {
            drop(ended);
            (token, answer)
        }
        Err(error) => return Task::ready(Err(error)),
    };
    let closed = cx.on_window_closed(move |_, closed| {
        if closed == shown_over {
            finish(token, Outcome::Cancelled);
        }
    });
    hold(token, closed);
    let result = open(drawn, token, window, cx);
    let ended = SLOT.with(|slot| slot.borrow_mut().opened(token, result));
    drop(ended);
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
        /// Hold a value for a token: whether the slot kept it.
        Hold(u64, bool),
    }

    const ONE: &[u64] = &[1];

    #[test]
    fn slot_rows() {
        use Step::*;
        // (name, steps from a fresh slot, the item presenting after them)
        let rows: [(&str, Vec<Step>, Option<Item>); 8] = [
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
            (
                "the presenting token holds",
                vec![Begin(Item::Alert, ONE, Ok(0)), Hold(0, true)],
                Some(Item::Alert),
            ),
            (
                "a stale token holds nothing",
                vec![
                    Begin(Item::Alert, ONE, Ok(0)),
                    Finish(0, true),
                    Hold(0, false),
                ],
                None,
            ),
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
                            .map(|(Token(t), ..)| t);
                        assert_eq!(got, want, "{name}: begin {item:?}");
                    }
                    Finish(token, want) => {
                        assert_eq!(
                            slot.finish(Token(token), Outcome::Cancelled).is_some(),
                            want,
                            "{name}: finish {token}"
                        );
                    }
                    Hold(token, want) => {
                        assert_eq!(
                            slot.hold(Token(token), Box::new(())).is_none(),
                            want,
                            "{name}: hold {token}"
                        );
                    }
                }
            }
            assert_eq!(slot.presenting(), presenting, "{name}");
        }
    }

    /// What a presentation held is handed back when it ends, and dropped by `finish` after the slot is released.
    #[test]
    fn held_things_end_with_the_presentation() {
        let mut slot = Pending::new();
        let (token, ..) = slot
            .begin(Item::Share, WindowId::from(1), &[WindowId::from(1)])
            .expect("idle begins");
        assert!(slot.hold(token, Box::new("delegate")).is_none());
        let held = slot.finish(token, Outcome::Cancelled).expect("current");
        assert_eq!(held.len(), 1, "the delegate comes back with the end");
    }

    /// A step of one presentation's life after `begin`.
    #[derive(Clone, Copy, Debug)]
    enum Life {
        /// `open` returned this (Ok, or failed with `NoWindow`).
        Opened(bool),
        /// Its guard went.
        Dropped,
        /// It answered index 3.
        Answered,
    }

    /// The guard's rows: a dialog the app closes cancels (B3's safety net); one that could not open answers its
    /// error, not a dismissal; an answer stands. (name, steps, what the caller gets)
    #[test]
    fn guard_rows() {
        use Life::*;
        type Got = Option<Result<Option<usize>, Error>>;
        let rows: [(&str, &[Life], Got); 6] = [
            (
                "up, dropped unanswered: cancelled",
                &[Opened(true), Dropped],
                Some(Ok(None)),
            ),
            (
                "up, answered, then dropped: the answer",
                &[Opened(true), Answered, Dropped],
                Some(Ok(Some(3))),
            ),
            (
                "dropped while opening, which failed: the failure",
                &[Dropped, Opened(false)],
                Some(Err(Error::NoWindow)),
            ),
            (
                "dropped while opening, which worked: cancelled",
                &[Dropped, Opened(true)],
                Some(Ok(None)),
            ),
            (
                "answered while opening: the answer",
                &[Answered, Opened(true)],
                Some(Ok(Some(3))),
            ),
            ("up, not dropped: still waiting", &[Opened(true)], None),
        ];
        for (name, steps, want) in rows {
            let mut slot = Pending::new();
            let (token, mut answer, _) = slot
                .begin(Item::Alert, WindowId::from(1), &[WindowId::from(1)])
                .expect("idle begins");
            for step in steps {
                match step {
                    Opened(ok) => {
                        let result = if *ok { Ok(()) } else { Err(Error::NoWindow) };
                        slot.opened(token, result);
                    }
                    Dropped => {
                        slot.abandon(token);
                    }
                    Answered => {
                        slot.finish(token, Outcome::Done(Answer::Index(3)));
                    }
                }
            }
            let got = answer.try_recv().expect("not cancelled").map(|outcome| {
                outcome.answer(
                    |a| match a {
                        Answer::Index(i) => Some(Some(i)),
                        _ => None,
                    },
                    None,
                )
            });
            assert_eq!(got, want, "{name}");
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
                "chosen",
                Outcome::chosen(Some(Answer::Index(1))),
                Ok(Some(1)),
            ),
            ("chosen nothing", Outcome::chosen(None), Ok(None)),
            (
                "failed",
                Outcome::Failed(Error::NoWindow),
                Err(Error::NoWindow),
            ),
            (
                "another kind",
                Outcome::Done(Answer::Colour(Hsla::default())),
                Err(Error::Os(
                    "a bug in parallax-native-ui: an item answered another kind of value".into(),
                )),
            ),
        ];
        for (name, outcome, want) in rows {
            assert_eq!(outcome.answer(pick, None), want, "{name}");
        }
    }
}
