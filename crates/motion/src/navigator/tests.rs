// Ported from flutter/flutter @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7): test cases of
// packages/flutter/test/widgets/navigator_test.dart, routes_test.dart, pop_scope_test.dart and
// packages/flutter/test/cupertino/route_test.dart, as table rows named after the Flutter test. Copyright 2014 The
// Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

use std::{any::TypeId, cell::RefCell, rc::Rc, time::Duration};

use futures_channel::oneshot;
use web_time::Instant;

use crate::{
    Error,
    hero::HeroScope,
    transitions::{self, PageTransition, PageTransitions, TextDirection},
};
use gpui::{
    AppContext, BackGestureEvent, BackGesturePhase, BackGestureSource, Context, Empty, IntoElement,
    MouseButton, NavigationDirection, TestAppContext, VisualTestContext, point, px,
};

use super::{
    BackGestureStyle, Navigator, NavigatorEvent, PopDisposition, Route, RouteRef, SwipeEdge,
    back::{BackAction, BackGesture, BackInput, BackRelease, animate_forward},
    element::{Stage, visible_routes},
    history::{Delivery, History, Lifecycle, LifecycleEvent, Payload},
};

mod a11y_focus;
mod back_shell;
mod transition_rows;
mod transition_shell;

fn route(name: &str) -> Route {
    Route::new(|_, _, _| Empty.into_any_element()).name(name.to_string())
}

/// `TestRoute` in routes_test.dart has no transition: its pop finalizes at once.
fn instant(name: &str) -> Route {
    route(name).transition_duration(Duration::ZERO, None)
}

#[test]
fn lifecycle_transitions() {
    use Lifecycle as L;
    use LifecycleEvent as E;
    // One row per (state, event); `None` rows are pairs Flutter asserts against.
    let rows: &[(&str, L, E, Option<L>)] = &[
        ("add_handle_add", L::Add, E::HandleAdd, Some(L::Adding)),
        ("adding_did_add", L::Adding, E::DidAdd, Some(L::Idle)),
        ("push_handle_push", L::Push, E::HandlePush, Some(L::Pushing)),
        (
            "push_replace_handle_push",
            L::PushReplace,
            E::HandlePush,
            Some(L::Pushing),
        ),
        (
            "replace_handle_push_is_idle",
            L::Replace,
            E::HandlePush,
            Some(L::Idle),
        ),
        ("pushing_push_done", L::Pushing, E::PushDone, Some(L::Idle)),
        ("idle_push_done_rejected", L::Idle, E::PushDone, None),
        ("idle_handle_add_rejected", L::Idle, E::HandleAdd, None),
        ("push_did_add_rejected", L::Push, E::DidAdd, None),
        (
            "pushing_handle_push_rejected",
            L::Pushing,
            E::HandlePush,
            None,
        ),
        (
            "popping_handle_pop_rejected",
            L::Popping,
            E::HandlePop,
            None,
        ),
        (
            "idle_handle_complete_rejected",
            L::Idle,
            E::HandleComplete,
            None,
        ),
        (
            "idle_handle_removal_rejected",
            L::Idle,
            E::HandleRemoval { installed: true },
            None,
        ),
        (
            "remove_removable_rejected",
            L::Remove { replaced: false },
            E::Removable,
            None,
        ),
        ("dispose_pop_rejected", L::Dispose, E::Pop, None),
        ("idle_pop", L::Idle, E::Pop, Some(L::Pop)),
        ("pushing_pop", L::Pushing, E::Pop, Some(L::Pop)),
        ("popping_pop_rejected", L::Popping, E::Pop, None),
        ("pop_handle_pop", L::Pop, E::HandlePop, Some(L::Popping)),
        (
            "idle_complete",
            L::Idle,
            E::Complete { replaced: false },
            Some(L::Complete { replaced: false }),
        ),
        (
            "pop_complete",
            L::Pop,
            E::Complete { replaced: true },
            Some(L::Complete { replaced: true }),
        ),
        (
            "remove_complete_ignored",
            L::Remove { replaced: false },
            E::Complete { replaced: false },
            None,
        ),
        (
            "popping_complete_ignored",
            L::Popping,
            E::Complete { replaced: false },
            None,
        ),
        (
            "complete_handle_complete",
            L::Complete { replaced: true },
            E::HandleComplete,
            Some(L::Remove { replaced: true }),
        ),
        (
            "remove_installed",
            L::Remove { replaced: false },
            E::HandleRemoval { installed: true },
            Some(L::Removing),
        ),
        (
            "remove_not_installed",
            L::Remove { replaced: false },
            E::HandleRemoval { installed: false },
            Some(L::Dispose),
        ),
        (
            "removing_removable",
            L::Removing,
            E::Removable,
            Some(L::Dispose),
        ),
        (
            "popping_finalize",
            L::Popping,
            E::Finalize,
            Some(L::Dispose),
        ),
        ("dispose_finalize_rejected", L::Dispose, E::Finalize, None),
        ("idle_handle_pop_rejected", L::Idle, E::HandlePop, None),
        ("add_handle_push_rejected", L::Add, E::HandlePush, None),
    ];
    for (name, state, event, next) in rows {
        assert_eq!(state.next(*event), *next, "{name}");
    }
}

