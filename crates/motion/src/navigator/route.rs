// Ported from flutter/flutter packages/flutter/lib/src/widgets/routes.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7): the parts of `TransitionRoute` and `ModalRoute` a route is configured
// with (transition durations, `opaque`, `maintainState`, `buildPage`/`buildTransitions`, pop entries), and
// packages/flutter/lib/src/widgets/pop_scope.dart (`canPop`, `onPopInvokedWithResult`); `ReverseAnimation` from
// packages/flutter/lib/src/animation/animations.dart. Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.

//! What a route is: its page, its transition, and its pop rules.

use std::{any::Any, rc::Rc, time::Duration};

use gpui::{AnyElement, App, SharedString, WeakEntity, Window};

use super::{Navigator, RouteId};
use crate::{
    hero::HeroScope,
    motion::AnimationStatus,
    transitions::{PageTransition, TextDirection},
};

/// Builds a route's page from its [`RouteContext`] (Flutter's `ModalRoute.buildPage`).
pub type PageBuilder = Rc<dyn Fn(&RouteContext, &mut Window, &mut App) -> AnyElement>;

/// Wraps a built page in its transition (Flutter's `ModalRoute.buildTransitions`): read
/// [`RouteContext::animation`] and [`RouteContext::secondary_animation`] and return the moved page. The built-in
/// ones are [`PageTransition`]s.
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

/// How a back gesture drives the top route's animation. Which one a platform uses is a row of the behaviour table
/// (`PageTransitions::back_gesture`); a route picks its own with [`Route::back_gesture`].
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

/// What a system back gesture is doing to a route (Flutter's `_PredictiveBackPhase` with the events it keeps).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PopGesture {
    /// No system gesture moves this route. A Cupertino drag, or the return after a cancelled gesture, still sets
    /// [`RouteContext::user_gesture_in_progress`].
    None,
    /// The gesture moves the route (`start` / `update`): its latest progress.
    Tracking(BackGestureProgress),
    /// The gesture committed at this progress; the route's pop animation runs (`commit`).
    Committed(BackGestureProgress),
}

/// A route animation as a transition reads it: Flutter's `Animation<double>` value and status, and the direction
/// it was running when it started (`CurvedAnimation` picks its curve by it, `DualTransitionBuilder` its builder).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RouteAnimation {
    /// 0 (off screen) to 1 (on top), uncurved.
    pub value: f32,
    pub status: AnimationStatus,
    /// The status the run started with, held until it stops; the status itself while stopped. Reversing a
    /// transition midway keeps it, so the transition plays its forward half backwards.
    pub direction: AnimationStatus,
}

impl RouteAnimation {
    /// `kAlwaysDismissedAnimation`: the secondary animation of a route with nothing above it.
    pub const DISMISSED: Self = Self {
        value: 0.,
        status: AnimationStatus::Dismissed,
        direction: AnimationStatus::Dismissed,
    };

    /// Flutter's `ReverseAnimation`: `1 - value`, and every status flipped.
    pub fn reversed(self) -> Self {
        let flip = |status| match status {
            AnimationStatus::Dismissed => AnimationStatus::Completed,
            AnimationStatus::Forward => AnimationStatus::Reverse,
            AnimationStatus::Reverse => AnimationStatus::Forward,
            AnimationStatus::Completed => AnimationStatus::Dismissed,
        };
        Self {
            value: 1. - self.value,
            status: flip(self.status),
            direction: flip(self.direction),
        }
    }
}

/// What a page and its transition see while building: the route's two animations and the navigator.
#[derive(Clone)]
pub struct RouteContext {
    /// This route.
    pub id: RouteId,
    /// The route's name, if it has one.
    pub name: Option<SharedString>,
    /// Flutter's `animation`: this route's own controller.
    pub animation: RouteAnimation,
    /// Flutter's `secondaryAnimation`: the animation of the route pushed on top of this one, dismissed when none.
    pub secondary_animation: RouteAnimation,
    /// The built-in page transition of the route on top of this one, if it has one: it moves this route too
    /// (Flutter's `delegatedTransition`), so routes with different transitions stay in step.
    pub secondary_transition: Option<PageTransition>,
    /// `ModalRoute.opaque`.
    pub opaque: bool,
    /// A back gesture (user drag or system swipe) is moving a route of this navigator
    /// (Flutter's `Navigator.userGestureInProgress`): transitions run linear while it is true.
    pub user_gesture_in_progress: bool,
    /// What a system back gesture does to this route.
    pub back_gesture: PopGesture,
    /// The navigator's text direction (Flutter's `Directionality`): Cupertino pages slide in from the end edge.
    pub text_direction: TextDirection,
    /// The navigator, to push and pop from the page.
    pub navigator: WeakEntity<Navigator>,
    /// Where this page's [`Hero`](crate::hero::Hero)es register and which of them a flight hides.
    pub(crate) heroes: HeroScope,
}

