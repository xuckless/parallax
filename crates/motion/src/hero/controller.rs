// Ported from flutter/flutter packages/flutter/lib/src/widgets/heroes.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7): `HeroController` and `Hero._allHeroesFor`. Copyright 2014 The Flutter
// Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Changed: the navigator calls the controller directly (its observer events, then once per frame) instead of through
// `NavigatorObserver`; the post-frame callback that measures the heroes is a pending transition resolved on the next
// frame from the bounds the heroes recorded (patch 0096); the "two heroes share a tag" `FlutterError` is
// `Error::DuplicateHeroTag` (no flight for that transition). A route with no heroes skips the measuring frame (it could
// not start a flight). Reduce motion (`HeroController::reduce_motion`, resolved against the OS setting): no flight,
// the heroes move with their pages. Dropped: `dispose`, nested navigators, `HeroMode`, the `PageRoute` type checks
// (every navigator route is a page route).

//! `HeroController`: matches the heroes of the routes a navigation leaves and shows, and starts, diverts and lands
//! their flights.

use std::{collections::HashMap, rc::Rc};

use gpui::{Bounds, ElementId, Pixels, Size};

use super::{
    Animatable, Built, CreateRectTween, HeroConfig, HeroFlightDirection, RectTween, Registered,
    flight::{Controllers, Flight, FlightEvent, HeroEffect, HeroKey, Manifest, Next, Shuttle},
};
use crate::{
    Error,
    motion::{AnimationStatus, MotionKind, ReduceMotion},
    navigator::{NavigatorEvent, RouteId, RouteRef, history::History},
};

/// A navigation whose heroes are matched on the next frame (`_maybeStartHeroTransition`'s post-frame callback).
struct HeroTransition {
    from: RouteId,
    to: RouteId,
    /// `None`: no flight (reduce motion, or neither a push nor a pop); existing flights abort and the destination
    /// route's heroes show again.
    direction: Option<HeroFlightDirection>,
    is_user_gesture_transition: bool,
    wait: Wait,
}

/// The frame a pending [`HeroTransition`] waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wait {
    /// The next frame, which builds the destination route offstage to measure its heroes (`toRoute.offstage`).
    Measure,
    /// The next frame that builds the destination route.
    Build,
    /// The destination route was not built on the last frame: the next frame decides, built or not.
    Retry,
}

/// A flight to paint this frame: its rect in the navigator, its opacity, and what flies.
pub(crate) struct FlightPaint {
    pub(crate) rect: Bounds<Pixels>,
    pub(crate) opacity: f32,
    pub(crate) animation: f32,
    pub(crate) shuttle: Shuttle,
}

/// Manages a navigator's hero flights (Flutter's `HeroController`). Every [`Navigator`](crate::navigator::Navigator)
/// has one; set another with [`Navigator::set_hero_controller`](crate::navigator::Navigator::set_hero_controller).
pub struct HeroController {
    create_rect_tween: Option<CreateRectTween>,
    /// Whether flights answer the OS reduce-motion setting: reduced (`MotionKind::Hero`'s row: a jump), no hero flies
    /// and the heroes move with their pages.
    reduce_motion: ReduceMotion,
    /// The heroes in motion, by tag, in start order.
    flights: Vec<(ElementId, Flight)>,
    pending: Vec<HeroTransition>,
    /// Heroes a flight hides, with their size at take-off (`_HeroState._placeholderSize`).
    hidden: HashMap<HeroKey, Size<Pixels>>,
    /// The navigator's `userGestureInProgress` as the observer events report it.
    user_gesture_in_progress: bool,
    /// The last error a transition met, for [`Self::take_error`].
    error: Option<Error>,
    /// Flights started, for the tests' "only a single flight" rows.
    #[cfg(test)]
    pub(crate) started: usize,
}

impl Default for HeroController {
    fn default() -> Self {
        Self::new()
    }
}

impl HeroController {
    /// A controller whose heroes fly in a straight line (`RectTween`) unless a hero sets its own path.
    pub fn new() -> Self {
        Self {
            create_rect_tween: None,
            reduce_motion: ReduceMotion::System,
            flights: Vec::new(),
            pending: Vec::new(),
            hidden: HashMap::new(),
            user_gesture_in_progress: false,
            error: None,
            #[cfg(test)]
            started: 0,
        }
    }

