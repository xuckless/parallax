//! Motion for GPUI: see the crate README and `docs/motion.md`.
//!
//! One module per Wave 18 lane; each lane fills its own module and adds its re-exports here.

pub mod curves; // curves.dart + tween.dart: Curve, every Flutter curve, Lerp for GPUI types, Tween
pub use curves::{Animatable, Curve, Curves, Lerp, Tween};
pub mod motion; // animation_controller.dart + Reanimated: Motion<T>, drivers (time, spring, decay, gesture), ticking
pub mod navigator; // navigator.dart core: page stack, routes, back gestures