#[test]
fn back_gesture_transitions() {
    use BackAction as A;
    use BackGesture as G;
    use BackInput as I;
    let r = super::RouteId(7);
    let top = Some((r, BackGestureStyle::Follow));
    let swipe = I::Start {
        progress: 0.25,
        swipe_edge: SwipeEdge::Left,
        button: false,
    };
    let key = I::Start {
        progress: 0.,
        swipe_edge: SwipeEdge::Left,
        button: true,
    };
    let tracking = G::Tracking {
        route: r,
        style: BackGestureStyle::Follow,
        progress: Some(super::BackGestureProgress {
            progress: 0.25,
            swipe_edge: SwipeEdge::Left,
        }),
    };
    let dragging = G::Tracking {
        route: r,
        style: BackGestureStyle::Follow,
        progress: None,
    };
    let end = |release, progress| A::End {
        route: r,
        style: BackGestureStyle::Follow,
        release,
        progress,
    };
    let tracked = Some(super::BackGestureProgress {
        progress: 0.25,
        swipe_edge: SwipeEdge::Left,
    });
    type Top = Option<(super::RouteId, BackGestureStyle)>;
    let rows: &[(&str, G, I, Top, G, A)] = &[
        (
            "key_press_is_a_button",
            G::Idle,
            key,
            top,
            G::Button,
            A::None,
        ),
        (
            "swipe_on_swipeable_route_tracks",
            G::Idle,
            swipe,
            top,
            tracking,
            A::Start {
                route: r,
                value: Some(0.75),
            },
        ),
        (
            "swipe_on_first_route_is_a_button",
            G::Idle,
            swipe,
            None,
            G::Button,
            A::None,
        ),
        (
            "drag_start_tracks",
            G::Idle,
            I::DragStart,
            top,
            dragging,
            A::Start {
                route: r,
                value: None,
            },
        ),
        (
            "drag_start_without_route_ignored",
            G::Idle,
            I::DragStart,
            None,
            G::Idle,
            A::None,
        ),
        (
            "update_sets_one_minus_progress",
            tracking,
            I::Update { progress: 0.25 },
            top,
            tracking,
            A::SetValue {
                route: r,
                value: 0.75,
            },
        ),
        (
            "drag_update_nudges",
            dragging,
            I::DragUpdate { delta: 0.1 },
            top,
            dragging,
            A::Nudge {
                route: r,
                delta: 0.1,
            },
        ),
        (
            "commit_ends",
            tracking,
            I::Commit,
            top,
            G::Idle,
            end(BackRelease::Commit, tracked),
        ),
        (
            "cancel_ends",
            tracking,
            I::Cancel,
            top,
            G::Idle,
            end(BackRelease::Cancel, tracked),
        ),
        (
            "drag_end_flings",
            dragging,
            I::DragEnd { velocity: 2. },
            top,
            G::Idle,
            end(BackRelease::Fling(2.), None),
        ),
        (
            "system_swipe_takes_over_the_edge_drag",
            dragging,
            swipe,
            None,
            tracking,
            A::SetValue {
                route: r,
                value: 0.75,
            },
        ),
        (
            "button_during_the_edge_drag_cancels_the_drag_then_presses",
            dragging,
            key,
            None,
            G::Idle,
            A::Restart {
                cancelled: Some((r, BackGestureStyle::Follow, None)),
            },
        ),
        (
            "system_swipe_ignores_drag_update",
            tracking,
            I::DragUpdate { delta: 0.1 },
            top,
            tracking,
            A::None,
        ),
        (
            "system_swipe_ignores_cancelled_drag",
            tracking,
            I::DragEnd { velocity: 0. },
            top,
            tracking,
            A::None,
        ),
        (
            "button_commit_maybe_pops",
            G::Button,
            I::Commit,
            top,
            G::Idle,
            A::MaybePop,
        ),
        (
            "button_cancel_does_nothing",
            G::Button,
            I::Cancel,
            top,
            G::Idle,
            A::None,
        ),
        (
            "a_start_after_a_lost_end_cancels_the_stale_gesture",
            tracking,
            swipe,
            top,
            G::Idle,
            A::Restart {
                cancelled: Some((r, BackGestureStyle::Follow, tracked)),
            },
        ),
        (
            "a_drag_start_after_a_lost_end_cancels_the_stale_drag",
            dragging,
            I::DragStart,
            top,
            G::Idle,
            A::Restart {
                cancelled: Some((r, BackGestureStyle::Follow, None)),
            },
        ),
        (
            "a_start_after_a_lost_button_commit_starts_afresh",
            G::Button,
            swipe,
            top,
            G::Idle,
            A::Restart { cancelled: None },
        ),
        (
            "button_ignores_updates",
            G::Button,
            I::Update { progress: 0.5 },
            top,
            G::Button,
            A::None,
        ),
        (
            "idle_commit_ignored",
            G::Idle,
            I::Commit,
            top,
            G::Idle,
            A::None,
        ),
    ];
    for (name, state, input, top, next, action) in rows {
        assert_eq!(state.next(*input, *top), (*next, *action), "{name}");
    }
}

#[test]
fn cupertino_drag_end_direction() {
    // `_CupertinoBackGestureController.dragEnd`: (is_current, is_active, release, value) → animate forward.
    let rows: &[(&str, bool, bool, BackRelease, f32, bool)] = &[
        // 'Snapped drags forwards and backwards should signal didStart/StopUserGesture': 100 of 800 px snaps back.
        (
            "short_slow_drag_snaps_back",
            true,
            true,
            BackRelease::Fling(0.),
            0.875,
            true,
        ),
        // ... and 500 of 800 px pops.
        (
            "long_slow_drag_pops",
            true,
            true,
            BackRelease::Fling(0.),
            0.375,
            false,
        ),
        (
            "fling_toward_back_pops",
            true,
            true,
            BackRelease::Fling(1.),
            0.9,
            false,
        ),
        (
            "fling_away_stays",
            true,
            true,
            BackRelease::Fling(-1.),
            0.2,
            true,
        ),
        (
            "slow_fling_uses_position",
            true,
            true,
            BackRelease::Fling(0.99),
            0.6,
            true,
        ),
        // 'Back swipe less than halfway is interrupted by route push': still in the stack, so it animates back on.
        (
            "interrupted_by_push_stays",
            false,
            true,
            BackRelease::Fling(5.),
            0.1,
            true,
        ),
        // 'Back swipe more than halfway is interrupted by route pop': gone from the stack, so it animates off.
        (
            "interrupted_by_pop_leaves",
            false,
            false,
            BackRelease::Fling(-5.),
            0.9,
            false,
        ),
        (
            "platform_commit_pops",
            true,
            true,
            BackRelease::Commit,
            0.9,
            false,
        ),
        (
            "platform_cancel_stays",
            true,
            true,
            BackRelease::Cancel,
            0.1,
            true,
        ),
    ];
    for (name, is_current, is_active, release, value, forward) in rows {
        assert_eq!(
            animate_forward(*is_current, *is_active, *release, *value),
            *forward,
            "{name}"
        );
    }
}

