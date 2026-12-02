// Ported from flutter/flutter packages/flutter/lib/src/widgets/heroes.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7): `_HeroFlightManifest` and `_HeroFlight`. Copyright 2014 The Flutter
// Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Changed: `_HeroFlight`'s listeners and flags (`_aborted`, `_scheduledPerformAnimationUpdate`) are one `Flight`
// enum with one transition function, `Flight::next`. The proxy animation is `Proxy` over the manifest's curved route
// animation, read once per frame (`onTick` and the status listener both run then). Hero state changes
// (`startFlight`/`endFlight`) come back as `HeroEffect`s for the controller to apply. Dropped: the overlay entry (the
// navigator paints the flights), `dispose`, `toString`, the debug asserts.

//! One hero's flight: where it flies, how far along it is, and its lifecycle.

use std::rc::Rc;

use gpui::{Bounds, ElementId, Pixels, Size};

use super::{
    CreateRectTween, HeroChild, HeroConfig, HeroFlightDirection, HeroFlightShuttleBuilder,
    RectTween,
};
use crate::{
    Animatable, Curve, Tween,
    curves::Interval,
    motion::{AnimationController, AnimationStatus, CurvedAnimation},
    navigator::RouteId,
};

/// A route's animation controller by id; `None` once the route left the navigator.
pub(crate) type Controllers<'a> = &'a dyn Fn(RouteId) -> Option<&'a AnimationController>;

/// A hero: its route and tag.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct HeroKey {
    pub(crate) route: RouteId,
    pub(crate) tag: ElementId,
}

/// A hero state change the controller applies (`_HeroState.startFlight` / `endFlight`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum HeroEffect {
    /// `startFlight`: hide the hero, keeping its place of this size.
    Hide(HeroKey, Size<Pixels>),
    /// `endFlight()`: show the hero again.
    Show(HeroKey),
}

/// What the flight shows: the shuttle builder that won (the destination's, else the source's; none: the destination's
/// child) and both heroes' children.
#[derive(Clone)]
pub(crate) struct Shuttle {
    pub(crate) builder: Option<HeroFlightShuttleBuilder>,
    pub(crate) direction: HeroFlightDirection,
    pub(crate) from: HeroChild,
    pub(crate) to: HeroChild,
}

/// Everything known about a flight that's to be started or diverted (`_HeroFlightManifest`).
pub(crate) struct Manifest {
    pub(crate) direction: HeroFlightDirection,
    pub(crate) from: HeroKey,
    pub(crate) to: HeroKey,
    pub(crate) from_hero: HeroConfig,
    pub(crate) to_hero: HeroConfig,
    /// The controller's `createRectTween`.
    pub(crate) create_rect_tween: Option<CreateRectTween>,
    pub(crate) is_user_gesture_transition: bool,
    pub(crate) is_diverted: bool,
    /// The heroes' bounds in their routes' pages, measured on the last frame (`fromHeroLocation`, `toHeroLocation`).
    pub(crate) from_location: Option<Bounds<Pixels>>,
    pub(crate) to_location: Option<Bounds<Pixels>>,
}

impl Manifest {
    /// The route whose animation drives the flight, and `animation`'s curves: the destination hero's on a push, the
    /// source hero's on a pop; a diverted flight has no reverse curve.
    fn animation(&self) -> (RouteId, CurvedAnimation) {
        let (route, hero) = match self.direction {
            HeroFlightDirection::Push => (self.to.route, &self.to_hero),
            HeroFlightDirection::Pop => (self.from.route, &self.from_hero),
        };
        let curve = hero.curve.clone();
        let reverse_curve = hero.reverse_curve.clone().unwrap_or_else(|| {
            // `curve.flipped`.
            let curve = curve.clone();
            Rc::new(move |t: f32| 1.0 - curve.transform(1.0 - t))
        });
        let reverse_curve = (!self.is_diverted).then_some(reverse_curve);
        (route, CurvedAnimation::new(curve, reverse_curve))
    }

    /// The `createRectTween` that `createHeroRectTween` uses: the destination hero's, else the controller's.
    fn create_rect_tween(&self) -> Option<CreateRectTween> {
        self.to_hero
            .create_rect_tween
            .clone()
            .or_else(|| self.create_rect_tween.clone())
    }

    fn shuttle(&self) -> Shuttle {
        Shuttle {
            builder: self
                .to_hero
                .flight_shuttle_builder
                .clone()
                .or_else(|| self.from_hero.flight_shuttle_builder.clone()),
            direction: self.direction,
            from: self.from_hero.child.clone(),
            to: self.to_hero.child.clone(),
        }
    }
}

/// The flight's rect path, possibly run backwards (`heroRectTween`, or a `ReverseTween` of it).
#[derive(Clone)]
struct FlightTween {
    begin: Bounds<Pixels>,
    end: Bounds<Pixels>,
    path: RectTween,
    reversed: bool,
}

