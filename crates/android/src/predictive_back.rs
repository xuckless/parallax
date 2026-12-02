//! Android 13+'s back callback (`OnBackInvokedCallback`, and on 14+ `OnBackAnimationCallback`'s predictive back
//! progress, ported from Flutter's FlutterActivity into `ParallaxActivity`) as GPUI back gestures. Java registers the
//! callback only while the app handles back (`PlatformWindow::set_framework_handles_back`), so every step here is
//! the app's; the rules for the steps are Flutter's framework side (`WidgetsBinding`'s back gesture handlers and
//! `PredictiveBackEvent`). How it fits together: docs/android-predictive-back.md.

use gpui::{BackGestureEvent, BackGesturePhase, BackGestureSource, Pixels, Point, point, px};

/// A `BackEvent`'s fields, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Swipe {
    /// Where the finger is; `None` when Android gives NaN (a button), as BackGestureChannel's `touchOffset`.
    pub(crate) touch: Option<Point<Pixels>>,
    /// How far toward going back, 0 to 1.
    pub(crate) progress: f32,
}

impl Swipe {
    /// `PredictiveBackEvent.isButtonEvent`: "the Android documentation for BackEvent says that getTouchX and
    /// getTouchY should return NaN when the system back button is pressed, but in practice it seems to return 0.0,
    /// hence the check for Offset.zero here. This was tested directly in the engine on Android emulator running API
    /// 34."
    fn is_button(self) -> bool {
        self.touch.is_none() || (self.progress == 0. && self.touch == Some(point(px(0.), px(0.))))
    }
}

/// One call of the Activity's back callback (`ParallaxActivity.BACK_*`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BackCallback {
    Started(Swipe),
    Progressed(Swipe),
    /// `onBackInvoked`, with or without a start (API 33's plain callback, a button on some versions).
    Invoked,
    Cancelled,
}

impl BackCallback {
    /// Java's step code → the callback; `None` for an unknown code. To add a step: a row here and a constant in
    /// ParallaxActivity.java.
    pub(crate) fn from_java(step: i32, swipe: Swipe) -> Option<Self> {
        match step {
            0 => Some(Self::Started(swipe)),
            1 => Some(Self::Progressed(swipe)),
            2 => Some(Self::Invoked),
            3 => Some(Self::Cancelled),
            _ => None,
        }
    }
}

/// Where a gesture GPUI was offered is delivered (every phase at its start, as GPUI hit-tests back gestures) and
/// what produced it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Offer {
    start_position: Point<Pixels>,
    source: BackGestureSource,
}

impl Offer {
    fn event(self, phase: BackGesturePhase, progress: f32) -> Gesture {
        Gesture {
            offer: self,
            phase,
            progress,
        }
    }
}

/// One back gesture event for GPUI (`BackGestureEvent` has no `PartialEq` for the tests).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Gesture {
    offer: Offer,
    phase: BackGesturePhase,
    progress: f32,
}

impl Gesture {
    pub(crate) fn event(self) -> BackGestureEvent {
        BackGestureEvent {
            phase: self.phase,
            start_position: self.offer.start_position,
            progress: self.progress,
            source: self.offer.source,
        }
    }
}

/// The back gesture the window follows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum PredictiveBack {
    #[default]
    Idle,
    /// `Started` was sent; GPUI's answer decides.
    Offered(Offer),
    /// An element claimed it: its steps go to that element.
    Claimed(Offer),
    /// Nobody claimed it: its commit pops the system navigator.
    Unclaimed,
    /// A commit with no start: `Started` was sent; if claimed it commits, otherwise the system navigator pops
    /// (Flutter: a commit with no gesture is `handlePopRoute`).
    Committing(Offer),
}

/// What happens next: a callback from Android, or GPUI's answer to the last [`Outcome::Ask`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Step {
    Callback(BackCallback),
    /// Whether an element claimed the gesture (`default_prevented`).
    Answer {
        claimed: bool,
    },
}

/// What the window does for one step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Outcome {
    Nothing,
    /// Send GPUI this, then feed its answer back as [`Step::Answer`].
    Ask(Gesture),
    /// Send GPUI this.
    Send(Gesture),
    /// Nobody here handles back: `PlatformPlugin.popSystemNavigator` (the Activity finishes), Flutter's
    /// `SystemNavigator.pop` after an unhandled `popRoute`.
    PopSystemNavigator,
}

