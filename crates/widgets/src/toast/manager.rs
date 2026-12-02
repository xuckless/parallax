// Ported from longbridge/gpui-kit crates/base/src/toast.rs @ 57db94a (`ToastManager`, `stack_geometry`). Copyright
// 2024 - 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// The swipe rule (`swipe_end`) ports flutter/flutter packages/flutter/lib/src/widgets/dismissible.dart @ 3.50.1
// (`_describeFlingGesture`, `_handleDragEnd`, `_kMinFlingVelocity`, `_kMinFlingVelocityDelta`, `_kDismissThreshold`).
// Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Changed: a toast's phase is one `Life` enum (`Queued`, `Shown` with its own countdown, `Leaving` with why); the
// enter and exit transitions are parallax-motion motions the host runs, so the manager keeps no transition clock and
// the host removes a leaving toast when its exit motion ends; one manager-wide set of pause reasons; a queue mode
// (Flutter's `ScaffoldMessenger`: one at a time, the rest wait) beside the stack; pushing a shown id updates it in
// place (Sonner) instead of moving it to the front; `next_deadline` lets the host arm one timer instead of polling.
// Dropped: the per-transition `presented`/`ending` lists of `ToastAdvance`, `ToastOptions`.

//! The toast queue as plain data: order, ids, timers and pauses, the stack's geometry and the swipe rule. No GPUI
//! here; the host (toast.rs) acts on what these return.

use std::{collections::VecDeque, time::Duration};

use gpui::{Pixels, SharedString, px};
use web_time::Instant;

/// A toast's id: the app's, or one the host makes up. Showing an id already shown updates that toast.
pub type ToastId = SharedString;

/// Why a toast went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastCloseReason {
    /// Its time ran out.
    Timeout,
    /// Its close button.
    Close,
    /// Escape while it had focus.
    Escape,
    /// Swiped away.
    Swipe,
    /// Its action button.
    Action,
    /// The app dismissed it (`Toasts::dismiss`, `dismiss_all`).
    Dismissed,
}

/// How many toasts show at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastMode {
    /// Flutter's `ScaffoldMessenger`: one at a time; the next waits until the shown one has gone.
    Queue,
    /// Sonner: newest in front with the older ones peeking behind, spread out while hovered or focused.
    Stack,
    /// Every shown toast spread out in a column (Radix's viewport).
    Expanded,
}

/// What pauses every countdown (Sonner pauses on hover, focus, a pointer held and a hidden page).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PauseReason {
    /// The pointer is over the toasts.
    Hover,
    /// Keyboard focus is in a toast.
    Focus,
    /// A finger or button is held on a toast.
    Hold,
    /// The window is not visible (the app is in the background).
    Hidden,
}

/// A toast's phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Life {
    /// Waiting for room (queue mode).
    Queued,
    /// On screen. `remaining` counts down from `since` while nothing pauses it; `None` stays until closed.
    Shown {
        remaining: Option<Duration>,
        since: Instant,
    },
    /// Going: shown until its exit motion ends, then removed by the host.
    Leaving(ToastCloseReason),
}

#[derive(Debug)]
struct Managed<T> {
    id: ToastId,
    value: T,
    timeout: Option<Duration>,
    life: Life,
}

/// What `push` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pushed {
    /// A new toast.
    New,
    /// A toast with that id was there; it now shows the new content, its countdown restarted.
    Updated,
}

/// Ordered toasts (oldest first), their phases and countdowns.
#[derive(Debug)]
pub struct ToastManager<T> {
    entries: VecDeque<Managed<T>>,
    mode: ToastMode,
    paused: Vec<PauseReason>,
}

impl<T> ToastManager<T> {
    pub fn new(mode: ToastMode) -> Self {
        Self {
            entries: VecDeque::new(),
            mode,
            paused: Vec::new(),
        }
    }

    pub fn mode(&self) -> ToastMode {
        self.mode
    }