impl FlightTween {
    /// `createHeroRectTween`: `create`'s path, else a straight line (`RectTween`).
    fn new(create: &Option<CreateRectTween>, begin: Bounds<Pixels>, end: Bounds<Pixels>) -> Self {
        let path: RectTween = match create {
            Some(create) => create(begin, end),
            None => Rc::new(Tween::new(begin, end)),
        };
        Self {
            begin,
            end,
            path,
            reversed: false,
        }
    }

    fn evaluate(&self, t: f32) -> Bounds<Pixels> {
        self.path.evaluate(if self.reversed { 1.0 - t } else { t })
    }

    /// `ReverseTween`: the same path, backwards.
    fn reversed(self) -> Self {
        Self {
            begin: self.end,
            end: self.begin,
            path: self.path,
            reversed: !self.reversed,
        }
    }
}

/// `_proxyAnimation.parent`: how the flight's progress follows the manifest's curved route animation.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Proxy {
    /// A push: the animation itself.
    Forward,
    /// A pop: `ReverseAnimation`.
    Reverse,
    /// A pop interrupted by a push: `animation.drive(Tween(begin: from, end: 1.0))`.
    From(f32),
}

/// `_heroOpacity`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Opacity {
    /// `kAlwaysCompleteAnimation`.
    Opaque,
    /// The destination vanished at this progress: fade out over the rest of the flight.
    FadingFrom(f32),
}

/// A flight's course: the state every lifecycle stage carries.
pub(crate) struct Course {
    pub(crate) direction: HeroFlightDirection,
    pub(crate) from: HeroKey,
    pub(crate) to: HeroKey,
    is_user_gesture_transition: bool,
    /// The route the manifest's animation follows, and that animation through the hero's curves.
    route: RouteId,
    animation: CurvedAnimation,
    /// The manifest's curved animation value on the last frame read.
    curved_value: f32,
    proxy: Proxy,
    /// The proxy animation's value and status on the last frame read.
    value: f32,
    status: AnimationStatus,
    tween: FlightTween,
    /// The manifest's `createHeroRectTween` choice.
    create_rect_tween: Option<CreateRectTween>,
    opacity: Opacity,
    aborted: bool,
    pub(crate) shuttle: Shuttle,
}

/// `AnimationStatus` through `ReverseAnimation`.
fn reverse_status(status: AnimationStatus) -> AnimationStatus {
    match status {
        AnimationStatus::Forward => AnimationStatus::Reverse,
        AnimationStatus::Reverse => AnimationStatus::Forward,
        AnimationStatus::Completed => AnimationStatus::Dismissed,
        AnimationStatus::Dismissed => AnimationStatus::Completed,
    }
}

impl Course {
    /// Reads the route animation: the manifest's curved value, and the proxy's value and status. A route that left
    /// the navigator reads as dismissed (`kAlwaysDismissedAnimation`).
    fn read(&mut self, controllers: Controllers) {
        let (curved, parent_status) = match controllers(self.route) {
            Some(parent) => (self.animation.value(parent) as f32, parent.status()),
            None => (0.0, AnimationStatus::Dismissed),
        };
        self.curved_value = curved;
        (self.value, self.status) = match self.proxy {
            Proxy::Forward => (curved, parent_status),
            Proxy::Reverse => (1.0 - curved, reverse_status(parent_status)),
            Proxy::From(begin) => (Tween::new(begin, 1.0).evaluate(curved), parent_status),
        };
    }

    /// The shuttle's rect in the navigator's pages this frame.
    pub(crate) fn rect(&self) -> Bounds<Pixels> {
        self.tween.evaluate(self.value)
    }

    /// The shuttle's opacity this frame.
    pub(crate) fn opacity(&self) -> f32 {
        match self.opacity {
            Opacity::Opaque => 1.0,
            Opacity::FadingFrom(begin) => {
                1.0 - Interval::new(begin, 1.0).transform(self.value.clamp(0.0, 1.0))
            }
        }
    }

    /// The animation the shuttle builder sees (the manifest's curved animation).
    pub(crate) fn animation_value(&self) -> f32 {
        self.curved_value
    }

    /// `onTick`: follow the destination hero if it moved; once it is gone, fade out over the rest of the flight.
    fn on_tick(&mut self, to_location: Option<Bounds<Pixels>>) {
        let to_location = to_location.filter(|_| !self.aborted);
        match to_location {
            // If the new origin of toHero is available, update heroRectTween with it.
            Some(location) if location.origin != self.tween.end.origin => {
                let end = Bounds::new(location.origin, self.tween.end.size);
                self.tween = FlightTween::new(&self.create_rect_tween, self.tween.begin, end);
            }
            Some(_) => {}
            // The toHero no longer exists or it's no longer the flight's destination. Continue flying while fading out.
            None if self.opacity == Opacity::Opaque => {
                self.opacity = Opacity::FadingFrom(self.value);
            }
            None => {}
        }
        // Update _aborted for the next animation tick.
        self.aborted = to_location.is_none();
    }
}

