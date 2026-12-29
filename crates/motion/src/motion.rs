//! Animated values: [`Motion`] (retargetable, keeps its velocity) moved by [`Driver`]s (timed, [`Spring`],
//! [`Decay`], a gesture handing over its velocity, any [`Simulation`](gpui::physics::Simulation), or the app's own),
//! and Flutter's [`AnimationController`]. Both tick on window frames only while they move, and obey the OS
//! reduce-motion setting ([`ReduceMotion`]). See docs/motion-values.md.

mod components;
mod controller;
#[cfg(test)]
mod controller_tests;
mod curved;
mod decay;
mod driver;
mod element;
mod reduce;
mod spring;
mod ticker;
mod value;

pub use components::{Components, MAX_COMPONENTS, MotionValue, Oklab};
pub use controller::{
    AnimationController, AnimationStatus, ControllerEvent, Fling, InterpolationSimulation, Repeat,
};
pub use curved::CurvedAnimation;
pub(crate) use curved::{curve_value, latch_direction};
pub use decay::{Decay, DecayBounds};
pub(crate) use driver::Turn;
pub use driver::{Driver, Frame, Release, Simulated, Timing, Transition, central_difference};
pub use element::{MotionElement, MotionExt};
pub use reduce::{AppReduceMotion, MotionKind, ReduceMotion, Reduced};
pub use spring::{Spring, SpringForm};
pub use value::Motion;