    /// Switches mode, letting waiting toasts in where the new mode has room.
    pub fn set_mode(&mut self, mode: ToastMode, now: Instant) {
        self.mode = mode;
        self.settle(now);
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Every toast, oldest first, with its phase.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (&ToastId, &T, Life)> {
        self.entries.iter().map(|e| (&e.id, &e.value, e.life))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&ToastId, &mut T, Life)> {
        self.entries
            .iter_mut()
            .map(|e| (&e.id, &mut e.value, e.life))
    }

    /// The toasts on screen, oldest first: in a stack, the newest `limit` shown ones, plus every leaving one
    /// (gpui-kit's `visible`: a toast pushed out of the limit keeps its place while it exits).
    pub fn visible(&self, limit: usize) -> impl Iterator<Item = (&ToastId, &T, Life)> {
        let shown = |life: Life| matches!(life, Life::Shown { .. });
        let first = self
            .entries
            .iter()
            .filter(|e| shown(e.life))
            .count()
            .saturating_sub(limit);
        let mut index = 0usize;
        self.entries.iter().filter_map(move |e| {
            let keep = match e.life {
                Life::Leaving(_) => true,
                Life::Queued => false,
                Life::Shown { .. } => {
                    index += 1;
                    index > first
                }
            };
            keep.then_some((&e.id, &e.value, e.life))
        })
    }

    pub fn get(&self, id: &ToastId) -> Option<(&T, Life)> {
        self.entries
            .iter()
            .find(|e| &e.id == id)
            .map(|e| (&e.value, e.life))
    }

    pub fn is_paused(&self) -> bool {
        !self.paused.is_empty()
    }

    pub fn is_paused_by(&self, reason: PauseReason) -> bool {
        self.paused.contains(&reason)
    }

    /// Adds a toast as the newest, or updates the one with its id in place (Sonner): new content, its countdown
    /// restarted. A toast with that id still leaving is replaced by a new one.
    pub fn push(
        &mut self,
        id: ToastId,
        value: T,
        timeout: Option<Duration>,
        now: Instant,
    ) -> Pushed {
        self.entries
            .retain(|e| !(e.id == id && matches!(e.life, Life::Leaving(_))));
        let pushed = match self.entries.iter_mut().find(|e| e.id == id) {
            Some(entry) => {
                entry.value = value;
                entry.timeout = timeout;
                if let Life::Shown { .. } = entry.life {
                    entry.life = Life::Shown {
                        remaining: timeout,
                        since: now,
                    };
                }
                Pushed::Updated
            }
            None => {
                self.entries.push_back(Managed {
                    id,
                    value,
                    timeout,
                    life: Life::Queued,
                });
                Pushed::New
            }
        };
        self.settle(now);
        pushed
    }

    /// Starts a toast leaving; `false` when it is not there or already leaving.
    pub fn dismiss(&mut self, id: &ToastId, reason: ToastCloseReason, now: Instant) -> bool {
        let Some(entry) = self.entries.iter_mut().find(|e| &e.id == id) else {
            return false;
        };
        if let Life::Leaving(_) = entry.life {
            return false;
        }
        entry.life = Life::Leaving(reason);
        self.settle(now);
        true
    }

    /// Starts every toast leaving, queued ones included; returns their ids.
    pub fn dismiss_all(&mut self, reason: ToastCloseReason) -> Vec<ToastId> {
        let mut ids = Vec::new();
        for entry in &mut self.entries {
            if !matches!(entry.life, Life::Leaving(_)) {
                entry.life = Life::Leaving(reason);
                ids.push(entry.id.clone());
            }
        }
        ids
    }

    /// A leaving toast's exit ended: drops it, and lets the next queued toast in.
    pub fn remove(&mut self, id: &ToastId, now: Instant) -> Option<T> {
        let index = self.entries.iter().position(|e| &e.id == id)?;
        let removed = self.entries.remove(index).map(|e| e.value);
        self.settle(now);
        removed
    }

    /// Turns a pause reason on or off, counting the time up to `now` under the old setting first.
    pub fn pause(&mut self, reason: PauseReason, on: bool, now: Instant) {
        self.advance(now);
        self.paused.retain(|r| *r != reason);
        if on {
            self.paused.push(reason);
        }
    }

    /// Counts shown toasts down to `now` (unless paused); toasts whose time ran out start leaving. Returns their ids.
    pub fn advance(&mut self, now: Instant) -> Vec<ToastId> {
        let paused = self.is_paused();
        let mut expired = Vec::new();
        for entry in &mut self.entries {
            let Life::Shown { remaining, since } = entry.life else {
                continue;
            };
            let delta = now.saturating_duration_since(since);
            let remaining = match remaining {
                Some(left) if !paused => Some(left.saturating_sub(delta)),
                other => other,
            };
            entry.life = if remaining == Some(Duration::ZERO) {
                expired.push(entry.id.clone());
                Life::Leaving(ToastCloseReason::Timeout)
            } else {
                Life::Shown {
                    remaining,
                    since: now,
                }
            };
        }
        expired
    }

    /// How long until the next countdown ends, or `None` when none runs (nothing timed, or paused).
    pub fn next_deadline(&self, now: Instant) -> Option<Duration> {
        if self.is_paused() {
            return None;
        }
        self.entries
            .iter()
            .filter_map(|e| match e.life {
                Life::Shown {
                    remaining: Some(left),
                    since,
                } => Some(left.saturating_sub(now.saturating_duration_since(since))),
                Life::Shown {
                    remaining: None, ..
                }
                | Life::Queued
                | Life::Leaving(_) => None,
            })
            .min()
    }

    /// Lets queued toasts in while there is room: a stack shows them at once; a queue only once nothing else shows
    /// or leaves (Flutter shows the next snack bar after the current one's exit).
    fn settle(&mut self, now: Instant) {
        for index in 0..self.entries.len() {
            if self.entries[index].life != Life::Queued {
                continue;
            }
            let room = match self.mode {
                ToastMode::Stack | ToastMode::Expanded => true,
                ToastMode::Queue => self.entries.iter().all(|e| matches!(e.life, Life::Queued)),
            };
            if !room {
                return;
            }
            let entry = &mut self.entries[index];
            entry.life = Life::Shown {
                remaining: entry.timeout,
                since: now,
            };
        }
    }
}

/// gpui-kit's `stack_geometry`: for toasts of `heights` (oldest first), the stack's collapsed and expanded heights
/// and each toast's (collapsed, expanded) top offset. Collapsed, the newest is in front and each older one peeks
/// `peek` out behind it; expanded, they sit `gap` apart. Anchored to the bottom, the newest is lowest.
pub fn stack_geometry(
    heights: &[Pixels],
    gap: Pixels,
    peek: Pixels,
    anchored_bottom: bool,
) -> (Pixels, Pixels, Vec<(Pixels, Pixels)>) {
    let count = heights.len();
    let expanded_height = heights.iter().copied().fold(px(0.), |sum, h| sum + h)
        + gap * count.saturating_sub(1) as f32;
    let front_height = heights.last().copied().unwrap_or(px(0.));
    let collapsed_height = heights
        .iter()
        .enumerate()
        .map(|(index, height)| *height + peek * (count - 1 - index) as f32)
        .fold(
            front_height + peek * count.saturating_sub(1) as f32,
            Pixels::max,
        );
    let offsets = heights
        .iter()
        .enumerate()
        .map(|(index, height)| {
            let rank = count - 1 - index;
            let newer_height = heights[(index + 1)..]
                .iter()
                .copied()
                .fold(px(0.), |sum, h| sum + h);
            let expanded = if anchored_bottom {
                expanded_height - newer_height - gap * rank as f32 - *height
            } else {
                newer_height + gap * rank as f32
            };
            let collapsed = if anchored_bottom {
                collapsed_height - *height - peek * rank as f32
            } else {
                peek * rank as f32
            };
            (collapsed, expanded)
        })
        .collect();
    (collapsed_height, expanded_height, offsets)
}

/// Flutter `Dismissible`'s `_kMinFlingVelocity`: logical pixels per second.
const MIN_FLING_VELOCITY: f32 = 700.;
/// `_kMinFlingVelocityDelta`: how much faster along the swipe than across a fling must be.
const MIN_FLING_VELOCITY_DELTA: f32 = 400.;
/// `_kDismissThreshold`: the fraction of its size a toast must be dragged to go without a fling.
const DISMISS_THRESHOLD: f32 = 0.4;

/// Where a released swipe goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipeEnd {
    Dismiss,
    Back,
}

