//! Motion for GPUI: see the crate README and `docs/motion.md`.
//!
//! One module per area, each with its own doc (listed in docs/motion.md); the common types are re-exported here.

#![warn(missing_docs)]

/// curves.dart + tween.dart: Curve, every Flutter curve, Lerp for GPUI types, Tween.
pub mod curves;
pub use curves::{Animatable, Curve, Curves, Lerp, Tween};
mod clock; // the clock every animation reads, which a debug build can slow down
#[cfg(debug_assertions)]
pub use clock::{MotionSpeed, motion_speed, set_motion_speed};
pub use clock::{animation_now, animation_time};
pub mod chain; // flutter_animate chains as data + Reanimated entering/exiting presets, Presence
pub use chain::{
    Animate, AnimateExt, AnimateList, AnimateListExt, AnimationBuilder, BaseAnimationBuilder,
    Chain, Controlled, Effects, Presence, Preset,
};
pub mod hero; // heroes.dart + material arc.dart: shared-element flights between a navigator's routes
pub use hero::{Hero, HeroController, HeroFlightDirection, MaterialRectArcTween};
pub mod arrive; // G19: the owner's glass shader's arrive: glass swells in by its optics, no fade
pub mod implicit; // implicit_animations.dart + AnimatedSize + Reanimated layout transitions: values that animate on change
pub mod motion; // animation_controller.dart + Reanimated: Motion<T>, drivers (time, spring, decay, gesture), ticking
pub mod navigator; // navigator.dart core: page stack, routes, back gestures
pub use arrive::{Arrive, ArriveFrame, Settle, settle};
pub mod span; // the owner's sliding-pill rule: a span moving by two edges, the trailing one 15% slower
pub mod touch_physics; // the owner's design: rubber band and spring step, stepped from any clock
pub mod transitions; // page_transitions_theme.dart + cupertino/route.dart: per-platform page transitions
pub use transitions::{PageTransition, PageTransitions};

pub use motion::{
    AnimationController, AnimationStatus, AppReduceMotion, ControllerEvent, Decay, Driver, Motion,
    MotionExt, MotionKind, Oklab, ReduceMotion, Reduced, Release, Spring, Timing, Transition,
};

pub use implicit::{
    AnimatedLayout, AnimatedLayoutExt, CurvedTransition, EntryExitTransition, FadingTransition,
    Implicit, ImplicitExt, JumpingTransition, LayoutExt, LayoutTransition, LinearTransition,
    SequencedTransition,
};

/// Errors of parallax-motion: one enum for the crate (curves and tweens, controllers, the navigator, heroes).
#[derive(Clone, Debug, thiserror::Error, PartialEq)]
#[non_exhaustive]
pub enum Error {
    /// An `AnimationController` method that needs a duration ran on a controller with none (Flutter's
    /// "AnimationController.forward() called with no default duration.").
    #[error("AnimationController.{0}() called with no default duration")]
    NoDuration(&'static str),
    /// `AnimationController::repeat` with `min` above `max` or outside the controller's bounds.
    #[error("AnimationController.repeat() range {min}..{max} is empty or outside the bounds")]
    RepeatRange {
        /// The range's low end.
        min: f64,
        /// The range's high end.
        max: f64,
    },
    /// `AnimationController::repeat` with a count of zero ("Count shall be greater than zero if not null").
    #[error("AnimationController.repeat() count shall be greater than zero")]
    RepeatCount,
    /// `AnimationController::repeat` with a period of zero: no run would ever end.
    #[error("AnimationController.repeat() period shall be greater than zero")]
    RepeatPeriod,
    /// An `AnimationController` method given a target that is NaN or infinite.
    #[error("AnimationController.{0}() target {1} is not finite")]
    TargetNotFinite(&'static str, f64),
    /// `CatmullRomSpline` needs at least four control points.
    #[error("there must be at least four control points to create a CatmullRomSpline, got {0}")]
    TooFewSplinePoints(usize),
    /// A spline's tension must be in `0.0..=1.0`.
    #[error("tension {0} must be between 0.0 and 1.0")]
    TensionOutOfRange(f64),
    /// A spline control point or handle is not finite.
    #[error("the CatmullRomSpline {0} is not finite")]
    NotFinite(&'static str),
    /// `CatmullRomCurve::validate_control_points` failed; one reason per broken rule.
    #[error("control points could not be validated: {}", .0.join("; "))]
    InvalidControlPoints(Vec<String>),
    /// A `TweenSequence` needs at least one item.
    #[error("a TweenSequence needs at least one item")]
    EmptyTweenSequence,
    /// Every `TweenSequenceItem` weight must be positive.
    #[error("TweenSequenceItem weight {0} must be greater than 0.0")]
    NonPositiveWeight(f32),
    /// A navigator operation found no route.
    #[error("the navigator has no route")]
    NoRoute,
    /// A navigator operation named a route that is not in the navigator.
    #[error("route {0:?} is not in the navigator")]
    RouteNotPresent(navigator::RouteId),
    /// `Navigator::remove_route_below` on the bottom route.
    #[error("no route below {0:?}")]
    NoRouteBelow(navigator::RouteId),
    /// Flutter's `_debugCheckCanConsumeResult`: a pop's result is not the type the route was pushed with.
    #[error("route {route:?} was pushed with another result type")]
    ResultType {
        /// The route popped.
        route: navigator::RouteRef,
    },
    /// Two heroes in one route share a tag (Flutter's "There are multiple heroes that share the same tag within a
    /// subtree."): that navigation flies no heroes.
    #[error(
        "there are multiple heroes that share the same tag within a subtree: each hero in route {route:?} must have a \
         unique tag; multiple heroes had the tag {tag}"
    )]
    DuplicateHeroTag {
        /// The shared tag.
        tag: gpui::ElementId,
        /// The route with both heroes.
        route: navigator::RouteId,
    },
}