/// One step of a scenario.
enum Op {
    Push(&'static str),
    PushInstant(&'static str),
    /// Push a route whose `can_pop` is false.
    PushGuarded(&'static str),
    Pop(Option<&'static str>),
    MaybePop(Option<&'static str>),
    PushReplacement(&'static str, Option<&'static str>),
    PushAndRemoveUntil(&'static str, &'static str),
    Replace(&'static str, Route),
    RemoveRoute(&'static str, Option<&'static str>),
    RemoveBelow(&'static str, Option<&'static str>),
    PopUntil(&'static str),
    PopUntilNone,
    SetCanPop(&'static str, bool),
    StartUserGesture,
    Back(BackInput),
    Tick(u64),
    /// Every log since the last check: routes' lifecycle calls (`routes_test.dart`'s `results`).
    Trace(&'static [&'static str]),
    /// Observer events since the last check.
    Events(&'static [&'static str]),
    /// Present routes, bottom first.
    Stack(&'static [&'static str]),
    /// Pop callbacks since the last check: (did_pop, result).
    PopInvoked(&'static [(bool, Option<&'static str>)]),
    /// Results delivered to pushers since the last check.
    Results(&'static [(&'static str, Option<&'static str>)]),
    /// A route's (animation, secondary animation).
    Values(&'static str, f32, f32),
    Visible(&'static [(&'static str, Stage)]),
    Disposition(PopDisposition, bool),
    UserGesture(bool),
    /// Where a route's page paints its left edge on an 800 px wide navigator, within 1 px (Flutter's `getTopLeft`
    /// of a page at x 0, `moreOrLessEquals(x, epsilon: 1)`).
    PageX(&'static str, f32),
}

struct Harness {
    history: History,
    receivers: Vec<(&'static str, oneshot::Receiver<Option<Payload>>)>,
    events: Vec<String>,
    pop_invoked: Vec<(bool, Option<String>)>,
    results: Vec<(&'static str, Option<String>)>,
    /// The frame clock: the time of the last frame.
    now: Instant,
}

fn text(result: &Option<Payload>) -> Option<String> {
    result
        .as_ref()
        .and_then(|result| result.downcast_ref::<&str>())
        .map(|result| result.to_string())
}

fn name(route: &Option<RouteRef>) -> String {
    route
        .as_ref()
        .and_then(|route| route.name.as_ref())
        .map_or_else(|| "null".into(), |name| name.to_string())
}

/// Flutter's observer calls; the transition events are ours, so Flutter's rows don't have them.
fn describe(event: &NavigatorEvent) -> Option<String> {
    let some = |route: &RouteRef| name(&Some(route.clone()));
    Some(match event {
        NavigatorEvent::DidPush { route, previous } => {
            format!("didPush {} {}", some(route), name(previous))
        }
        NavigatorEvent::DidPop { route, previous } => {
            format!("didPop {} {}", some(route), name(previous))
        }
        NavigatorEvent::DidRemove { route, previous } => {
            format!("didRemove {} {}", some(route), name(previous))
        }
        NavigatorEvent::DidReplace { new, old } => {
            format!("didReplace {} {}", some(new), name(old))
        }
        NavigatorEvent::DidChangeTop { top, previous } => {
            format!("didChangeTop {} {}", some(top), name(previous))
        }
        NavigatorEvent::DidStartUserGesture { route, previous } => {
            format!("didStartUserGesture {} {}", some(route), name(previous))
        }
        NavigatorEvent::DidStopUserGesture => "didStopUserGesture".into(),
        NavigatorEvent::TransitionStarted { .. }
        | NavigatorEvent::TransitionEnded { .. }
        | NavigatorEvent::GestureCancelled { .. } => return None,
    })
}

impl Harness {
    fn new(initial: &[&'static str]) -> Self {
        let mut history = History::new(PageTransitions::FALLBACK);
        history.add_initial(initial.iter().map(|name| route(name)));
        let mut harness = Self {
            history,
            receivers: Vec::new(),
            events: Vec::new(),
            pop_invoked: Vec::new(),
            results: Vec::new(),
            now: Instant::now(),
        };
        harness.deliver();
        harness
    }

    fn id(&self, name: &str) -> super::RouteId {
        let found = self
            .history
            .entries
            .iter()
            .find(|entry| entry.route.name.as_deref() == Some(name))
            .map(|entry| entry.id);
        found.expect("the row names a route in the history")
    }

    fn push(&mut self, name: &'static str, route: Route) {
        let (sender, receiver) = oneshot::channel();
        self.history.push(route, TypeId::of::<&str>(), sender);
        self.receivers.push((name, receiver));
    }

    /// Runs effects as the shell does, and collects results that arrived.
    fn deliver(&mut self) {
        self.events
            .extend(self.history.take_events().iter().filter_map(describe));
        for delivery in self.history.take_effects() {
            match delivery {
                Delivery::Popped {
                    result, completer, ..
                } => {
                    self.pop_invoked.push((true, text(&result)));
                    if let Some(completer) = completer {
                        let _ = completer.send(result);
                    }
                }
                Delivery::PopVetoed { result, .. } => self.pop_invoked.push((false, text(&result))),
                Delivery::Completed { result, completer } => {
                    if let Some(completer) = completer {
                        let _ = completer.send(result);
                    }
                }
            }
        }
        let mut pending = Vec::new();
        for (name, mut receiver) in std::mem::take(&mut self.receivers) {
            match receiver.try_recv() {
                Ok(Some(result)) => self.results.push((name, text(&result))),
                Ok(None) => pending.push((name, receiver)),
                Err(_) => self.results.push((name, None)),
            }
        }
        self.receivers = pending;
    }

    fn apply(&mut self, row: &str, op: Op) {
        let result = |r: Option<&'static str>| r.map(|r| Box::new(r) as Payload);
        match op {
            Op::Push(name) => self.push(name, route(name)),
            Op::PushInstant(name) => self.push(name, instant(name)),
            Op::PushGuarded(name) => self.push(name, route(name).can_pop(false)),
            Op::Pop(r) => self.history.pop(result(r)).expect("pop"),
            Op::MaybePop(r) => {
                self.history.maybe_pop(result(r)).expect("maybe_pop");
            }
            Op::PushReplacement(name, r) => {
                let (sender, receiver) = oneshot::channel();
                self.history
                    .push_replacement(route(name), TypeId::of::<&str>(), sender, result(r))
                    .expect("push_replacement");
                self.receivers.push((name, receiver));
            }
            Op::PushAndRemoveUntil(name, keep) => {
                let (sender, receiver) = oneshot::channel();
                self.history.push_and_remove_until(
                    route(name),
                    TypeId::of::<&str>(),
                    sender,
                    |r: &RouteRef| r.name.as_deref() == Some(keep),
                );
                self.receivers.push((name, receiver));
            }
            Op::Replace(old, new) => {
                let new_name: &'static str = new.name.clone().map_or("", |n| n.to_string().leak());
                let (sender, receiver) = oneshot::channel();
                let old = self.id(old);
                self.history
                    .replace(old, new, TypeId::of::<&str>(), sender)
                    .expect("replace");
                self.receivers.push((new_name, receiver));
            }
            Op::RemoveRoute(name, r) => {
                let id = self.id(name);
                self.history
                    .remove_route(id, result(r))
                    .expect("remove_route");
            }
            Op::RemoveBelow(name, r) => {
                let id = self.id(name);
                self.history
                    .remove_route_below(id, result(r))
                    .expect("remove_route_below");
            }
            Op::PopUntil(name) => self.history.pop_until(|r| r.name.as_deref() == Some(name)),
            Op::PopUntilNone => self.history.pop_until(|_| false),
            Op::SetCanPop(name, can_pop) => {
                let id = self.id(name);
                self.history.set_can_pop(id, can_pop).expect("set_can_pop");
            }
            Op::StartUserGesture => self.history.did_start_user_gesture(),
            Op::Back(input) => self.history.back(input),
            Op::Tick(ms) => {
                // A frame now (time zero of the runs that just started, Flutter's `pump()`), then frames of 10 ms,
                // as a display would tick.
                self.history.tick(self.now);
                self.history.observe_directions();
                let mut left = ms;
                while left > 0 {
                    let step = left.min(10);
                    self.now += Duration::from_millis(step);
                    self.history.tick(self.now);
                    self.history.observe_directions();
                    left -= step;
                }
            }
            Op::Trace(expected) => {
                assert_eq!(
                    std::mem::take(&mut self.history.trace),
                    *expected,
                    "{row}: trace"
                );
            }
            Op::Events(expected) => {
                assert_eq!(std::mem::take(&mut self.events), *expected, "{row}: events");
            }
            Op::Stack(expected) => {
                let stack: Vec<String> = self
                    .history
                    .entries
                    .iter()
                    .filter(|entry| entry.state.is_present())
                    .map(|entry| self.history.name_of(entry.id))
                    .collect();
                assert_eq!(stack, *expected, "{row}: stack");
            }
            Op::PopInvoked(expected) => {
                let expected: Vec<(bool, Option<String>)> = expected
                    .iter()
                    .map(|(did, r)| (*did, r.map(str::to_string)))
                    .collect();
                assert_eq!(
                    std::mem::take(&mut self.pop_invoked),
                    expected,
                    "{row}: pop invoked"
                );
            }
            Op::Results(expected) => {
                let expected: Vec<(&str, Option<String>)> = expected
                    .iter()
                    .map(|(n, r)| (*n, r.map(str::to_string)))
                    .collect();
                assert_eq!(
                    std::mem::take(&mut self.results),
                    expected,
                    "{row}: results"
                );
            }
            Op::Values(name, animation, secondary) => {
                let index = self
                    .history
                    .entries
                    .iter()
                    .position(|entry| entry.route.name.as_deref() == Some(name))
                    .expect("the row names a route in the history");
                let entry = &self.history.entries[index];
                let actual = (
                    entry.controller.as_ref().map_or(0., |c| c.value() as f32),
                    self.history.route_animation(entry.secondary).value,
                );
                assert!(
                    (actual.0 - animation).abs() < 1e-3 && (actual.1 - secondary).abs() < 1e-3,
                    "{row}: {name} values {actual:?}, expected ({animation}, {secondary})"
                );
            }
            Op::Visible(expected) => {
                let visible: Vec<(String, Stage)> = visible_routes(&self.history)
                    .into_iter()
                    .map(|(i, stage)| (self.history.name_of(self.history.entries[i].id), stage))
                    .collect();
                let expected: Vec<(String, Stage)> =
                    expected.iter().map(|(n, s)| (n.to_string(), *s)).collect();
                assert_eq!(visible, expected, "{row}: visible");
            }
            Op::Disposition(disposition, handles_back) => {
                let top = self.history.last_present().expect("a route");
                assert_eq!(
                    self.history.pop_disposition(top),
                    disposition,
                    "{row}: disposition"
                );
                assert_eq!(
                    self.history.handles_back(),
                    handles_back,
                    "{row}: handles back"
                );
            }
            Op::UserGesture(expected) => {
                assert_eq!(
                    self.history.user_gesture_in_progress(),
                    expected,
                    "{row}: user gesture"
                );
            }
            Op::PageX(name, expected) => {
                let index = self
                    .history
                    .entries
                    .iter()
                    .position(|entry| entry.route.name.as_deref() == Some(name))
                    .expect("the row names a route in the history");
                let context = self.history.route_context(
                    index,
                    TextDirection::Ltr,
                    gpui::WeakEntity::new_invalid(),
                    HeroScope::detached(self.history.entries[index].id),
                );
                let transition = self.history.entries[index]
                    .transition
                    .builtin()
                    .expect("a built-in transition");
                let page = gpui::size(px(800.), px(600.));
                let x = f32::from(
                    transitions::frame(transition, &context, page)
                        .transform
                        .translation
                        .x,
                );
                assert!(
                    (x - expected).abs() <= 1.,
                    "{row}: {name} at x {x}, expected {expected}"
                );
            }
        }
        self.deliver();
    }
}

fn swipe(progress: f32) -> BackInput {
    BackInput::Start {
        progress,
        swipe_edge: SwipeEdge::Left,
        button: false,
    }
}

const KEY: BackInput = BackInput::Start {
    progress: 0.,
    swipe_edge: SwipeEdge::Left,
    button: true,
};

/// A drag by `px` of an 800 px wide screen (the Flutter test surface).
fn drag(px: f32) -> BackInput {
    BackInput::DragUpdate { delta: px / 800. }
}

#[test]
fn navigator_scenarios() {
    use Op::*;
    use Stage::{Offstage, Onstage};
    let rows: Vec<(&str, &[&'static str], Vec<Op>)> = vec![
        // navigator_test.dart
        (
            "Push and pop should trigger the observers",
            &["/"],
            vec![
                Events(&["didPush / null", "didChangeTop / null"]),
                Push("/A"),
                Tick(1000),
                Events(&["didPush /A /", "didChangeTop /A /"]),
                Pop(None),
                Tick(1000),
                Events(&["didPop /A /", "didChangeTop / /A"]),
                Stack(&["/"]),
            ],
        ),
        (
            "initial route trigger observer in the right order",
            &["/", "/A", "/A/B"],
            vec![Events(&[
                "didPush / null",
                "didPush /A /",
                "didPush /A/B /A",
                "didChangeTop /A/B null",
            ])],
        ),
        (
            "Popping immediately after pushing doesn't crash",
            &["/"],
            vec![
                Events(&["didPush / null", "didChangeTop / null"]),
                Push("/A"),
                Pop(None),
                Events(&[
                    "didPush /A /",
                    "didChangeTop /A /",
                    "didPop /A /",
                    "didChangeTop / /A",
                ]),
                Tick(1000),
                Stack(&["/"]),
                Visible(&[("/", Onstage)]),
            ],
        ),
        (
            "pushReplacement correctly reports didReplace to the observer",
            &["/", "/A", "/A/B"],
            vec![
                Events(&[
                    "didPush / null",
                    "didPush /A /",
                    "didPush /A/B /A",
                    "didChangeTop /A/B null",
                ]),
                PopUntil("/"),
                PushReplacement("/C", None),
                Events(&[
                    "didPop /A/B /A",
                    "didChangeTop /A /A/B",
                    "didPop /A /",
                    "didChangeTop / /A",
                    "didReplace /C /",
                    "didChangeTop /C /",
                ]),
                Tick(1000),
                Stack(&["/C"]),
                Visible(&[("/C", Onstage)]),
            ],
        ),
        (
            "Able to pop all routes",
            &["/", "/A", "/A/B"],
            vec![PopUntilNone, Tick(1000), Stack(&[])],
        ),
        (
            "removeRoute",
            &["/"],
            vec![
                Push("/A"),
                Tick(1000),
                Push("/B"),
                Tick(1000),
                Stack(&["/", "/A", "/B"]),
                Events(&[
                    "didPush / null",
                    "didChangeTop / null",
                    "didPush /A /",
                    "didChangeTop /A /",
                    "didPush /B /A",
                    "didChangeTop /B /A",
                ]),
                RemoveRoute("/B", None),
                Stack(&["/", "/A"]),
                Events(&["didRemove /B /A", "didChangeTop /A /B"]),
                RemoveRoute("/A", None),
                Stack(&["/"]),
                Events(&["didRemove /A /", "didChangeTop / /A"]),
            ],
        ),
        (
            "remove a route whose value is awaited",
            &["/"],
            vec![
                Push("/A"),
                Tick(1000),
                RemoveRoute("/A", Some("B")),
                Results(&[("/A", Some("B"))]),
            ],
        ),
        (
            "remove route below an other one whose value is awaited",
            &["/"],
            vec![
                Push("/A"),
                Tick(1000),
                Push("/B"),
                RemoveBelow("/B", Some("A")),
                Results(&[("/A", Some("A"))]),
                Stack(&["/", "/B"]),
            ],
        ),
        (
            "replace route by an other whose value is awaited",
            &["/"],
            vec![
                Push("/A"),
                Tick(1000),
                Replace("/A", route("/B")),
                Results(&[("/A", None)]),
                Stack(&["/", "/B"]),
            ],
        ),
        (
            "push route and remove until where routes values are awaited",
            &["/"],
            vec![
                Push("/A"),
                Tick(1000),
                Push("/B"),
                Tick(1000),
                PushAndRemoveUntil("/C", "/"),
                Results(&[("/A", None), ("/B", None)]),
                Stack(&["/", "/C"]),
            ],
        ),
        (
            "Navigator.pop returns the result to the pusher",
            &["/"],
            vec![
                Push("/A"),
                Tick(1000),
                Pop(Some("A")),
                Tick(1000),
                Results(&[("/A", Some("A"))]),
            ],
        ),
        (
            "didStartUserGesture observable",
            &["/"],
            vec![
                Push("/A"),
                Tick(1000),
                Events(&[
                    "didPush / null",
                    "didChangeTop / null",
                    "didPush /A /",
                    "didChangeTop /A /",
                ]),
                StartUserGesture,
                Events(&["didStartUserGesture /A /"]),
            ],
        ),
        (
            "secondary animation is triggered when pop initial route",
            &["/", "/a"],
            vec![
                Values("/", 1., 1.),
                Pop(None),
                Tick(30),
                Values("/", 1., 0.9),
                Values("/a", 0.9, 0.),
                Tick(1000),
                Values("/", 1., 0.),
            ],
        ),
        (
            "secondary animation is kDismissed when next route finishes pop",
            &["home"],
            vec![
                Push("Page One"),
                Tick(1000),
                Values("Page One", 1., 0.),
                Push("Page Two"),
                Tick(1000),
                Values("Page One", 1., 1.),
                Values("Page Two", 1., 0.),
                Pop(None),
                Tick(100),
                Values("Page One", 1., 2. / 3.),
                Tick(1000),
                Values("Page One", 1., 0.),
            ],
        ),
        (
            "secondary animation is kDismissed when next route is removed",
            &["home"],
            vec![
                Push("Page One"),
                Tick(1000),
                Push("Page Two"),
                Tick(1000),
                Values("Page One", 1., 1.),
                RemoveRoute("Page Two", None),
                Values("Page One", 1., 0.),
            ],
        ),
        (
            "reverseTransitionDuration defaults to 300ms",
            &["/"],
            vec![
                Push("Page Two"),
                Tick(1000),
                Pop(None),
                Tick(150),
                Visible(&[("/", Onstage), ("Page Two", Onstage)]),
                Tick(151),
                Visible(&[("/", Onstage)]),
            ],
        ),
        (
            "initial routes below opaque route are offstage",
            &["/", "/a", "/a/b"],
            vec![
                Visible(&[("/", Offstage), ("/a", Offstage), ("/a/b", Onstage)]),
                Pop(None),
                Tick(1000),
                Visible(&[("/", Offstage), ("/a", Onstage)]),
            ],
        ),
        (
            "OverlayEntry of topmost route is set to opaque after Push",
            &["/"],
            vec![
                Push("/A"),
                Visible(&[("/", Onstage), ("/A", Onstage)]),
                Tick(1000),
                Visible(&[("/", Offstage), ("/A", Onstage)]),
            ],
        ),
        (
            "OverlayEntry of topmost route is set to opaque after Replace",
            &["/", "/A", "/A/B"],
            vec![
                Replace("/A", route("/C")),
                Visible(&[("/", Offstage), ("/C", Offstage), ("/A/B", Onstage)]),
                Pop(None),
                Tick(1000),
                Visible(&[("/", Offstage), ("/C", Onstage)]),
            ],
        ),
        // pop_scope_test.dart
        (
            "toggling canPop on root route allows/prevents backs",
            &["/"],
            vec![
                SetCanPop("/", false),
                Disposition(PopDisposition::DoNotPop, true),
                SetCanPop("/", true),
                Disposition(PopDisposition::Bubble, false),
            ],
        ),
        (
            "pop scope can receive result",
            &["/"],
            vec![
                SetCanPop("/", false),
                MaybePop(Some("popped")),
                PopInvoked(&[(false, Some("popped"))]),
                Stack(&["/"]),
            ],
        ),
        (
            "toggling canPop on secondary route allows/prevents backs",
            &["/"],
            vec![
                Disposition(PopDisposition::Bubble, false),
                Push("/one"),
                Tick(1000),
                Disposition(PopDisposition::Pop, true),
                // When canPop is true, can use pop to go back.
                MaybePop(None),
                Tick(1000),
                PopInvoked(&[(true, None)]),
                Stack(&["/"]),
                Disposition(PopDisposition::Bubble, false),
                Push("/one"),
                Tick(1000),
                // When canPop is true, can use system back to go back.
                Back(KEY),
                Back(BackInput::Commit),
                Tick(1000),
                PopInvoked(&[(true, None)]),
                Stack(&["/"]),
                PushGuarded("/one"),
                Tick(1000),
                Disposition(PopDisposition::DoNotPop, true),
                // When canPop is false, can't use pop to go back.
                MaybePop(None),
                Tick(1000),
                PopInvoked(&[(false, None)]),
                // When canPop is false, can't use system back to go back.
                Back(KEY),
                Back(BackInput::Commit),
                PopInvoked(&[(false, None)]),
                Stack(&["/", "/one"]),
                // Toggle canPop back to true and back works again.
                SetCanPop("/one", true),
                MaybePop(None),
                Tick(1000),
                PopInvoked(&[(true, None)]),
                Stack(&["/"]),
            ],
        ),
        // cupertino/route_test.dart
        (
            "Snapped drags forwards and backwards should signal didStart/StopUserGesture",
            &["1"],
            vec![
                Push("2"),
                Tick(1000),
                Events(&[
                    "didPush 1 null",
                    "didChangeTop 1 null",
                    "didPush 2 1",
                    "didChangeTop 2 1",
                ]),
                Back(BackInput::DragStart),
                Back(drag(100.)),
                Events(&["didStartUserGesture 2 1"]),
                Values("2", 0.875, 0.),
                Values("1", 1., 0.875),
                Back(BackInput::DragEnd { velocity: 0. }),
                UserGesture(true),
                // Didn't drag far enough to snap into dismissing this route.
                Tick(351),
                Values("2", 1., 0.),
                UserGesture(false),
                Events(&["didStopUserGesture"]),
                Back(BackInput::DragStart),
                Back(drag(500.)),
                Back(BackInput::DragEnd { velocity: 0. }),
                Values("2", 0.375, 0.),
                UserGesture(true),
                Events(&["didStartUserGesture 2 1", "didPop 2 1", "didChangeTop 1 2"]),
                // Did go far enough to snap out of this route.
                Tick(351),
                Stack(&["1"]),
                Visible(&[("1", Onstage)]),
                UserGesture(false),
                Events(&["didStopUserGesture"]),
            ],
        ),
        (
            // Page 2's left edge is 800 * (1 - value), page 1's is -800 / 3 * page 2's value (Flutter: -100 and 500,
            // then -61 and 614, then -26 and 721, each ±1 px).
            "Pop gesture snapping is not linear",
            &["1"],
            vec![
                Push("2"),
                Tick(1000),
                Back(BackInput::DragStart),
                Back(drag(500.)),
                Back(BackInput::DragEnd { velocity: 0. }),
                Values("2", 0.375, 0.),
                Values("1", 1., 0.375),
                UserGesture(true),
                Tick(50),
                Values("2", 0.2325, 0.),
                Values("1", 1., 0.2325),
                // Rate of change is slowing down.
                Tick(50),
                Values("2", 0.0988, 0.),
                Values("1", 1., 0.0988),
                Tick(300),
                UserGesture(false),
                Stack(&["1"]),
            ],
        ),
        (
            "test edge swipe then drop back at ending point works",
            &["/"],
            vec![
                Push("/next"),
                Tick(1000),
                Events(&[
                    "didPush / null",
                    "didChangeTop / null",
                    "didPush /next /",
                    "didChangeTop /next /",
                ]),
                Back(BackInput::DragStart),
                Back(drag(800.)),
                Events(&["didStartUserGesture /next /"]),
                Back(BackInput::DragEnd { velocity: 0. }),
                Stack(&["/"]),
                Visible(&[("/", Onstage)]),
                Events(&[
                    "didPop /next /",
                    "didChangeTop / /next",
                    "didStopUserGesture",
                ]),
            ],
        ),
        (
            "Back swipe less than halfway is interrupted by route pop",
            &["Page 1"],
            vec![
                Push("Page 2"),
                Tick(1000),
                Back(BackInput::DragStart),
                Back(drag(100.)),
                Values("Page 2", 0.875, 0.),
                // Programmatically pop and observe that Page 2 was popped as if there were no back gesture.
                Pop(None),
                Tick(1000),
                Stack(&["Page 1"]),
                Visible(&[("Page 1", Onstage)]),
                Values("Page 1", 1., 0.),
                Back(BackInput::DragEnd { velocity: 0. }),
                UserGesture(false),
            ],
        ),
        (
            "Back swipe less than halfway is interrupted by route push",
            &["Page 1"],
            vec![
                Push("Page 2"),
                Tick(1000),
                Back(BackInput::DragStart),
                Back(drag(100.)),
                Push("Page 3"),
                Back(BackInput::DragEnd { velocity: 0. }),
                Tick(1000),
                Stack(&["Page 1", "Page 2", "Page 3"]),
                Values("Page 2", 1., 1.),
                Visible(&[
                    ("Page 1", Offstage),
                    ("Page 2", Offstage),
                    ("Page 3", Onstage),
                ]),
                UserGesture(false),
            ],
        ),
        (
            "fling toward back pops from any position",
            &["1"],
            vec![
                Push("2"),
                Tick(1000),
                Back(BackInput::DragStart),
                Back(drag(80.)),
                Back(BackInput::DragEnd { velocity: 1.5 }),
                Stack(&["1"]),
                Tick(351),
                Visible(&[("1", Onstage)]),
            ],
        ),
        (
            "back gesture is not offered on the first route",
            &["1"],
            vec![
                Back(BackInput::DragStart),
                Back(drag(100.)),
                UserGesture(false),
                Values("1", 1., 0.),
            ],
        ),
        // A system edge swipe (iOS) on a Follow route: the page follows 1 - progress; the platform's commit pops in
        // 350 ms, its cancel returns.
        (
            "system swipe follows progress and commits",
            &["1"],
            vec![
                Push("2"),
                Tick(1000),
                Back(swipe(0.)),
                Back(BackInput::Update { progress: 0.3 }),
                Values("2", 0.7, 0.),
                Back(BackInput::Commit),
                Tick(175),
                // Cupertino's release curve, `fastEaseInToSlowEaseOut`, is 94% of the way at half time.
                Values("2", 0.0404, 0.),
                Tick(176),
                Stack(&["1"]),
                Visible(&[("1", Onstage)]),
            ],
        ),
        (
            "system swipe cancel returns the page",
            &["1"],
            vec![
                Push("2"),
                Tick(1000),
                Back(swipe(0.)),
                Back(BackInput::Update { progress: 0.6 }),
                Back(BackInput::Cancel),
                UserGesture(true),
                Tick(351),
                Values("2", 1., 0.),
                Stack(&["1", "2"]),
                UserGesture(false),
            ],
        ),
    ];
    for (row, initial, ops) in rows {
        let mut harness = Harness::new(initial);
        for op in ops {
            harness.apply(row, op);
        }
    }
}

#[test]
fn routes_test_lifecycle_traces() {
    // routes_test.dart's `runNavigatorTest` expectations, before and after its extra pump, concatenated.
    use Op::*;
    let rows: Vec<(&str, &str, Vec<Op>)> = vec![
        (
            "Route management - push, replace, pop sequence",
            "initial",
            vec![
                Trace(&[
                    "initial: install",
                    "initial: didAdd",
                    "initial: didChangeNext null",
                ]),
                PushInstant("second"),
                Trace(&[
                    "second: install",
                    "second: didPush",
                    "second: didChangeNext null",
                    "initial: didChangeNext second",
                ]),
                PushInstant("third"),
                Trace(&[
                    "third: install",
                    "third: didPush",
                    "third: didChangeNext null",
                    "second: didChangeNext third",
                ]),
                Replace("second", instant("two")),
                Trace(&[
                    "two: install",
                    "two: didReplace second",
                    "two: didChangeNext third",
                    "initial: didChangeNext two",
                    "second: dispose",
                ]),
                Pop(Some("hello")),
                Trace(&[
                    "third: didPop hello",
                    "two: didPopNext third",
                    "third: dispose",
                ]),
                Pop(Some("good bye")),
                Trace(&[
                    "two: didPop good bye",
                    "initial: didPopNext two",
                    "two: dispose",
                ]),
            ],
        ),
        (
            "Route management - push, remove, pop",
            "first",
            vec![
                Trace(&[
                    "first: install",
                    "first: didAdd",
                    "first: didChangeNext null",
                ]),
                PushInstant("second"),
                Trace(&[
                    "second: install",
                    "second: didPush",
                    "second: didChangeNext null",
                    "first: didChangeNext second",
                ]),
                PushInstant("third"),
                Trace(&[
                    "third: install",
                    "third: didPush",
                    "third: didChangeNext null",
                    "second: didChangeNext third",
                ]),
                RemoveBelow("second", None),
                Trace(&["first: dispose"]),
                Pop(Some("good bye")),
                Trace(&[
                    "third: didPop good bye",
                    "second: didPopNext third",
                    "third: dispose",
                ]),
                PushInstant("three"),
                Trace(&[
                    "three: install",
                    "three: didPush",
                    "three: didChangeNext null",
                    "second: didChangeNext three",
                ]),
                PushInstant("four"),
                Trace(&[
                    "four: install",
                    "four: didPush",
                    "four: didChangeNext null",
                    "three: didChangeNext four",
                ]),
                RemoveBelow("four", None),
                Trace(&["second: didChangeNext four", "three: dispose"]),
                Pop(Some("the end")),
                Trace(&[
                    "four: didPop the end",
                    "second: didPopNext four",
                    "four: dispose",
                ]),
            ],
        ),
        (
            "Route management - push, replace, popUntil",
            "A",
            vec![
                Trace(&["A: install", "A: didAdd", "A: didChangeNext null"]),
                PushInstant("B"),
                Trace(&[
                    "B: install",
                    "B: didPush",
                    "B: didChangeNext null",
                    "A: didChangeNext B",
                ]),
                PushInstant("C"),
                Trace(&[
                    "C: install",
                    "C: didPush",
                    "C: didChangeNext null",
                    "B: didChangeNext C",
                ]),
                // `replaceRouteBelow(anchorRoute: C, newRoute: b)` is `replace(oldRoute: B, newRoute: b)`.
                Replace("B", instant("b")),
                Trace(&[
                    "b: install",
                    "b: didReplace B",
                    "b: didChangeNext C",
                    "A: didChangeNext b",
                    "B: dispose",
                ]),
                PopUntil("b"),
                Trace(&["C: didPop null", "b: didPopNext C", "C: dispose"]),
            ],
        ),
    ];
    for (row, initial, ops) in rows {
        let mut history = History::new(PageTransitions::FALLBACK);
        history.add_initial([instant(initial)]);
        let mut harness = Harness {
            history,
            receivers: Vec::new(),
            events: Vec::new(),
            pop_invoked: Vec::new(),
            results: Vec::new(),
            now: Instant::now(),
        };
        for op in ops {
            harness.apply(row, op);
        }
    }
}

#[test]
fn a_pop_with_the_wrong_result_type_is_refused() {
    // navigator_test.dart 'Navigator.pop throws FlutterError when popped with mismatched type' and its maybePop twin.
    let mut harness = Harness::new(&["/"]);
    harness.push("/A", route("/A"));
    harness.apply("settle", Op::Tick(1000));
    let wrong = || Some(Box::new(42_u32) as Payload);
    assert!(matches!(
        harness.history.pop(wrong()),
        Err(Error::ResultType { .. })
    ));
    assert!(matches!(
        harness.history.maybe_pop(wrong()),
        Err(Error::ResultType { .. })
    ));
    assert_eq!(harness.history.entries.len(), 2);
}

#[test]
fn reduce_motion_runs_transitions_at_five_percent() {
    // `AnimationBehavior.normal` under `disableAnimations`: 300 ms becomes 15 ms.
    let mut harness = Harness::new(&["/"]);
    harness.history.set_reduce_motion(true);
    harness.push("/A", route("/A"));
    harness.apply("reduce motion", Op::Tick(16));
    harness.apply("reduce motion", Op::Values("/A", 1., 0.));
}

// The shell, through GPUI's test platform.

struct Shell {
    navigator: gpui::Entity<Navigator>,
}

impl gpui::Render for Shell {
    fn render(&mut self, _: &mut gpui::Window, _: &mut Context<Self>) -> impl IntoElement {
        self.navigator.clone()
    }
}

fn open(cx: &mut TestAppContext) -> (gpui::Entity<Navigator>, VisualTestContext) {
    let (shell, cx) = cx.add_window_view(|_, cx| Shell {
        navigator: cx.new(|cx| Navigator::new([route("/")], cx)),
    });
    let navigator = shell.read_with(&cx, |shell, _| shell.navigator.clone());
    (navigator, cx)
}

/// Draws frames until the routes stop moving.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..100 {
        cx.advance_clock(Duration::from_millis(16));
        cx.run_until_parked_with_frame();
        let frames = cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        cx.run_until_parked_with_frame();
        if frames == 0 {
            return;
        }
    }
}

/// The future's output if it is ready now.
fn ready<F: std::future::Future + Unpin>(mut future: F) -> Option<F::Output> {
    let mut task = std::task::Context::from_waker(std::task::Waker::noop());
    match std::pin::Pin::new(&mut future).poll(&mut task) {
        std::task::Poll::Ready(output) => Some(output),
        std::task::Poll::Pending => None,
    }
}

fn back(cx: &mut VisualTestContext, phase: BackGesturePhase, source: BackGestureSource) -> bool {
    cx.update(|window, cx| {
        window
            .dispatch_event(
                gpui::InputEvent::to_platform_input(BackGestureEvent::new(
                    phase,
                    point(px(0.), px(100.)),
                    0.,
                    source,
                )),
                cx,
            )
            .default_prevented
    })
}

#[gpui::test]
fn back_key_pops_and_returns_the_result(cx: &mut TestAppContext) {
    let (navigator, ref mut cx) = open(cx);
    let invoked = Rc::new(RefCell::new(Vec::new()));
    let popped = cx.update(|window, cx| {
        let invoked = invoked.clone();
        navigator.update(cx, |navigator, cx| {
            navigator.push::<&str>(
                route("/A").on_pop_invoked(move |pop, _, _| {
                    invoked.borrow_mut().push((
                        pop.did_pop,
                        pop.result.and_then(|r| r.downcast_ref::<&str>()).copied(),
                    ))
                }),
                window,
                cx,
            )
        })
    });
    settle(cx);
    assert!(
        back(cx, BackGesturePhase::Started, BackGestureSource::Key),
        "the navigator claims back"
    );
    back(cx, BackGesturePhase::Committed, BackGestureSource::Key);
    settle(cx);
    assert_eq!(navigator.read_with(cx, |n, _| n.routes().len()), 1);
    assert_eq!(*invoked.borrow(), [(true, None)]);
    assert_eq!(ready(popped), Some(None));
    // On the first route, back is the platform's.
    assert!(!back(cx, BackGesturePhase::Started, BackGestureSource::Key));
}

#[gpui::test]
fn a_page_result_reaches_the_pusher(cx: &mut TestAppContext) {
    let (navigator, ref mut cx) = open(cx);
    let popped = cx.update(|window, cx| {
        navigator.update(cx, |n, cx| n.push::<u32>(route("/pick"), window, cx))
    });
    settle(cx);
    cx.update(|window, cx| navigator.update(cx, |n, cx| n.pop_with(7_u32, window, cx)))
        .expect("pop");
    settle(cx);
    assert_eq!(ready(popped), Some(Some(7)));
}

#[gpui::test]
fn mouse_back_button_and_back_action_pop(cx: &mut TestAppContext) {
    let (navigator, ref mut cx) = open(cx);
    for _ in 0..2 {
        cx.update(|window, cx| {
            navigator.update(cx, |n, cx| drop(n.push::<()>(route("/A"), window, cx)))
        });
    }
    settle(cx);
    cx.simulate_mouse_down(
        point(px(10.), px(10.)),
        MouseButton::Navigate(NavigationDirection::Back),
        Default::default(),
    );
    settle(cx);
    assert_eq!(navigator.read_with(cx, |n, _| n.routes().len()), 2);
    cx.update(|window, cx| {
        navigator.update(cx, |n, cx| window.focus(&n.focus, cx));
        window.dispatch_action(Box::new(super::Back), cx);
    });
    settle(cx);
    assert_eq!(navigator.read_with(cx, |n, _| n.routes().len()), 1);
}

/// The platform hears whether the navigator handles back (`setFrameworkHandlesBack`): one row per step, in order.
#[gpui::test]
fn the_platform_hears_whether_the_navigator_handles_back(cx: &mut TestAppContext) {
    let (navigator, ref mut cx) = open(cx);
    type Step = fn(&mut Navigator, &mut gpui::Window, &mut Context<Navigator>);
    let rows: [(&str, Step, bool); 5] = [
        ("first route: back is the platform's", |_, _, _| {}, false),
        (
            "pushed: the navigator can pop",
            |n, window, cx| drop(n.push::<()>(route("/A"), window, cx)),
            true,
        ),
        (
            "popped to the first route",
            |n, window, cx| n.pop(window, cx).expect("pop"),
            false,
        ),
        (
            "the first route vetoes pops (PopScope canPop: false)",
            |n, _, cx| {
                let first = n.routes()[0].id;
                n.set_can_pop(first, false, cx).expect("route");
            },
            true,
        ),
        (
            "it allows them again",
            |n, _, cx| {
                let first = n.routes()[0].id;
                n.set_can_pop(first, true, cx).expect("route");
            },
            false,
        ),
    ];
    for (name, step, expected) in rows {
        cx.update(|window, cx| navigator.update(cx, |n, cx| step(n, window, cx)));
        settle(cx);
        assert_eq!(
            cx.update(|window, _| window.framework_handles_back()),
            expected,
            "{name}"
        );
    }
}

fn touch(cx: &mut VisualTestContext, phase: gpui::TouchPhase, x: f32) {
    cx.update(|window, cx| {
        window.dispatch_event(
            gpui::InputEvent::to_platform_input(
                gpui::TouchEvent::new(gpui::TouchId(1), phase, point(px(x), px(100.)))
                    .with_device(gpui::PointerDevice::Touch),
            ),
            cx,
        );
    });
    cx.advance_clock(Duration::from_millis(16));
    cx.run_until_parked_with_frame();
}

#[gpui::test]
fn cupertino_edge_drag_pops_past_halfway_and_not_from_the_middle(cx: &mut TestAppContext) {
    use gpui::TouchPhase::{Ended, Moved, Started};
    let (navigator, ref mut cx) = open(cx);
    cx.update(|window, cx| {
        navigator.update(cx, |n, cx| {
            n.set_edge_swipe(super::EdgeSwipe::Cupertino, cx);
            drop(n.push::<()>(route("/A"), window, cx));
        })
    });
    settle(cx);
    let width = navigator.read_with(cx, |n, _| {
        n.frames
            .borrow()
            .as_ref()
            .map_or(0., |hitbox| f32::from(hitbox.bounds.size.width))
    });
    assert!(width > 100., "the navigator was laid out");
    // A drag that starts mid-screen is not a back gesture.
    touch(cx, Started, width / 2.);
    touch(cx, Moved, width * 0.9);
    touch(cx, Ended, width * 0.9);
    settle(cx);
    assert_eq!(navigator.read_with(cx, |n, _| n.routes().len()), 2);
    // Let that pan's momentum run out: its ticks are frames.
    for _ in 0..600 {
        cx.advance_clock(Duration::from_millis(16));
        cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        cx.run_until_parked_with_frame();
    }
    // From the edge strip, slowly past halfway: the route pops.
    touch(cx, Started, 5.);
    for step in 1..=10 {
        touch(cx, Moved, 5. + width * 0.07 * step as f32);
        cx.update(|window, cx| window.run_next_frame_callbacks(cx));
    }
    assert!(navigator.read_with(cx, |n, _| n.user_gesture_in_progress()));
    cx.advance_clock(Duration::from_millis(200));
    touch(cx, Ended, 5. + width * 0.7);
    settle(cx);
    assert_eq!(navigator.read_with(cx, |n, _| n.routes().len()), 1);
    assert!(!navigator.read_with(cx, |n, _| n.user_gesture_in_progress()));
}