/// A route's transition as configured: the navigator's, a built-in one, or the app's own.
#[derive(Clone)]
pub(crate) enum TransitionChoice {
    /// The navigator's [`crate::transitions::PageTransitions`] (the platform's row unless the app changed it).
    Navigator,
    Builtin(PageTransition),
    Custom(TransitionBuilder),
}

/// The transition a route in the navigator runs, its choice resolved against the navigator's default.
#[derive(Clone)]
pub(crate) enum RouteTransition {
    Builtin(PageTransition),
    Custom(TransitionBuilder),
}

impl TransitionChoice {
    pub(crate) fn resolve(&self, default: PageTransition) -> RouteTransition {
        match self {
            TransitionChoice::Navigator => RouteTransition::Builtin(default),
            TransitionChoice::Builtin(transition) => RouteTransition::Builtin(*transition),
            TransitionChoice::Custom(builder) => RouteTransition::Custom(builder.clone()),
        }
    }
}

impl RouteTransition {
    /// The built-in transition, for the route below to follow (`delegatedTransition`).
    pub(crate) fn builtin(&self) -> Option<PageTransition> {
        match self {
            RouteTransition::Builtin(transition) => Some(*transition),
            RouteTransition::Custom(_) => None,
        }
    }

    /// `transitionDuration` and `reverseTransitionDuration` unless the route set its own: the built-in transition's,
    /// or `PageRouteBuilder`'s 300 ms for the app's own.
    pub(crate) fn durations(&self) -> (Duration, Duration) {
        match self {
            RouteTransition::Builtin(transition) => transition.durations(),
            RouteTransition::Custom(_) => (PAGE_ROUTE_DURATION, PAGE_ROUTE_DURATION),
        }
    }
}

/// `PageRouteBuilder`'s `transitionDuration` and `reverseTransitionDuration`.
const PAGE_ROUTE_DURATION: Duration = Duration::from_millis(300);

/// One page of a [`Navigator`]: a route in Flutter's terms (`PageRouteBuilder` with `PopScope`).
///
/// Defaults: the navigator's page transition and back gesture style (the platform's row of the behaviour table,
/// docs/motion-page-transitions.md) with that transition's durations, opaque, state kept below other routes,
/// poppable.
#[derive(Clone)]
pub struct Route {
    pub(crate) name: Option<SharedString>,
    pub(crate) page: PageBuilder,
    pub(crate) transition: TransitionChoice,
    /// `transitionDuration` and `reverseTransitionDuration` when the app set them; else the transition's own.
    pub(crate) durations: Option<(Duration, Duration)>,
    pub(crate) opaque: bool,
    pub(crate) maintain_state: bool,
    pub(crate) can_pop: bool,
    pub(crate) on_pop_invoked: Option<PopInvokedCallback>,
    /// `None`: the navigator's.
    pub(crate) back_gesture: Option<BackGestureStyle>,
}

impl Route {
    /// A route that builds its page with `page`.
    pub fn new(
        page: impl Fn(&RouteContext, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            name: None,
            page: Rc::new(page),
            transition: TransitionChoice::Navigator,
            durations: None,
            opaque: true,
            maintain_state: true,
            can_pop: true,
            on_pop_invoked: None,
            back_gesture: None,
        }
    }

    /// Flutter's `RouteSettings.name`: reported in [`super::NavigatorEvent`]s and to `pop_until` predicates.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// A built-in page transition instead of the navigator's (a `PageTransitionsTheme` builder).
    pub fn page_transition(mut self, transition: PageTransition) -> Self {
        self.transition = TransitionChoice::Builtin(transition);
        self
    }

    /// `buildTransitions`: the app's own transition, wrapping the page. Unless a duration is set it runs 300 ms both
    /// ways (`PageRouteBuilder`'s).
    pub fn transitions(
        mut self,
        transitions: impl Fn(&RouteContext, AnyElement, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.transition = TransitionChoice::Custom(Rc::new(transitions));
        self
    }

    /// `transitionDuration` (push), and `reverseTransitionDuration` (pop) when `reverse` is given.
    pub fn transition_duration(mut self, forward: Duration, reverse: Option<Duration>) -> Self {
        self.durations = Some((forward, reverse.unwrap_or(forward)));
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

    /// How a back gesture moves this route (see [`BackGestureStyle`]) instead of the navigator's.
    pub fn back_gesture(mut self, style: BackGestureStyle) -> Self {
        self.back_gesture = Some(style);
        self
    }
}