/// A hero flight's lifecycle (`_HeroFlight`). No flight for a tag is Flutter's idle; a flight that lands is removed.
pub(crate) enum Flight {
    /// Started by a push or a pop (`start`).
    Flying(Course),
    /// Retargeted mid-flight by a new push or pop (`divert`).
    Diverted(Course),
    /// Its animation stopped while a user gesture still holds the route (`_scheduledPerformAnimationUpdate`): it lands
    /// when the gesture ends, unless the animation runs again.
    Landing { course: Course, diverted: bool },
}

/// What happens to a flight.
#[expect(
    clippy::large_enum_variant,
    reason = "one event at a time, moved straight into `Flight::next`"
)]
pub(crate) enum FlightEvent<'a> {
    /// A frame: read the animation, follow the destination (its bounds in its page on the last frame, `None` once
    /// it is gone), react to a status change.
    Frame {
        controllers: Controllers<'a>,
        user_gesture_in_progress: bool,
        to_location: Option<Bounds<Pixels>>,
    },
    /// A push or pop for the same tag (`divert`).
    Divert(Manifest, Controllers<'a>),
    /// No valid manifest for the tag this time (`abort`): fade out once the destination is gone.
    Abort,
    /// `HeroController.didStopUserGesture`.
    UserGestureStopped,
}

/// A flight after an event.
#[expect(
    clippy::large_enum_variant,
    reason = "returned once per flight and event, then stored"
)]
pub(crate) enum Next {
    Flight(Flight),
    /// The flight landed with this status (`_performAnimationUpdate`).
    Landed,
}

impl Flight {
    /// `start`: a flight from `from_location` to `to_location` (the manifest's, both measured), hiding both heroes.
    pub(crate) fn start(
        manifest: Manifest,
        from_location: Bounds<Pixels>,
        to_location: Bounds<Pixels>,
        controllers: Controllers,
        effects: &mut Vec<HeroEffect>,
    ) -> Flight {
        let (route, animation) = manifest.animation();
        let create_rect_tween = manifest.create_rect_tween();
        effects.push(HeroEffect::Hide(manifest.from.clone(), from_location.size));
        effects.push(HeroEffect::Hide(manifest.to.clone(), to_location.size));
        let mut course = Course {
            direction: manifest.direction,
            from: manifest.from.clone(),
            to: manifest.to.clone(),
            is_user_gesture_transition: manifest.is_user_gesture_transition,
            route,
            animation,
            curved_value: 0.0,
            proxy: match manifest.direction {
                HeroFlightDirection::Pop => Proxy::Reverse,
                HeroFlightDirection::Push => Proxy::Forward,
            },
            value: 0.0,
            status: AnimationStatus::Dismissed,
            tween: FlightTween::new(&create_rect_tween, from_location, to_location),
            create_rect_tween,
            opacity: Opacity::Opaque,
            aborted: false,
            shuttle: manifest.shuttle(),
        };
        course.read(controllers);
        Flight::Flying(course)
    }

    pub(crate) fn course(&self) -> &Course {
        match self {
            Flight::Flying(course) | Flight::Diverted(course) | Flight::Landing { course, .. } => {
                course
            }
        }
    }

    fn into_parts(self) -> (Course, bool) {
        match self {
            Flight::Flying(course) => (course, false),
            Flight::Diverted(course) => (course, true),
            Flight::Landing { course, diverted } => (course, diverted),
        }
    }

    fn flying(course: Course, diverted: bool) -> Flight {
        match diverted {
            false => Flight::Flying(course),
            true => Flight::Diverted(course),
        }
    }

