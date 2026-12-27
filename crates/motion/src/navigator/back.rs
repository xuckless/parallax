// Ported from flutter/flutter @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7):
// packages/flutter/lib/src/cupertino/route.dart (`_kBackGestureWidth`, `_kMinFlingVelocity`,
// `_kDroppedSwipePageAnimationDuration`, `_CupertinoBackGestureDetectorState`'s drag handlers,
// `_CupertinoBackGestureController.dragUpdate` / `dragEnd`),
// packages/flutter/lib/src/widgets/routes.dart (`TransitionRoute`'s `PredictiveBackRoute` methods:
// `handleStartBackGesture`, `handleUpdateBackGestureProgress`, `handleCommitBackGesture`, `handleCancelBackGesture`,
// `_handleDragEnd`), and packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart
// (`_PredictiveBackGestureDetectorState`: which route a system gesture drives, `1 - progress`).
// Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! Back gestures: a system back swipe (iOS edge swipe, Android predictive back), a back press without a gesture
//! (Android's back key), and Cupertino's own edge drag, each moving the top route's animation and ending in a pop
//! or a return.

use std::{rc::Rc, time::Duration};

use gpui::BackGestureSource;

use super::{
    BackGestureProgress, BackGestureStyle, NavigatorEvent, PopGesture, RouteId, SwipeEdge,
    history::History,
};
use crate::{curves::Curves, motion::AnimationStatus};

/// `_kBackGestureWidth`: the leading-edge strip, in logical pixels, where Cupertino's drag starts.
pub const BACK_GESTURE_WIDTH: f32 = 20.;
/// `_kMinFlingVelocity`: screen widths per second above which a release flings.
pub const MIN_FLING_VELOCITY: f32 = 1.;
/// `_kDroppedSwipePageAnimationDuration`: the duration for a page to animate when the user releases it mid-swipe.
pub const DROPPED_SWIPE_PAGE_ANIMATION_DURATION: Duration = Duration::from_millis(350);

/// The back gesture the navigator follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BackGesture {
    Idle,
    /// A gesture moves `route`'s animation; `progress` is the platform's, `None` for Cupertino's own drag.
    Tracking {
        route: RouteId,
        style: BackGestureStyle,
        progress: Option<BackGestureProgress>,
    },
    /// A back press without a gesture (a key, or a swipe on a route that cannot be swiped): its commit is
    /// `maybePop`, as Flutter's binding does when `handleStartBackGesture` declined.
    Button,
}

/// One step of a back gesture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BackInput {
    /// A system gesture started; `button` when it has no pointer behind it (`PredictiveBackEvent.isButtonEvent`).
    Start {
        progress: f32,
        swipe_edge: SwipeEdge,
        button: bool,
    },
    Update {
        progress: f32,
    },
    /// The platform decided to go back.
    Commit,
    /// The platform decided not to.
    Cancel,
    /// Cupertino's drag started in the edge strip.
    DragStart,
    /// It moved by `delta` screen widths toward going back.
    DragUpdate {
        delta: f32,
    },
    /// It ended at `velocity` screen widths per second toward going back (0 when cancelled).
    DragEnd {
        velocity: f32,
    },
}

/// How a gesture ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BackRelease {
    Commit,
    Cancel,
    /// Cupertino's drag let go at this velocity (screen widths per second).
    Fling(f32),
}

/// What a step does to the history.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BackAction {
    None,
    /// `handleStartBackGesture` / Cupertino's controller: jump to `value` if given, start a user gesture.
    Start {
        route: RouteId,
        value: Option<f32>,
    },
    /// `handleUpdateBackGestureProgress`.
    SetValue {
        route: RouteId,
        value: f32,
    },
    /// `dragUpdate`: `controller.value -= delta`.
    Nudge {
        route: RouteId,
        delta: f32,
    },
    End {
        route: RouteId,
        style: BackGestureStyle,
        release: BackRelease,
        /// The system gesture's last progress (`None` for Cupertino's drag).
        progress: Option<BackGestureProgress>,
    },
    MaybePop,
    /// A start meets a gesture whose end never came (its navigator stopped drawing, so its listener missed it): end
    /// that one as cancelled (`route` with its style and progress, if it moved a route), then take the start from
    /// idle.
    Restart {
        cancelled: Option<(RouteId, BackGestureStyle, Option<BackGestureProgress>)>,
    },
}

