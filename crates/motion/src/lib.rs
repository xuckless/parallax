//! Motion for GPUI: see the crate README and `docs/motion.md`.
//!
//! One module per Wave 18 lane; each lane fills its own module and adds its re-exports here.

pub mod curves; // curves.dart + tween.dart: Curve, every Flutter curve, Lerp for GPUI types, Tween
pub use curves::{Animatable, Curve, Curves, Lerp, Tween};
pub mod motion; // animation_controller.dart + Reanimated: Motion<T>, drivers (time, spring, decay, gesture), ticking
pub mod navigator; // navigator.dart core: page stack, routes, back gestures

pub use motion::{
    AnimationController, AnimationStatus, ControllerEvent, Decay, Driver, Motion, MotionExt,
    ReduceMotion, Release, Spring, Timing, Transition,
};

/// Errors of parallax-motion.
#[derive(Clone, Debug, thiserror::Error, PartialEq)]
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
}
