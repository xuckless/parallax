//! What moves a [`Motion`](super::Motion): the [`Driver`] trait (Reanimated's `onFrame`, given the time since the
//! driver started) and the built-in timed driver. Springs are in spring.rs, decay in decay.rs.

use std::{rc::Rc, time::Duration};

use crate::curves::Curve;

use gpui::physics::{Simulation, Tolerance};

use super::{
    components::{MAX_COMPONENTS, MotionValue},
    controller::InterpolationSimulation,
    decay::Decay,
    spring::Spring,
};

/// The velocity at `seconds` of a value given as a function of time, per component, in value units per second: a
/// central difference over the physics tolerance's time step (Flutter's `_InterpolationSimulation.dx`). For a
/// [`Driver`] that samples its value by time (the timed driver, keyframes).
pub fn central_difference<T: MotionValue>(value_at: impl Fn(f64) -> T, seconds: f64) -> T {
    let epsilon = Tolerance::DEFAULT_TOLERANCE.time;
    let after = value_at(seconds + epsilon).to_components();
    let before = value_at(seconds - epsilon).to_components();
    let mut velocity = [0.; MAX_COMPONENTS];
    for i in 0..T::COMPONENTS {
        velocity[i] = ((f64::from(after[i]) - f64::from(before[i])) / (2.0 * epsilon)) as f32;
    }
    T::from_components(velocity)
}

/// One frame of a driver: where the value is, how fast it moves (value units per second), whether it has settled.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame<T> {
    /// The value at this frame.
    pub value: T,
    /// Its velocity, per component, in value units per second.
    pub velocity: T,
    /// Whether the driver has settled; the motion then rests at `value` with zero velocity.
    pub done: bool,
}

/// Moves a value over time. Implement it to drive a [`Motion`](super::Motion) with anything (a physics model, a
/// recorded path, a value read from elsewhere) and start it with [`Motion::drive`](super::Motion::drive).
pub trait Driver<T> {
    /// The frame `elapsed` after the driver started: zero on the first frame of a start from rest; a start mid-flight
    /// (a retarget) begins at the previous frame, so its first frame gets that frame gap (at most 50 ms).
    fn frame(&mut self, elapsed: Duration) -> Frame<T>;

    /// Where the value goes at once when motion is reduced, from `current`: the driver's target, or `current` if it
    /// has none (Reanimated: "if there is no `toValue`, then the base function is responsible for setting the
    /// current value").
    fn reduced(&self, current: &T) -> T;
}

/// A timed transition: `duration` along `curve` (Flutter's `AnimationController.animateTo`, Reanimated's
/// `withTiming`). Starts from the current value; the current velocity is not carried (as `withTiming`).
#[derive(Clone)]
pub struct Timing {
    /// How long the transition takes.
    pub duration: Duration,
    /// How progress maps to time (any `Fn(f32) -> f32` is a curve).
    pub curve: Rc<dyn Curve>,
}

impl Timing {
    /// A timed transition along `curve`.
    pub fn new(duration: Duration, curve: impl Curve + 'static) -> Self {
        Timing {
            duration,
            curve: Rc::new(curve),
        }
    }
}

/// How a [`Motion`](super::Motion) reaches a new target.
#[derive(Clone)]
pub enum Transition {
    /// Over a duration along a curve.
    Timing(Timing),
    /// On a spring that keeps the current velocity.
    Spring(Spring),
}

impl From<Timing> for Transition {
    fn from(timing: Timing) -> Self {
        Transition::Timing(timing)
    }
}

impl From<Spring> for Transition {
    fn from(spring: Spring) -> Self {
        Transition::Spring(spring)
    }
}

/// What a gesture hands over to when it lets go ([`Motion::release`](super::Motion::release)).
#[derive(Clone)]
pub enum Release<T> {
    /// Go to a target (a spring keeps the release velocity).
    To(T, Transition),
    /// Coast to a stop from the release velocity.
    Decay(Decay<T>),
}

/// What a spring does with a speed that leads away from its new target.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Turn {
    /// Starts from rest (Reanimated).
    #[default]
    Stops,
    /// Goes on with it, slows down and turns ([`Motion::keeping_speed`](super::Motion::keeping_speed)).
    KeepsSpeed,
}

impl Transition {
    pub(crate) fn driver<T: MotionValue>(
        self,
        from: T,
        velocity: T,
        target: T,
        turn: Turn,
    ) -> Box<dyn Driver<T>> {
        match self {
            Transition::Timing(timing) => Box::new(TimingDriver {
                progress: (!timing.duration.is_zero())
                    .then(|| InterpolationSimulation::new(0.0, 1.0, timing.duration, timing.curve)),
                from,
                target,
            }),
            Transition::Spring(spring) => Box::new(spring.driver(from, velocity, target, turn)),
        }
    }
}

/// Flutter's `_InterpolationSimulation` from 0 to 1 as progress, `Lerp`ed from `from` to `target`; no progress (a
/// zero duration) is at the target at once.
struct TimingDriver<T> {
    progress: Option<InterpolationSimulation>,
    from: T,
    target: T,
}

impl<T: MotionValue> TimingDriver<T> {
    fn value_at(&self, seconds: f64) -> T {
        match &self.progress {
            None => self.target.clone(),
            // Flutter's `Tween.transform`: the ends are the ends, not a lerp to them, which for a colour (lerped
            // in RGB, held in HSL) lands a rounding off the target, so a motion at rest would never equal it.
            Some(progress) => match progress.x(seconds) {
                0.0 => self.from.clone(),
                1.0 => self.target.clone(),
                t => T::lerp(self.from.clone(), self.target.clone(), t as f32),
            },
        }
    }
}

impl<T: MotionValue> Driver<T> for TimingDriver<T> {
    fn frame(&mut self, elapsed: Duration) -> Frame<T> {
        let seconds = elapsed.as_secs_f64();
        Frame {
            value: self.value_at(seconds),
            velocity: central_difference(|at| self.value_at(at), seconds),
            done: self
                .progress
                .as_ref()
                .is_none_or(|progress| progress.is_done(seconds)),
        }
    }

    fn reduced(&self, _current: &T) -> T {
        self.target.clone()
    }
}

/// Drives a one-component value (`f32`, `f64`, `Pixels`) with any GPUI physics [`Simulation`] (patch 0012's ports
/// of Flutter's friction, spring and scroll simulations, or the app's own). Under reduced motion it stops where it
/// is, as Flutter's `animateWith` has no end to jump to.
pub struct Simulated<S>(pub S);

impl<T: MotionValue, S: Simulation> Driver<T> for Simulated<S> {
    fn frame(&mut self, elapsed: Duration) -> Frame<T> {
        let seconds = elapsed.as_secs_f64();
        let scalar = |x: f64| T::from_components([x as f32, 0., 0., 0.]);
        Frame {
            value: scalar(self.0.x(seconds)),
            velocity: scalar(self.0.dx(seconds)),
            done: self.0.is_done(seconds),
        }
    }

    fn reduced(&self, current: &T) -> T {
        current.clone()
    }
}