impl BackGesture {
    /// The only place the gesture changes: state × input → next and its action. `top` is the top route when a back
    /// gesture may move it (`popGestureEnabled`), with its style. To add an input: add its rows here and in
    /// `tests::back_gesture_transitions`.
    pub(crate) fn next(
        self,
        input: BackInput,
        top: Option<(RouteId, BackGestureStyle)>,
    ) -> (BackGesture, BackAction) {
        use BackAction as A;
        use BackGesture as G;
        use BackInput as I;
        match (self, input) {
            (G::Idle, I::Start { button: true, .. }) => (G::Button, A::None),
            (
                G::Idle,
                I::Start {
                    progress,
                    swipe_edge,
                    button: false,
                },
            ) => match top {
                Some((route, style)) => (
                    G::Tracking {
                        route,
                        style,
                        progress: Some(BackGestureProgress {
                            progress,
                            swipe_edge,
                        }),
                    },
                    A::Start {
                        route,
                        value: Some(1. - progress),
                    },
                ),
                None => (G::Button, A::None),
            },
            (G::Idle, I::DragStart) => match top {
                Some((route, _)) => (
                    G::Tracking {
                        route,
                        style: BackGestureStyle::Follow,
                        progress: None,
                    },
                    A::Start { route, value: None },
                ),
                None => (G::Idle, A::None),
            },
            (
                G::Tracking {
                    route,
                    style,
                    progress,
                },
                I::Update { progress: new },
            ) => (
                G::Tracking {
                    route,
                    style,
                    progress: progress.map(|p| BackGestureProgress { progress: new, ..p }),
                },
                A::SetValue {
                    route,
                    value: 1. - new,
                },
            ),
            (
                state @ G::Tracking {
                    route,
                    progress: None,
                    ..
                },
                I::DragUpdate { delta },
            ) => (state, A::Nudge { route, delta }),
            (
                G::Tracking {
                    route,
                    style,
                    progress,
                },
                I::Commit,
            ) => (
                G::Idle,
                A::End {
                    route,
                    style,
                    release: BackRelease::Commit,
                    progress,
                },
            ),
            (
                G::Tracking {
                    route,
                    style,
                    progress,
                },
                I::Cancel,
            ) => (
                G::Idle,
                A::End {
                    route,
                    style,
                    release: BackRelease::Cancel,
                    progress,
                },
            ),
            (
                G::Tracking {
                    route,
                    style,
                    progress: progress @ None,
                },
                I::DragEnd { velocity },
            ) => (
                G::Idle,
                A::End {
                    route,
                    style,
                    release: BackRelease::Fling(velocity),
                    progress,
                },
            ),
            (G::Button, I::Commit) => (G::Idle, A::MaybePop),
            (G::Button, I::Cancel) => (G::Idle, A::None),
            // A system swipe starts while Cupertino's drag follows the same touches (Android's back swipe takes them from
            // the app, which cancels the drag): the system gesture takes over the route the drag moves, in the same
            // user gesture.
            (
                G::Tracking {
                    route,
                    style,
                    progress: None,
                },
                I::Start {
                    progress,
                    swipe_edge,
                    button: false,
                },
            ) => (
                G::Tracking {
                    route,
                    style,
                    progress: Some(BackGestureProgress {
                        progress,
                        swipe_edge,
                    }),
                },
                A::SetValue {
                    route,
                    value: 1. - progress,
                },
            ),
            // The edge drag's touches while a system gesture moves the route (Android's back swipe takes the touches
            // from the app, which cancels them): the system gesture ends it, not the drag.
            (
                state @ G::Tracking {
                    progress: Some(_), ..
                },
                I::DragUpdate { .. } | I::DragEnd { .. },
            ) => (state, A::None),
            // A system gesture or Cupertino drag starts while another is followed: the platform ends a gesture
            // before its next, so the old one is stale. It is cancelled and the new one starts.
            (
                G::Tracking {
                    route,
                    style,
                    progress,
                },
                I::Start { .. } | I::DragStart,
            ) => (
                G::Idle,
                A::Restart {
                    cancelled: Some((route, style, progress)),
                },
            ),
            (G::Button, I::Start { .. } | I::DragStart) => {
                (G::Idle, A::Restart { cancelled: None })
            }
            // Steps of a gesture that is not being followed.
            (state @ G::Button, I::Update { .. } | I::DragUpdate { .. } | I::DragEnd { .. }) => {
                (state, A::None)
            }
            (
                G::Idle,
                I::Update { .. } | I::DragUpdate { .. } | I::DragEnd { .. } | I::Commit | I::Cancel,
            ) => (G::Idle, A::None),
        }
    }
}