    /// The one transition function: flight × event → next flight or landing, with the hero changes to apply.
    pub(crate) fn next(self, event: FlightEvent, effects: &mut Vec<HeroEffect>) -> Next {
        let landing = matches!(self, Flight::Landing { .. });
        let (mut course, diverted) = self.into_parts();
        match event {
            FlightEvent::Frame {
                controllers,
                user_gesture_in_progress,
                to_location,
            } => {
                let status = course.status;
                course.read(controllers);
                course.on_tick(to_location);
                match (landing, user_gesture_in_progress) {
                    // The gesture ended: perform the delayed status update with the current status.
                    (true, false) => perform(course, diverted, effects),
                    (true, true) => Next::Flight(Flight::Landing { course, diverted }),
                    // `_handleAnimationUpdate`; the animation will not finish until the user lifts their finger.
                    (false, true) if course.status != status => {
                        Next::Flight(Flight::Landing { course, diverted })
                    }
                    (false, false) if course.status != status => perform(course, diverted, effects),
                    (false, _) => Next::Flight(Flight::flying(course, diverted)),
                }
            }
            FlightEvent::Divert(manifest, controllers) => {
                Next::Flight(divert(course, manifest, controllers, effects))
            }
            FlightEvent::Abort => {
                course.aborted = true;
                Next::Flight(match landing {
                    true => Flight::Landing { course, diverted },
                    false => Flight::flying(course, diverted),
                })
            }
            FlightEvent::UserGestureStopped => {
                // If the back swipe that started this flight never moved toward a pop, the animation never ran and no
                // status update will come: treat the flight as dismissed.
                let invalid = course.is_user_gesture_transition
                    && course.direction == HeroFlightDirection::Pop
                    && course.status.is_dismissed();
                match (invalid, landing) {
                    (true, _) => land(course, AnimationStatus::Dismissed, effects),
                    (false, true) => perform(course, diverted, effects),
                    (false, false) => Next::Flight(Flight::flying(course, diverted)),
                }
            }
        }
    }
}

/// `_performAnimationUpdate`: land once the animation stopped.
fn perform(course: Course, diverted: bool, effects: &mut Vec<HeroEffect>) -> Next {
    match course.status.is_animating() {
        true => Next::Flight(Flight::flying(course, diverted)),
        false => {
            let status = course.status;
            land(course, status, effects)
        }
    }
}

/// Ends the flight, keeping the hero underneath the current page hidden: completed, the destination is on top and the
/// source stays hidden; dismissed (cancelled), the destination stays hidden instead.
fn land(course: Course, status: AnimationStatus, effects: &mut Vec<HeroEffect>) -> Next {
    if !status.is_completed() {
        effects.push(HeroEffect::Show(course.from));
    }
    if !status.is_dismissed() {
        effects.push(HeroEffect::Show(course.to));
    }
    Next::Landed
}

/// `divert`: while this flight's hero was in transition a push or a pop occurred for routes with the same hero.
/// Redirect the in-flight hero to the new destination. Paths are made with the old manifest's `createRectTween`, as
/// Flutter does before it swaps manifests.
fn divert(
    mut course: Course,
    manifest: Manifest,
    controllers: Controllers,
    effects: &mut Vec<HeroEffect>,
) -> Flight {
    let to_location = manifest.to_location.unwrap_or(course.tween.end);
    let (route, animation) = manifest.animation();
    match (course.direction, manifest.direction) {
        (HeroFlightDirection::Push, HeroFlightDirection::Pop) => {
            // A push flight was interrupted by a pop. The same heroRect tween is used in reverse, rather than a new
            // one from end to begin: tweens like MaterialRectArcTween may create a different path for swapped begin
            // and end. We want the pop flight path to be the same (in reverse) as the push flight path.
            course.proxy = Proxy::Reverse;
            course.tween = course.tween.reversed();
        }
        (HeroFlightDirection::Pop, HeroFlightDirection::Push) => {
            // A pop flight was interrupted by a push.
            course.proxy = Proxy::From(course.curved_value);
            course.tween = match course.from != manifest.to {
                true => {
                    effects.push(HeroEffect::Hide(manifest.to.clone(), to_location.size));
                    FlightTween::new(&course.create_rect_tween, course.tween.end, to_location)
                }
                // TODO(hansmuller): Use ReverseTween here per github.com/flutter/flutter/pull/12203.
                false => FlightTween::new(
                    &course.create_rect_tween,
                    course.tween.end,
                    course.tween.begin,
                ),
            };
        }
        (HeroFlightDirection::Push, HeroFlightDirection::Push)
        | (HeroFlightDirection::Pop, HeroFlightDirection::Pop) => {
            // A push or a pop flight is heading to a new route.
            let begin = course.tween.evaluate(course.value);
            course.tween = FlightTween::new(&course.create_rect_tween, begin, to_location);
            course.shuttle = manifest.shuttle();
            course.proxy = match manifest.direction {
                HeroFlightDirection::Pop => Proxy::Reverse,
                HeroFlightDirection::Push => Proxy::Forward,
            };
            // Let the heroes in each of the routes rebuild with their placeholders.
            let from_size = manifest.from_location.map_or(Size::default(), |l| l.size);
            effects.push(HeroEffect::Hide(manifest.from.clone(), from_size));
            effects.push(HeroEffect::Hide(manifest.to.clone(), to_location.size));
        }
    }
    course.route = route;
    course.animation = animation;
    course.create_rect_tween = manifest.create_rect_tween();
    course.direction = manifest.direction;
    course.from = manifest.from;
    course.to = manifest.to;
    course.is_user_gesture_transition = manifest.is_user_gesture_transition;
    course.read(controllers);
    Flight::Diverted(course)
}