impl PredictiveBack {
    /// The only place the gesture changes: state × step → next state and its outcome. `back_at` is where a button
    /// press is delivered (it has no touch). To add a step: add the variant, and the compiler lists the arms to write.
    pub(crate) fn next(self, step: Step, back_at: Point<Pixels>) -> (PredictiveBack, Outcome) {
        use BackCallback::{Cancelled, Invoked, Progressed, Started};
        use BackGesturePhase as Phase;
        use PredictiveBack as P;
        use Step::{Answer, Callback};
        let button = Offer {
            start_position: back_at,
            source: BackGestureSource::Key,
        };
        match (self, step) {
            (P::Idle, Callback(Started(swipe))) => {
                let offer = match (swipe.is_button(), swipe.touch) {
                    (false, Some(start_position)) => Offer {
                        start_position,
                        source: BackGestureSource::EdgeSwipe,
                    },
                    (true, _) | (false, None) => button,
                };
                (
                    P::Offered(offer),
                    Outcome::Ask(offer.event(Phase::Started, swipe.progress)),
                )
            }
            (P::Idle, Callback(Invoked)) => (
                P::Committing(button),
                Outcome::Ask(button.event(Phase::Started, 0.)),
            ),
            (P::Offered(offer), Answer { claimed: true }) => (P::Claimed(offer), Outcome::Nothing),
            (P::Offered(_), Answer { claimed: false }) => (P::Unclaimed, Outcome::Nothing),
            (P::Committing(offer), Answer { claimed: true }) => {
                (P::Idle, Outcome::Send(offer.event(Phase::Committed, 1.)))
            }
            (P::Committing(_), Answer { claimed: false }) => (P::Idle, Outcome::PopSystemNavigator),
            (P::Claimed(offer), Callback(Progressed(swipe))) => (
                P::Claimed(offer),
                Outcome::Send(offer.event(Phase::Progressed, swipe.progress)),
            ),
            (P::Claimed(offer), Callback(Invoked)) => {
                (P::Idle, Outcome::Send(offer.event(Phase::Committed, 1.)))
            }
            (P::Claimed(offer), Callback(Cancelled)) => {
                (P::Idle, Outcome::Send(offer.event(Phase::Cancelled, 0.)))
            }
            (P::Unclaimed, Callback(Invoked)) => (P::Idle, Outcome::PopSystemNavigator),
            (P::Unclaimed, Callback(Cancelled)) => (P::Idle, Outcome::Nothing),
            (P::Unclaimed, Callback(Progressed(_))) => (P::Unclaimed, Outcome::Nothing),
            // A second start while one runs: Android ends a gesture before the next, so it is ignored.
            (state @ (P::Claimed(_) | P::Unclaimed), Callback(Started(_))) => {
                (state, Outcome::Nothing)
            }
            // Steps with no gesture to apply to.
            (P::Idle, Callback(Progressed(_) | Cancelled)) => (P::Idle, Outcome::Nothing),
            // Answers come only while offered; callbacks never arrive while GPUI answers (one thread).
            (state @ (P::Idle | P::Claimed(_) | P::Unclaimed), Answer { .. })
            | (state @ (P::Offered(_) | P::Committing(_)), Callback(_)) => {
                (state, Outcome::Nothing)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One row per (state, step): the next state and the outcome. Includes the rejected steps.
    #[test]
    fn predictive_back_transitions() {
        use BackCallback::{Cancelled, Invoked, Progressed, Started};
        use BackGesturePhase as Phase;
        use PredictiveBack as P;
        use Step::{Answer, Callback};
        let back_at = point(px(0.), px(400.));
        let swipe = |x: f32, progress| Swipe {
            touch: Some(point(px(x), px(300.))),
            progress,
        };
        let edge = Offer {
            start_position: point(px(5.), px(300.)),
            source: BackGestureSource::EdgeSwipe,
        };
        let right = Offer {
            start_position: point(px(395.), px(300.)),
            source: BackGestureSource::EdgeSwipe,
        };
        let button = Offer {
            start_position: back_at,
            source: BackGestureSource::Key,
        };
        let ev = |offer: Offer, phase, progress| offer.event(phase, progress);
        let no_touch = Swipe {
            touch: None,
            progress: 0.,
        };
        let cases: [(&str, P, Step, P, Outcome); 22] = [
            (
                "a left edge swipe starts: offered at the finger",
                P::Idle,
                Callback(Started(swipe(5., 0.))),
                P::Offered(edge),
                Outcome::Ask(ev(edge, Phase::Started, 0.)),
            ),
            (
                "a right edge swipe starts at its finger",
                P::Idle,
                Callback(Started(swipe(395., 0.1))),
                P::Offered(right),
                Outcome::Ask(ev(right, Phase::Started, 0.1)),
            ),
            (
                "isButtonEvent: no touch (NaN)",
                P::Idle,
                Callback(Started(no_touch)),
                P::Offered(button),
                Outcome::Ask(ev(button, Phase::Started, 0.)),
            ),
            (
                "isButtonEvent: touch at zero with no progress (API 34's key down)",
                P::Idle,
                Callback(Started(Swipe {
                    touch: Some(point(px(0.), px(0.))),
                    progress: 0.,
                })),
                P::Offered(button),
                Outcome::Ask(ev(button, Phase::Started, 0.)),
            ),
            (
                "claimed",
                P::Offered(edge),
                Answer { claimed: true },
                P::Claimed(edge),
                Outcome::Nothing,
            ),
            (
                "not claimed",
                P::Offered(edge),
                Answer { claimed: false },
                P::Unclaimed,
                Outcome::Nothing,
            ),
            (
                "progress reaches the claimer at the start position",
                P::Claimed(edge),
                Callback(Progressed(swipe(120., 0.4))),
                P::Claimed(edge),
                Outcome::Send(ev(edge, Phase::Progressed, 0.4)),
            ),
            (
                "invoked commits",
                P::Claimed(edge),
                Callback(Invoked),
                P::Idle,
                Outcome::Send(ev(edge, Phase::Committed, 1.)),
            ),
            (
                "cancelled returns",
                P::Claimed(edge),
                Callback(Cancelled),
                P::Idle,
                Outcome::Send(ev(edge, Phase::Cancelled, 0.)),
            ),
            (
                "unclaimed progress is dropped",
                P::Unclaimed,
                Callback(Progressed(swipe(120., 0.4))),
                P::Unclaimed,
                Outcome::Nothing,
            ),
            (
                "unclaimed commit: nobody handles back",
                P::Unclaimed,
                Callback(Invoked),
                P::Idle,
                Outcome::PopSystemNavigator,
            ),
            (
                "unclaimed cancel",
                P::Unclaimed,
                Callback(Cancelled),
                P::Idle,
                Outcome::Nothing,
            ),
            (
                "invoked with no start (API 33): offered as a button",
                P::Idle,
                Callback(Invoked),
                P::Committing(button),
                Outcome::Ask(ev(button, Phase::Started, 0.)),
            ),
            (
                "the press is claimed: it commits",
                P::Committing(button),
                Answer { claimed: true },
                P::Idle,
                Outcome::Send(ev(button, Phase::Committed, 1.)),
            ),
            (
                "the press is not claimed: the system navigator pops",
                P::Committing(button),
                Answer { claimed: false },
                P::Idle,
                Outcome::PopSystemNavigator,
            ),
            (
                "a second start while claimed is ignored",
                P::Claimed(edge),
                Callback(Started(swipe(5., 0.))),
                P::Claimed(edge),
                Outcome::Nothing,
            ),
            (
                "a second start while unclaimed is ignored",
                P::Unclaimed,
                Callback(Started(swipe(5., 0.))),
                P::Unclaimed,
                Outcome::Nothing,
            ),
            (
                "progress with no gesture",
                P::Idle,
                Callback(Progressed(swipe(120., 0.4))),
                P::Idle,
                Outcome::Nothing,
            ),
            (
                "cancel with no gesture",
                P::Idle,
                Callback(Cancelled),
                P::Idle,
                Outcome::Nothing,
            ),
            (
                "an answer nobody asked for",
                P::Claimed(edge),
                Answer { claimed: false },
                P::Claimed(edge),
                Outcome::Nothing,
            ),
            (
                "a callback while offered",
                P::Offered(edge),
                Callback(Invoked),
                P::Offered(edge),
                Outcome::Nothing,
            ),
            (
                "a callback while committing",
                P::Committing(button),
                Callback(Cancelled),
                P::Committing(button),
                Outcome::Nothing,
            ),
        ];
        for (name, state, step, expected_state, expected_outcome) in cases {
            assert_eq!(
                state.next(step, back_at),
                (expected_state, expected_outcome),
                "{name}"
            );
        }
    }

    /// Java's step codes, one row each, and an unknown one.
    #[test]
    fn back_callbacks_from_java() {
        let swipe = Swipe {
            touch: None,
            progress: 0.5,
        };
        let rows = [
            (0, Some(BackCallback::Started(swipe))),
            (1, Some(BackCallback::Progressed(swipe))),
            (2, Some(BackCallback::Invoked)),
            (3, Some(BackCallback::Cancelled)),
            (4, None),
        ];
        for (code, expected) in rows {
            assert_eq!(
                BackCallback::from_java(code, swipe),
                expected,
                "code {code}"
            );
        }
    }
}