/// Flutter `Dismissible._handleDragEnd` for one allowed direction. `extent`: how far the toast moved that way (a
/// drag the other way stops at 0, as `_handleDragUpdate` does); `size`: the toast's size on that axis; `along` and
/// `across`: the release velocity in pixels per second, `along` positive toward dismissal.
pub fn swipe_end(extent: Pixels, size: Pixels, along: f32, across: f32) -> SwipeEnd {
    // `_describeFlingGesture`: none at no displacement, or too slow, or not mostly along the axis.
    let fling = extent > px(0.)
        && along.abs() - across.abs() >= MIN_FLING_VELOCITY_DELTA
        && along.abs() >= MIN_FLING_VELOCITY;
    match (fling, along > 0.) {
        (true, true) => SwipeEnd::Dismiss,
        (true, false) => SwipeEnd::Back,
        (false, _) if size > px(0.) && extent / size > DISMISS_THRESHOLD => SwipeEnd::Dismiss,
        (false, _) => SwipeEnd::Back,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: fn(u64) -> Duration = Duration::from_millis;

    fn ids<T>(manager: &ToastManager<T>) -> Vec<(&str, Life)> {
        manager
            .iter()
            .map(|(id, _, life)| (id.as_ref(), life))
            .collect()
    }

    fn shown(manager: &ToastManager<i32>, id: &str) -> bool {
        matches!(
            manager.get(&id.to_string().into()).map(|(_, life)| life),
            Some(Life::Shown { .. })
        )
    }

    /// gpui-kit `manager_pauses_timeout_and_removes_only_after_exit`: a paused countdown keeps its time; a toast
    /// whose time ran out leaves and is only removed when the host says its exit ended.
    #[test]
    fn manager_pauses_timeout_and_removes_only_after_exit() {
        let start = Instant::now();
        let mut manager = ToastManager::new(ToastMode::Stack);
        manager.push("a".into(), 1, Some(Duration::from_secs(5)), start);
        manager.pause(PauseReason::Hover, true, start);
        assert!(manager.advance(start + Duration::from_secs(9)).is_empty());
        assert_eq!(manager.next_deadline(start), None, "paused: no timer");
        manager.pause(PauseReason::Hover, false, start + Duration::from_secs(9));
        assert_eq!(
            manager.next_deadline(start + Duration::from_secs(9)),
            Some(Duration::from_secs(5))
        );
        let expired = manager.advance(start + Duration::from_secs(14));
        assert_eq!(expired, vec![ToastId::from("a")]);
        assert_eq!(
            ids(&manager),
            vec![("a", Life::Leaving(ToastCloseReason::Timeout))]
        );
        assert_eq!(manager.remove(&"a".into(), start), Some(1));
        assert!(manager.is_empty());
    }

    /// gpui-kit `manager_limit_keeps_ending_toasts_mounted`.
    #[test]
    fn manager_limit_keeps_ending_toasts_mounted() {
        let now = Instant::now();
        let mut manager = ToastManager::new(ToastMode::Stack);
        for id in ["a", "b", "c"] {
            manager.push(id.into(), 0, None, now);
        }
        manager.dismiss(&"a".into(), ToastCloseReason::Close, now);
        let visible: Vec<&str> = manager.visible(1).map(|(id, _, _)| id.as_ref()).collect();
        assert_eq!(visible, vec!["a", "c"]);
    }

    /// gpui-kit `manager_replaces_duplicate_ids_as_the_newest_toast`, changed to Sonner's rule: the same id updates
    /// the toast in place (dedupe), and restarts its countdown.
    #[test]
    fn a_shown_id_updates_in_place() {
        let now = Instant::now();
        let mut manager = ToastManager::new(ToastMode::Stack);
        manager.push("a".into(), 1, Some(MS(1000)), now);
        manager.push("b".into(), 2, None, now);
        let later = now + MS(600);
        assert_eq!(
            manager.push("a".into(), 3, Some(MS(1000)), later),
            Pushed::Updated
        );
        let values: Vec<(&str, i32)> = manager
            .iter()
            .map(|(id, value, _)| (id.as_ref(), *value))
            .collect();
        assert_eq!(values, vec![("a", 3), ("b", 2)]);
        assert_eq!(manager.next_deadline(later), Some(MS(1000)), "restarted");
    }

    /// gpui-kit `newly_pushed_toast_does_not_inherit_existing_entry_clock` and
    /// `manager_resets_clock_when_reused_after_becoming_empty`: each toast counts from when it showed.
    #[test]
    fn a_new_toast_counts_from_its_own_start() {
        let start = Instant::now();
        let mut manager = ToastManager::new(ToastMode::Stack);
        manager.push("old".into(), 1, Some(MS(5000)), start);
        let later = start + Duration::from_secs(60);
        let expired = manager.advance(later);
        assert_eq!(expired, vec![ToastId::from("old")]);
        manager.remove(&"old".into(), later);
        manager.push("new".into(), 2, Some(MS(5000)), later);
        assert!(manager.advance(later + MS(50)).is_empty());
        assert_eq!(manager.next_deadline(later + MS(50)), Some(MS(4950)));
    }

    /// Queue mode (Flutter's `ScaffoldMessenger`): one shows, the next waits until the shown one has gone, and its
    /// countdown starts only then.
    #[test]
    fn a_queue_shows_one_at_a_time() {
        let now = Instant::now();
        let mut manager = ToastManager::new(ToastMode::Queue);
        manager.push("a".into(), 1, Some(MS(4000)), now);
        manager.push("b".into(), 2, Some(MS(4000)), now);
        // (step, a shown, b shown)
        assert_eq!((shown(&manager, "a"), shown(&manager, "b")), (true, false));
        let expired = manager.advance(now + MS(4000));
        assert_eq!(expired, vec![ToastId::from("a")]);
        assert!(!shown(&manager, "b"), "b waits for a's exit");
        manager.remove(&"a".into(), now + MS(4200));
        assert!(shown(&manager, "b"), "then b shows");
        assert_eq!(manager.next_deadline(now + MS(4200)), Some(MS(4000)));
    }

    /// Each pause reason holds every countdown on its own; the countdown runs only once all are off.
    #[test]
    fn every_pause_reason_holds_the_countdown() {
        let reasons = [
            PauseReason::Hover,
            PauseReason::Focus,
            PauseReason::Hold,
            PauseReason::Hidden,
        ];
        for reason in reasons {
            let start = Instant::now();
            let mut manager = ToastManager::new(ToastMode::Stack);
            manager.push("a".into(), 1, Some(MS(1000)), start);
            manager.pause(reason, true, start + MS(400));
            manager.pause(PauseReason::Hover, true, start + MS(400));
            manager.pause(
                PauseReason::Hover,
                reason == PauseReason::Hover,
                start + MS(500),
            );
            assert!(manager.advance(start + MS(5000)).is_empty(), "{reason:?}");
            manager.pause(reason, false, start + MS(5000));
            assert_eq!(
                manager.next_deadline(start + MS(5000)),
                Some(MS(600)),
                "{reason:?}"
            );
        }
    }

    /// A persistent toast (no timeout) never expires; dismiss_all takes queued ones too.
    #[test]
    fn persistent_toasts_stay_until_closed() {
        let now = Instant::now();
        let mut manager = ToastManager::new(ToastMode::Queue);
        manager.push("a".into(), 1, None, now);
        manager.push("b".into(), 2, None, now);
        assert!(manager.advance(now + Duration::from_secs(3600)).is_empty());
        assert_eq!(manager.next_deadline(now), None);
        assert_eq!(
            manager.dismiss_all(ToastCloseReason::Dismissed),
            vec![ToastId::from("a"), ToastId::from("b")]
        );
        assert!(!manager.dismiss(&"a".into(), ToastCloseReason::Close, now));
    }

    /// gpui-kit `stack_geometry_anchors_newest_item_and_supports_variable_heights`.
    #[test]
    fn stack_geometry_anchors_newest_item_and_supports_variable_heights() {
        let heights = [px(40.), px(60.), px(80.)];
        let (collapsed, expanded, top) = stack_geometry(&heights, px(12.), px(12.), false);
        assert_eq!(collapsed, px(104.));
        assert_eq!(expanded, px(204.));
        assert_eq!(
            top,
            vec![(px(24.), px(164.)), (px(12.), px(92.)), (px(0.), px(0.))]
        );

        let (_, _, bottom) = stack_geometry(&heights, px(12.), px(12.), true);
        assert_eq!(
            bottom,
            vec![(px(40.), px(0.)), (px(32.), px(52.)), (px(24.), px(124.))]
        );

        let tall_behind = [px(180.), px(60.)];
        let (collapsed, _, top) = stack_geometry(&tall_behind, px(14.), px(14.), false);
        assert_eq!(collapsed, px(194.));
        assert_eq!(top[0].0, px(14.));
        assert!(top[0].0 + tall_behind[0] <= collapsed);
        assert_eq!(top[0].0 - top[1].0, px(14.));

        let (_, _, bottom) = stack_geometry(&tall_behind, px(14.), px(14.), true);
        assert!(bottom[0].0 >= px(0.));
        assert!(bottom[0].0 + tall_behind[0] <= collapsed);
        assert_eq!(
            (bottom[1].0 + tall_behind[1]) - (bottom[0].0 + tall_behind[0]),
            px(14.)
        );
    }

    /// Flutter `Dismissible`'s release rule, rows named after dismissible_test.dart's cases.
    #[test]
    fn swipe_end_follows_dismissible() {
        let size = px(100.);
        // (name, extent, along, across, expected)
        let rows = [
            (
                "drag past the threshold dismisses",
                px(50.),
                0.,
                0.,
                SwipeEnd::Dismiss,
            ),
            (
                "drag short of the threshold returns",
                px(30.),
                0.,
                0.,
                SwipeEnd::Back,
            ),
            ("fling dismisses", px(10.), 1000., 0., SwipeEnd::Dismiss),
            (
                "fling the other way returns",
                px(60.),
                -1000.,
                0.,
                SwipeEnd::Back,
            ),
            ("slow fling is a drag", px(10.), 600., 0., SwipeEnd::Back),
            (
                "diagonal fling is a drag",
                px(10.),
                900.,
                700.,
                SwipeEnd::Back,
            ),
            (
                "fling with no displacement is none",
                px(0.),
                2000.,
                0.,
                SwipeEnd::Back,
            ),
        ];
        for (name, extent, along, across, expected) in rows {
            assert_eq!(swipe_end(extent, size, along, across), expected, "{name}");
        }
    }
}