    /// `createRectTween`: the flight path for heroes that set none, such as [`super::MaterialRectArcTween::new`]
    /// (`MaterialApp`'s).
    pub fn create_rect_tween<A: Animatable<Bounds<Pixels>> + 'static>(
        mut self,
        create: impl Fn(Bounds<Pixels>, Bounds<Pixels>) -> A + 'static,
    ) -> Self {
        let create: CreateRectTween =
            Rc::new(move |begin, end| Rc::new(create(begin, end)) as RectTween);
        self.create_rect_tween = Some(create);
        self
    }

    /// How flights answer the OS reduce-motion setting (default [`ReduceMotion::System`]: no flight when the OS asks
    /// for less motion).
    pub fn reduce_motion(mut self, reduce_motion: ReduceMotion) -> Self {
        self.reduce_motion = reduce_motion;
        self
    }

    /// The last transition error since the previous call: two heroes with one tag in a route
    /// ([`Error::DuplicateHeroTag`]).
    pub fn take_error(&mut self) -> Option<Error> {
        self.error.take()
    }

    /// Whether a flight is in the air.
    pub fn is_flying(&self) -> bool {
        !self.flights.is_empty()
    }

    /// `didChangeTop`, `didStartUserGesture`, `didStopUserGesture`. `os_reduce_motion` is `App::reduce_motion`;
    /// `has_heroes` says whether a route built a hero on the last frame.
    pub(crate) fn observe(
        &mut self,
        event: &NavigatorEvent,
        history: &History,
        os_reduce_motion: bool,
        has_heroes: impl Fn(RouteId) -> bool,
    ) {
        let reduce_motion = self
            .reduce_motion
            .reaction(MotionKind::Hero, os_reduce_motion)
            .is_some();
        let start = |this: &mut Self, from: &RouteRef, to: &RouteRef, gesture: bool| {
            this.maybe_start_hero_transition(
                from.id,
                to.id,
                gesture,
                history,
                reduce_motion,
                has_heroes(from.id),
            );
        };
        match event {
            NavigatorEvent::DidChangeTop {
                top,
                previous: Some(previous),
            } => {
                // Don't trigger another flight when a pop is committed as a user gesture back swipe is snapped.
                if !self.user_gesture_in_progress {
                    start(self, previous, top, false);
                }
            }
            NavigatorEvent::DidStartUserGesture {
                route,
                previous: Some(previous),
            } => {
                self.user_gesture_in_progress = true;
                start(self, route, previous, true);
            }
            NavigatorEvent::DidStartUserGesture { previous: None, .. } => {
                self.user_gesture_in_progress = true;
            }
            NavigatorEvent::DidStopUserGesture => {
                self.user_gesture_in_progress = false;
                self.update_flights(|_| FlightEvent::UserGestureStopped);
            }
            NavigatorEvent::DidChangeTop { previous: None, .. }
            | NavigatorEvent::DidPush { .. }
            | NavigatorEvent::DidPop { .. }
            | NavigatorEvent::DidRemove { .. }
            | NavigatorEvent::DidReplace { .. }
            | NavigatorEvent::TransitionStarted { .. }
            | NavigatorEvent::TransitionEnded { .. }
            | NavigatorEvent::GestureCancelled { .. } => {}
        }
    }

    /// If we're transitioning between different page routes, start a hero transition after the `to` route has been
    /// laid out (`_maybeStartHeroTransition`).
    fn maybe_start_hero_transition(
        &mut self,
        from: RouteId,
        to: RouteId,
        is_user_gesture_transition: bool,
        history: &History,
        reduce_motion: bool,
        from_has_heroes: bool,
    ) {
        let (Some(from_controller), Some(to_controller)) =
            (history.controller(from), history.controller(to))
        else {
            return;
        };
        if from == to {
            return;
        }
        let direction = match (
            is_user_gesture_transition,
            from_controller.status(),
            to_controller.status(),
        ) {
            (true, _, _) | (_, AnimationStatus::Reverse, _) => Some(HeroFlightDirection::Pop),
            (_, _, AnimationStatus::Forward) => Some(HeroFlightDirection::Push),
            _ => None,
        };
        // A user gesture may have already completed the pop, or we might be the initial route.
        match direction {
            Some(HeroFlightDirection::Pop) if from_controller.value() == 0.0 => return,
            Some(HeroFlightDirection::Push) if to_controller.value() == 1.0 => return,
            _ => {}
        }
        let direction = direction.filter(|_| !reduce_motion);
        // Putting the route offstage for a frame lets us measure where its heroes will end up.
        let wait = match direction.is_some() && from_has_heroes && to_controller.value() == 0.0 {
            true => Wait::Measure,
            false => Wait::Build,
        };
        self.pending.push(HeroTransition {
            from,
            to,
            direction,
            is_user_gesture_transition,
            wait,
        });
    }

    /// Whether a transition waits for the next frame.
    pub(crate) fn is_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Whether `route` is built offstage this frame to measure its heroes.
    pub(crate) fn is_measuring(&self, route: RouteId) -> bool {
        self.pending
            .iter()
            .any(|transition| transition.wait == Wait::Measure && transition.to == route)
    }

    /// The heroes of `route` a flight hides, with their sizes.
    pub(crate) fn hidden_in(&self, route: RouteId) -> Vec<(ElementId, Size<Pixels>)> {
        self.hidden
            .iter()
            .filter(|(key, _)| key.route == route)
            .map(|(key, size)| (key.tag.clone(), *size))
            .collect()
    }

    /// One frame, after the route animations ticked: start the pending transitions from what the last frame built and
    /// measured (`locate`: a hero's bounds in its page), then move every flight.
    pub(crate) fn frame(
        &mut self,
        history: &History,
        built: &Built,
        locate: &dyn Fn(RouteId, &ElementId) -> Option<Bounds<Pixels>>,
    ) {
        let controllers: Controllers = &|route| history.controller(route);
        for mut transition in std::mem::take(&mut self.pending) {
            let present = |route| history.controller(route).is_some();
            match (
                present(transition.from) && present(transition.to),
                built.routes.contains(&transition.to),
                transition.wait,
            ) {
                // If either route left the navigator before this frame, don't start a transition.
                (false, _, _) => {}
                (true, false, Wait::Measure | Wait::Build) => {
                    transition.wait = Wait::Retry;
                    self.pending.push(transition);
                }
                (true, true, _) | (true, false, Wait::Retry) => {
                    self.start_hero_transition(&transition, built, locate, controllers)
                }
            }
        }
        let gesture = self.user_gesture_in_progress;
        self.update_flights(|course| FlightEvent::Frame {
            controllers,
            user_gesture_in_progress: gesture,
            to_location: locate(course.to.route, &course.to.tag),
        });
        // Heroes of routes that left the navigator are gone.
        self.hidden
            .retain(|key, _| history.controller(key.route).is_some());
    }

    /// Runs `event` through every flight, applying their hero changes and dropping the ones that landed.
    fn update_flights<'a>(&mut self, event: impl Fn(&super::flight::Course) -> FlightEvent<'a>) {
        let mut effects = Vec::new();
        for (tag, flight) in std::mem::take(&mut self.flights) {
            let event = event(flight.course());
            match flight.next(event, &mut effects) {
                Next::Flight(flight) => self.flights.push((tag, flight)),
                Next::Landed => {}
            }
        }
        self.apply(effects);
    }

    fn apply(&mut self, effects: Vec<HeroEffect>) {
        for effect in effects {
            match effect {
                HeroEffect::Hide(key, size) => {
                    self.hidden.insert(key, size);
                }
                HeroEffect::Show(key) => {
                    self.hidden.remove(&key);
                }
            }
        }
    }

    /// Find the matching pairs of heroes in `from` and `to` and either start a new hero flight, or divert an existing
    /// one (`_startHeroTransition`).
    fn start_hero_transition(
        &mut self,
        transition: &HeroTransition,
        built: &Built,
        locate: &dyn Fn(RouteId, &ElementId) -> Option<Bounds<Pixels>>,
        controllers: Controllers,
    ) {
        let mut effects = Vec::new();
        let mut heroes = |route| {
            all_heroes_for(
                built,
                route,
                transition.is_user_gesture_transition,
                &mut effects,
            )
        };
        let (from_heroes, to_heroes) = match (heroes(transition.from), heroes(transition.to)) {
            (Ok(from), Ok(to)) => (from, to),
            (Err(error), _) | (_, Err(error)) => {
                self.error = Some(error);
                return;
            }
        };
        let mut to_heroes = to_heroes;
        for (tag, from_hero) in from_heroes {
            let existing = self.flights.iter().position(|(flying, _)| *flying == tag);
            let to_hero = to_heroes.iter().position(|(to_tag, _)| *to_tag == tag);
            let manifest = match (to_hero, transition.direction) {
                (Some(index), Some(direction)) => {
                    let from = HeroKey {
                        route: transition.from,
                        tag: tag.clone(),
                    };
                    let to = HeroKey {
                        route: transition.to,
                        tag: tag.clone(),
                    };
                    Some((
                        index,
                        Manifest {
                            direction,
                            from_location: locate(from.route, &from.tag),
                            to_location: locate(to.route, &to.tag),
                            from,
                            to,
                            from_hero: from_hero.clone(),
                            to_hero: to_heroes[index].1.clone(),
                            create_rect_tween: self.create_rect_tween.clone(),
                            is_user_gesture_transition: transition.is_user_gesture_transition,
                            is_diverted: existing.is_some(),
                        },
                    ))
                }
                (None, _) | (_, None) => None,
            };
            // Only proceed with a valid manifest (`isValid`). Otherwise abort the existing flight.
            match (manifest, existing) {
                (Some((index, manifest)), Some(existing)) if manifest.to_location.is_some() => {
                    to_heroes.remove(index);
                    let (tag, flight) = self.flights.remove(existing);
                    if let Next::Flight(flight) =
                        flight.next(FlightEvent::Divert(manifest, controllers), &mut effects)
                    {
                        self.flights.push((tag, flight));
                    }
                }
                (Some((index, manifest)), None) => {
                    if let Some((from_location, to_location)) =
                        manifest.from_location.zip(manifest.to_location)
                    {
                        to_heroes.remove(index);
                        #[cfg(test)]
                        {
                            self.started += 1;
                        }
                        let flight = Flight::start(
                            manifest,
                            from_location,
                            to_location,
                            controllers,
                            &mut effects,
                        );
                        self.flights.push((tag, flight));
                    }
                }
                (_, Some(existing)) => {
                    let (tag, flight) = self.flights.remove(existing);
                    if let Next::Flight(flight) = flight.next(FlightEvent::Abort, &mut effects) {
                        self.flights.push((tag, flight));
                    }
                }
                (None, None) => {}
            }
        }
        // The remaining destination heroes failed to take part in a new flight: show them.
        for (tag, _) in to_heroes {
            effects.push(HeroEffect::Show(HeroKey {
                route: transition.to,
                tag,
            }));
        }
        self.apply(effects);
    }

    /// The rect `tag`'s flight painted in on the last frame, in the navigator.
    #[cfg(test)]
    pub(crate) fn flight_rect(&self, tag: &ElementId) -> Option<Bounds<Pixels>> {
        self.flights
            .iter()
            .find(|(flying, _)| flying == tag)
            .map(|(_, flight)| flight.course().rect())
    }

    /// The flights to paint this frame, in start order.
    pub(crate) fn flights(&self) -> Vec<FlightPaint> {
        self.flights
            .iter()
            .map(|(_, flight)| {
                let course = flight.course();
                FlightPaint {
                    rect: course.rect(),
                    opacity: course.opacity(),
                    animation: course.animation_value(),
                    shuttle: course.shuttle.clone(),
                }
            })
            .collect()
    }
}

/// The heroes of `route` built on the last frame that take part in this transition, by tag (`Hero._allHeroesFor`).
/// On a user gesture, heroes that don't transition on gestures are shown again (a flight may have hidden them).
fn all_heroes_for(
    built: &Built,
    route: RouteId,
    is_user_gesture_transition: bool,
    effects: &mut Vec<HeroEffect>,
) -> Result<Vec<(ElementId, HeroConfig)>, Error> {
    let mut result: Vec<(ElementId, HeroConfig)> = Vec::new();
    for Registered { tag, config, .. } in built.heroes.iter().filter(|hero| hero.route == route) {
        if result.iter().any(|(invited, _)| invited == tag) {
            return Err(Error::DuplicateHeroTag {
                tag: tag.clone(),
                route,
            });
        }
        match !is_user_gesture_transition || config.transition_on_user_gestures {
            true => result.push((tag.clone(), config.clone())),
            // If transition is not allowed, make sure the hero is not hidden.
            false => effects.push(HeroEffect::Show(HeroKey {
                route,
                tag: tag.clone(),
            })),
        }
    }
    Ok(result)
}
