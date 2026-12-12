//! The life of a view that exists only while someone can see it: the web islands' table (site/docs-gen/assets/islands.js
//! `STEPS`), shared by the inlays (an OS view in a Parallax app, parallax-inlay) and the native islands (a Parallax
//! window in an OS app, [`crate::native_island`]). Pure: the owner says what it sees, `view_lifecycle_transition` says
//! what happens. Hidden: for Parallax's own crates.

use gpui::{Bounds, Pixels, px};

/// How far outside the visible part a view is made ready (the web islands' `margin`).
const MARGIN: Pixels = px(120.);

/// Where a view is against the part of the window that can be seen. The discriminants are the inlays' wire's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenProximity {
    Far = 0,
    Near = 1,
    Visible = 2,
}

impl ScreenProximity {
    pub fn of(bounds: Bounds<Pixels>, seen: Bounds<Pixels>) -> Self {
        // Inclusive of an empty view (an intrinsic size not measured yet), which `intersects` would never report.
        let within = |seen: Bounds<Pixels>| {
            bounds.left() <= seen.right()
                && bounds.right() >= seen.left()
                && bounds.top() <= seen.bottom()
                && bounds.bottom() >= seen.top()
        };
        match (within(seen), within(seen.dilate(MARGIN))) {
            (true, _) => ScreenProximity::Visible,
            (false, true) => ScreenProximity::Near,
            (false, false) => ScreenProximity::Far,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewLifecyclePhase {
    /// No view: its placeholder, or nothing.
    Asleep,
    /// A view behind the placeholder, until its first frame.
    Warming,
    Live,
    /// The view could not be made, or broke: the placeholder stays.
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewLifecycleEvent {
    /// In sight, or within [`MARGIN`] of it.
    Near,
    /// Out of sight, for an owner that gives its view back at once (a pooled inlay) or whose view failed.
    Far,
    /// Out of sight the longest, past the owner's cap.
    Evict,
    Drawn,
    Broke,
    /// Its compositor went: the next frame makes another.
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewLifecycleAction {
    None,
    /// Make a view, or take one from a pool.
    Mount,
    /// Give the view back.
    Release,
    /// Destroy the view: nothing can show it again.
    Discard,
    /// Drop the placeholder.
    Unveil,
}

use {ViewLifecycleAction as Action, ViewLifecycleEvent as Event, ViewLifecyclePhase as Phase};

/// State × event → next state and action. A pair with no row changes nothing. To add a case, add its row.
const STEPS: [(Phase, Event, Phase, Action); 11] = [
    (Phase::Asleep, Event::Near, Phase::Warming, Action::Mount),
    (Phase::Warming, Event::Drawn, Phase::Live, Action::Unveil),
    (Phase::Warming, Event::Far, Phase::Asleep, Action::Release),
    (Phase::Warming, Event::Evict, Phase::Asleep, Action::Release),
    (Phase::Warming, Event::Broke, Phase::Failed, Action::Discard),
    (Phase::Warming, Event::Lost, Phase::Asleep, Action::Discard),
    (Phase::Live, Event::Far, Phase::Asleep, Action::Release),
    (Phase::Live, Event::Evict, Phase::Asleep, Action::Release),
    (Phase::Live, Event::Broke, Phase::Failed, Action::Discard),
    (Phase::Live, Event::Lost, Phase::Asleep, Action::Discard),
    // Scrolled away and back: another try.
    (Phase::Failed, Event::Far, Phase::Asleep, Action::None),
];

pub fn view_lifecycle_transition(
    phase: ViewLifecyclePhase,
    event: ViewLifecycleEvent,
) -> (ViewLifecyclePhase, ViewLifecycleAction) {
    STEPS
        .iter()
        .find(|(from, on, _, _)| (*from, *on) == (phase, event))
        .map_or((phase, Action::None), |(_, _, next, action)| {
            (*next, *action)
        })
}
