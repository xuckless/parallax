// Ported from flutter/flutter packages/flutter/lib/src/widgets/routes.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7): the parts of `TransitionRoute` and `ModalRoute` a route is configured
// with (transition durations, `opaque`, `maintainState`, `buildPage`/`buildTransitions`, pop entries), and
// packages/flutter/lib/src/widgets/pop_scope.dart (`canPop`, `onPopInvokedWithResult`). Copyright 2014 The Flutter
// Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! What a route is: its page, its transition, and its pop rules.

use std::{any::Any, rc::Rc, time::Duration};

use gpui::{AnyElement, App, SharedString, WeakEntity, Window};

use super::{Navigator, RouteId};
use crate::{hero::HeroScope, motion::AnimationStatus};

/// Builds a route's page from its [`RouteContext`] (Flutter's `ModalRoute.buildPage`).
pub type PageBuilder = Rc<dyn Fn(&RouteContext, &mut Window, &mut App) -> AnyElement>;

/// Wraps a built page in its transition (Flutter's `ModalRoute.buildTransitions`): read
/// [`RouteContext::animation`] and [`RouteContext::secondary_animation`] and return the moved page.
pub type TransitionBuilder =
    Rc<dyn Fn(&RouteContext, AnyElement, &mut Window, &mut App) -> AnyElement>;

/// Runs when a pop of the route was attempted (Flutter's `PopScope.onPopInvokedWithResult`).
pub type PopInvokedCallback = Rc<dyn Fn(&PopInvoked, &mut Window, &mut App)>;

/// A pop attempt on a route, as [`PopInvokedCallback`] sees it.
pub struct PopInvoked<'a> {
    /// The route popped (`true`), or its [`Route::can_pop`] vetoed the pop (`false`).
    pub did_pop: bool,
    /// The result the pop carried, if any; downcast it to the route's result type.
    pub result: Option<&'a dyn Any>,
}

/// How a back gesture drives the top route's animation. Which one a platform uses is page-transition data (Phase 7
/// batch 2 adds the per-platform rows); a route picks one with [`Route::back_gesture`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackGestureStyle {
    /// Cupertino's `_CupertinoBackGestureController`: the page follows the finger and, on release, animates from where
    /// it is to 0 (pop) or 1 (stay) in 350 ms.
    Follow,
    /// Flutter's `PredictiveBackRoute` (Android predictive back): the page follows the gesture; a commit pops with the
    /// route's own reverse transition from 1, a cancel runs `forward()`.
    Predictive,
}

/// Where a system back swipe started (Flutter's `SwipeEdge`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipeEdge {
    Left,
    Right,
}

/// A back gesture in progress on the top route, for transitions that draw it (Flutter's `PredictiveBackEvent`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackGestureProgress {
    /// How far the gesture went toward going back, 0 to 1, as the platform reports it.
    pub progress: f32,
    /// The screen edge the swipe started from.
    pub swipe_edge: SwipeEdge,
}

/// What a page and its transition see while building: the route's two animations and the navigator.
#[derive(Clone)]
pub struct RouteContext {
    /// This route.
    pub id: RouteId,
    /// The route's name, if it has one.
    pub name: Option<SharedString>,
    /// Flutter's `animation`: this route's own controller, 0 (off screen) to 1 (on top), uncurved.
    pub animation: f32,
    /// Where [`Self::animation`] is going.
    pub animation_status: AnimationStatus,
    /// Flutter's `secondaryAnimation`: the animation of the route pushed on top of this one, 0 when none.
    pub secondary_animation: f32,
    /// A back gesture (user drag or system swipe) is moving a route of this navigator
    /// (Flutter's `Navigator.userGestureInProgress`): transitions run linear while it is true.
    pub user_gesture_in_progress: bool,
    /// The back gesture on this route, when it is the top route and one is in progress.
    pub back_gesture: Option<BackGestureProgress>,
    /// The navigator, to push and pop from the page.
    pub navigator: WeakEntity<Navigator>,
    /// Where this page's [`Hero`](crate::hero::Hero)es register and which of them a flight hides.
    pub(crate) heroes: HeroScope,
}

/// One page of a [`Navigator`]: a route in Flutter's terms (`PageRouteBuilder` with `PopScope`).
///
/// Defaults are `PageRouteBuilder`'s: 300 ms both ways, opaque, state kept below other routes, no transition (the
/// page appears as its animation starts), poppable, [`BackGestureStyle::Follow`]. Per-platform transitions set
/// [`Self::transitions`].
#[derive(Clone)]
pub struct Route {
    pub(crate) name: Option<SharedString>,
    pub(crate) page: PageBuilder,
    pub(crate) transitions: Option<TransitionBuilder>,
    pub(crate) transition_duration: Duration,
    pub(crate) reverse_transition_duration: Duration,
    pub(crate) opaque: bool,
    pub(crate) maintain_state: bool,
    pub(crate) can_pop: bool,
    pub(crate) on_pop_invoked: Option<PopInvokedCallback>,
    pub(crate) back_gesture: BackGestureStyle,
}

/// `PageRouteBuilder`'s `transitionDuration` and `reverseTransitionDuration`.
const DEFAULT_TRANSITION_DURATION: Duration = Duration::from_millis(300);

impl Route {
    /// A route that builds its page with `page`.
    pub fn new(
        page: impl Fn(&RouteContext, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            name: None,
            page: Rc::new(page),
            transitions: None,
            transition_duration: DEFAULT_TRANSITION_DURATION,
            reverse_transition_duration: DEFAULT_TRANSITION_DURATION,
            opaque: true,
            maintain_state: true,
            can_pop: true,
            on_pop_invoked: None,
            back_gesture: BackGestureStyle::Follow,
        }
    }

    /// Flutter's `RouteSettings.name`: reported in [`super::NavigatorEvent`]s and to `pop_until` predicates.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// `buildTransitions`: wraps the page in its transition.
    pub fn transitions(
        mut self,
        transitions: impl Fn(&RouteContext, AnyElement, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.transitions = Some(Rc::new(transitions));
        self
    }

    /// `transitionDuration` (push), and `reverseTransitionDuration` (pop) when `reverse` is given.
    pub fn transition_duration(mut self, forward: Duration, reverse: Option<Duration>) -> Self {
        self.transition_duration = forward;
        self.reverse_transition_duration = reverse.unwrap_or(forward);
        self
    }

    /// `opaque`: once its push finished, the routes below it are not painted.
    pub fn opaque(mut self, opaque: bool) -> Self {
        self.opaque = opaque;
        self
    }

    /// `maintainState`: whether the route keeps building (offstage, laid out but not painted) while an opaque route
    /// covers it, so its element state survives.
    pub fn maintain_state(mut self, maintain_state: bool) -> Self {
        self.maintain_state = maintain_state;
        self
    }

    /// `PopScope.canPop`: `false` vetoes pops of this route (back button, back gesture, `maybe_pop`); the
    /// [`Self::on_pop_invoked`] callback still runs, with `did_pop: false`. Change it later with
    /// [`Navigator::set_can_pop`].
    pub fn can_pop(mut self, can_pop: bool) -> Self {
        self.can_pop = can_pop;
        self
    }

    /// `PopScope.onPopInvokedWithResult`: runs after every pop attempt on this route, vetoed or not.
    pub fn on_pop_invoked(
        mut self,
        callback: impl Fn(&PopInvoked, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_pop_invoked = Some(Rc::new(callback));
        self
    }

    /// How a back gesture moves this route (see [`BackGestureStyle`]).
    pub fn back_gesture(mut self, style: BackGestureStyle) -> Self {
        self.back_gesture = style;
        self
    }
}