/// `_CupertinoBackGestureController.dragEnd`'s choice: whether the page animates back on (`true`) or off.
pub(crate) fn animate_forward(
    is_current: bool,
    is_active: bool,
    release: BackRelease,
    value: f32,
) -> bool {
    match release {
        // If the page has already been navigated away from, then the animation direction depends on whether or not
        // it's still in the navigation stack, regardless of velocity or drag position.
        _ if !is_current => is_active,
        BackRelease::Commit => false,
        BackRelease::Cancel => true,
        // If the user releases the page before mid screen with sufficient velocity, or after mid screen, we should
        // animate the page out. Otherwise, the page should be animated back in.
        BackRelease::Fling(velocity) if velocity.abs() >= MIN_FLING_VELOCITY => velocity <= 0.,
        BackRelease::Fling(_) => value > 0.5,
    }
}

/// A route whose release animation runs: the user gesture ends at its controller's next status change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settling {
    pub(crate) route: RouteId,
    pub(crate) status: AnimationStatus,
    /// The system gesture committed here: its pop animation draws the commit (`_PredictiveBackPhase.commit`).
    pub(crate) committed: Option<BackGestureProgress>,
}

impl History {
    /// Whether the navigator takes a back event from `source`: its later steps when it took the start (a gesture is
    /// followed), and a start by the rules below. Unclaimed at its start, the event goes to the platform (Android
    /// finishes the Activity, iOS's UIKit cancels the swipe). A key press is taken when the navigator handles back,
    /// so a vetoing route hears `on_pop_invoked(false)`. A Cupertino swipe starts only on a route a gesture may move
    /// (`popGestureEnabled`: Flutter's detector stays off otherwise); a predictive swipe is taken as a key press,
    /// since Android's framework gets every back event while it handles back. To add a source: a row here.
    pub(crate) fn takes_back(&self, starts: bool, source: BackGestureSource) -> bool {
        let top_style = self
            .last_present()
            .map(|top| self.entries[top].back_gesture);
        match (starts, source, top_style) {
            (false, _, _) => self.back_gesture != BackGesture::Idle,
            (true, BackGestureSource::Key, _) => self.handles_back(),
            (true, BackGestureSource::EdgeSwipe, Some(BackGestureStyle::Follow)) => {
                self.gesture_target().is_some()
            }
            (true, BackGestureSource::EdgeSwipe, Some(BackGestureStyle::Predictive)) => {
                self.handles_back()
            }
            (true, BackGestureSource::EdgeSwipe, None) => false,
        }
    }

    /// The top route, when a back gesture may move it.
    pub(crate) fn gesture_target(&self) -> Option<(RouteId, BackGestureStyle)> {
        let top = self.last_present()?;
        self.pop_gesture_enabled(top)
            .then(|| (self.entries[top].id, self.entries[top].back_gesture))
    }

    /// Feeds one back step through [`BackGesture::next`] and applies its action.
    pub(crate) fn back(&mut self, input: BackInput) {
        let (next, action) = self.back_gesture.next(input, self.gesture_target());
        self.back_gesture = next;
        match action {
            BackAction::None => {}
            BackAction::Start { route, value } => {
                if let (Some(value), Some(controller)) = (value, self.controller_mut(route)) {
                    controller.set_value(f64::from(value));
                }
                if let Some(i) = self.index_of(route) {
                    self.begin_transition(i, true);
                }
                self.did_start_user_gesture();
            }
            BackAction::SetValue { route, value } => {
                // If some other navigation happened during this gesture, don't mess with the transition anymore.
                if self.is_current(route)
                    && let Some(controller) = self.controller_mut(route)
                {
                    controller.set_value(f64::from(value));
                }
            }
            BackAction::Nudge { route, delta } => {
                if let Some(controller) = self.controller_mut(route) {
                    controller.set_value(controller.value() - f64::from(delta));
                }
            }
            BackAction::End {
                route,
                style,
                release,
                progress,
            } => self.end_back_gesture(route, style, release, progress),
            BackAction::MaybePop => {
                // A press with no pop to make bubbles (`Ok(false)`); the shell claimed it only when the navigator
                // handles back, so there is nothing more to do.
                let _ = self.maybe_pop(None);
            }
            BackAction::Restart { cancelled } => {
                if let Some((route, style, progress)) = cancelled {
                    self.end_back_gesture(route, style, BackRelease::Cancel, progress);
                }
                // From idle now, so this ends.
                self.back(input);
            }
        }
        self.settle();
    }

    /// Cupertino's `dragEnd` (`Follow`) or `TransitionRoute._handleDragEnd` (`Predictive`).
    #[allow(
        clippy::expect_used,
        reason = "install gives every route controller both durations"
    )]
    fn end_back_gesture(
        &mut self,
        route: RouteId,
        style: BackGestureStyle,
        release: BackRelease,
        progress: Option<BackGestureProgress>,
    ) {
        let is_current = self.is_current(route);
        let value = self.controller(route).map_or(0., |c| c.value() as f32);
        // This curve has been determined through rigorously eyeballing native iOS animations.
        let animation_curve = Rc::new(Curves::FAST_EASE_IN_TO_SLOW_EASE_OUT);
        match style {
            BackGestureStyle::Follow => {
                if animate_forward(is_current, self.is_active(route), release, value) {
                    if let Some(controller) = self.controller_mut(route) {
                        controller
                            .animate_to(
                                1.,
                                Some(DROPPED_SWIPE_PAGE_ANIMATION_DURATION),
                                animation_curve.clone(),
                            )
                            .expect("an explicit duration");
                    }
                } else {
                    if is_current {
                        // This route is destined to pop at this point. Reuse navigator's pop.
                        let _ = self.pop(None);
                    }
                    // The popping may have finished inline if already at the target destination.
                    if let Some(controller) = self.controller_mut(route)
                        && controller.is_animating()
                    {
                        controller
                            .animate_back(
                                0.,
                                Some(DROPPED_SWIPE_PAGE_ANIMATION_DURATION),
                                animation_curve.clone(),
                            )
                            .expect("an explicit duration");
                    }
                }
            }
            BackGestureStyle::Predictive => {
                if is_current {
                    if release == BackRelease::Cancel {
                        // Typically, handleUpdateBackGestureProgress will have already completed the animation. If
                        // not, animate to completion.
                        if let Some(controller) = self.controller_mut(route)
                            && !controller.status().is_completed()
                        {
                            controller
                                .forward(None)
                                .expect("install sets the route's durations");
                        }
                    } else {
                        let _ = self.pop(None);
                        if let Some(controller) = self.controller_mut(route)
                            && controller.is_animating()
                        {
                            controller
                                .reverse(Some(1.))
                                .expect("install sets the route's durations");
                        }
                    }
                }
            }
        }
        // Still on the stack: the gesture was let go without a pop.
        if let Some(entry) = self
            .entries
            .iter()
            .find(|entry| entry.id == route && entry.state.is_present())
        {
            let route = entry.route_ref();
            self.events.push(NavigatorEvent::GestureCancelled { route });
        }
        // Keep the user gesture in progress until the release animation's next status change, since transitions
        // depend on it.
        match self.controller(route) {
            Some(controller) if controller.is_animating() => self.settling.push(Settling {
                route,
                status: controller.status(),
                committed: progress.filter(|_| release == BackRelease::Commit),
            }),
            _ => self.did_stop_user_gesture(),
        }
    }

    /// Ends the user gesture of every release animation whose status changed (or whose route left).
    pub(crate) fn settle_gestures(&mut self) {
        let settling = std::mem::take(&mut self.settling);
        for settle in settling {
            if self.status_of(settle.route) == Some(settle.status) {
                self.settling.push(settle);
            } else {
                self.did_stop_user_gesture();
            }
        }
    }

    /// What a system back gesture does to `route`: it tracks the top route, then draws the commit while that route's
    /// pop animation runs.
    pub(crate) fn pop_gesture(&self, route: RouteId) -> PopGesture {
        let tracked = match self.back_gesture {
            BackGesture::Tracking {
                route: tracked,
                progress: Some(progress),
                ..
            } if tracked == route => Some(progress),
            BackGesture::Tracking { .. } | BackGesture::Idle | BackGesture::Button => None,
        };
        let committed = self
            .settling
            .iter()
            .find(|settle| settle.route == route)
            .and_then(|settle| settle.committed);
        match (tracked, committed) {
            (Some(progress), _) => PopGesture::Tracking(progress),
            (None, Some(progress)) => PopGesture::Committed(progress),
            (None, None) => PopGesture::None,
        }
    }
}
