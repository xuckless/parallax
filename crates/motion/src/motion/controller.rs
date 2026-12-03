// Ported from flutter/flutter packages/flutter/lib/src/animation/animation_controller.dart and the `AnimationStatus`
// enum of packages/flutter/lib/src/animation/animation.dart @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7).
// Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Flutter's controller as a pure state machine: every method is an event on (value, direction, status, run), and
// the listeners' notifications are queued as `ControllerEvent`s for the caller to drain (`take_events`; the GPUI glue
// in element.rs emits them as GPUI events). The frame clock is `Ticker` (ticker.rs); `tick(now, os_reduce_motion)`
// is Flutter's `_tick`. Simulations are GPUI's `physics::Simulation` (patch 0012's port of Flutter's physics), the
// fling spring its `SpringSimulation` over GPUI's `SpringConfig`.
// Changed: `AnimationBehavior` is `ReduceMotion` (`normal` = `System`, `preserve` = `Never`, plus `Always`), and what
// reduced does is the controller's `MotionKind` row (reduce.rs; Flutter's 5% rule for `Controller` and `Route`, a jump
// for chains), decided on a run's first tick against the OS setting `tick` passes (Flutter reads the global
// `SemanticsBinding.disableAnimations` when the run starts); the duration asserts return `Error`s, as do a non-finite
// `animateTo` target and a zero repeat period; a remaining duration Flutter's `Duration *` can't represent (equal
// bounds, a target far past them) is zero, a jump; `_RepeatingSimulation`'s
// `directionSetter` callback is `RepeatingSimulation::direction_at`, applied by the controller where Flutter's `x`
// called it. Dropped: `TickerFuture` (completion is the `Completed`/`Dismissed` status event), `resync`, `dispose`
// and its asserts (Rust ownership), `view`, `debugLabel`, `toStringDetails`, the underdamped-fling assert.

use std::{rc::Rc, time::Duration};

use gpui::{
    SpringConfig,
    physics::{Simulation, SpringSimulation, Tolerance},
};
use web_time::Instant;

use super::{
    reduce::{MotionKind, REDUCED_DURATION_SCALE, REDUCED_FLING_SCALE, ReduceMotion, Reduced},
    ticker::Ticker,
};
use crate::Error;
use crate::curves::{Animatable, Curve, Curves};

/// The status of an animation (Flutter's `AnimationStatus`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimationStatus {
    /// The animation is stopped at the beginning.
    Dismissed,
    /// The animation is running from beginning to end.
    Forward,
    /// The animation is running backwards, from end to beginning.
    Reverse,
    /// The animation is stopped at the end.
    Completed,
}

impl AnimationStatus {
    /// Whether the animation is stopped at the beginning.
    pub fn is_dismissed(self) -> bool {
        self == AnimationStatus::Dismissed
    }

    /// Whether the animation is stopped at the end.
    pub fn is_completed(self) -> bool {
        self == AnimationStatus::Completed
    }

    /// Whether the animation is running in either direction.
    pub fn is_animating(self) -> bool {
        match self {
            AnimationStatus::Forward | AnimationStatus::Reverse => true,
            AnimationStatus::Completed | AnimationStatus::Dismissed => false,
        }
    }

    /// Whether the current aim of the animation is toward completion.
    pub fn is_forward_or_completed(self) -> bool {
        match self {
            AnimationStatus::Forward | AnimationStatus::Completed => true,
            AnimationStatus::Reverse | AnimationStatus::Dismissed => false,
        }
    }

    /// The status seen through Flutter's `ReverseAnimation`: forward and reverse swap, as do completed and
    /// dismissed.
    pub fn reversed(self) -> Self {
        match self {
            AnimationStatus::Forward => AnimationStatus::Reverse,
            AnimationStatus::Reverse => AnimationStatus::Forward,
            AnimationStatus::Completed => AnimationStatus::Dismissed,
            AnimationStatus::Dismissed => AnimationStatus::Completed,
        }
    }
}

/// A notification Flutter's controller sends its listeners: value listeners get `Value`, status listeners `Status`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum ControllerEvent {
    /// The value changed (to this value; consecutive changes are merged into the last one).
    Value(f64),
    /// The status changed.
    Status(AnimationStatus),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AnimationDirection {
    Forward,
    Reverse,
}

/// Flutter's `_kFlingSpringDescription`.
fn fling_spring_description() -> SpringConfig {
    SpringConfig::with_damping_ratio(1.0, 500.0, 1.0)
}

/// Flutter's `_kFlingTolerance`.
const FLING_TOLERANCE: Tolerance = Tolerance {
    velocity: f64::INFINITY,
    distance: 0.01,
    time: Tolerance::DEFAULT_TOLERANCE.time,
};

/// Options of [`AnimationController::repeat`] (Flutter's named arguments).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Repeat {
    /// Lowest value of each run (default: the lower bound).
    pub min: Option<f64>,
    /// Highest value of each run (default: the upper bound).
    pub max: Option<f64>,
    /// Run back down after each run up.
    pub reverse: bool,
    /// One run's length (default: the controller's duration).
    pub period: Option<Duration>,
    /// How many runs (`None`: forever).
    pub count: Option<u32>,
}

/// Options of [`AnimationController::fling`] (Flutter's named arguments).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fling {
    /// Units per second; negative flings toward the lower bound.
    pub velocity: f64,
    /// The spring (default: critically damped, mass 1, stiffness 500).
    pub spring: Option<SpringConfig>,
    /// Overrides the controller's reduce-motion setting for this fling.
    pub reduce_motion: Option<ReduceMotion>,
}

impl Default for Fling {
    fn default() -> Self {
        Fling {
            velocity: 1.0,
            spring: None,
            reduce_motion: None,
        }
    }
}

/// Flutter's `_InterpolationSimulation`: from `begin` to `end` over a duration, along a curve. Also the clock of
/// [`Timing`](super::Timing) motions.
#[derive(Clone)]
pub struct InterpolationSimulation {
    duration_in_seconds: f64,
    begin: f64,
    end: f64,
    curve: Rc<dyn Curve>,
}

impl InterpolationSimulation {
    /// From `begin` to `end` over `duration` (which must be above zero).
    pub fn new(begin: f64, end: f64, duration: Duration, curve: Rc<dyn Curve>) -> Self {
        InterpolationSimulation {
            duration_in_seconds: duration.as_secs_f64(),
            begin,
            end,
            curve,
        }
    }
}

impl Simulation for InterpolationSimulation {
    fn x(&self, time_in_seconds: f64) -> f64 {
        let t = (time_in_seconds / self.duration_in_seconds).clamp(0.0, 1.0);
        if t == 0.0 {
            self.begin
        } else if t == 1.0 {
            self.end
        } else {
            self.begin + (self.end - self.begin) * f64::from(self.curve.transform(t as f32))
        }
    }

    fn dx(&self, time_in_seconds: f64) -> f64 {
        let epsilon = Tolerance::DEFAULT_TOLERANCE.time;
        (self.x(time_in_seconds + epsilon) - self.x(time_in_seconds - epsilon)) / (2.0 * epsilon)
    }

    fn is_done(&self, time_in_seconds: f64) -> bool {
        time_in_seconds > self.duration_in_seconds
    }
}

/// Flutter's `_RepeatingSimulation`.
#[derive(Clone, Copy, Debug)]
struct RepeatingSimulation {
    min: f64,
    max: f64,
    reverse: bool,
    count: Option<u32>,
    period_in_seconds: f64,
    initial_t: f64,
}

impl RepeatingSimulation {
    fn new(
        initial_value: f64,
        min: f64,
        max: f64,
        reverse: bool,
        period: Duration,
        count: Option<u32>,
    ) -> Self {
        let period_in_seconds = period.as_secs_f64();
        RepeatingSimulation {
            min,
            max,
            reverse,
            count,
            period_in_seconds,
            initial_t: if max == min {
                0.0
            } else {
                ((clamp_double(initial_value, min, max) - min) / (max - min)) * period_in_seconds
            },
        }
    }

    fn is_playing_reverse(&self, time_in_seconds: f64) -> bool {
        let total_time_in_seconds = time_in_seconds + self.initial_t;
        self.reverse && (total_time_in_seconds / self.period_in_seconds).floor() as u64 % 2 == 1
    }

    /// The direction `x` reports at `time_in_seconds` (Flutter's `directionSetter` call).
    fn direction_at(&self, time_in_seconds: f64) -> AnimationDirection {
        if self.is_playing_reverse(time_in_seconds) {
            AnimationDirection::Reverse
        } else {
            AnimationDirection::Forward
        }
    }
}

impl Simulation for RepeatingSimulation {
    fn x(&self, time_in_seconds: f64) -> f64 {
        let total_time_in_seconds = time_in_seconds + self.initial_t;
        let t = (total_time_in_seconds / self.period_in_seconds) % 1.0;
        if self.is_playing_reverse(time_in_seconds) {
            self.max + (self.min - self.max) * t
        } else {
            self.min + (self.max - self.min) * t
        }
    }

    fn dx(&self, _time_in_seconds: f64) -> f64 {
        (self.max - self.min) / self.period_in_seconds
    }

    fn is_done(&self, time_in_seconds: f64) -> bool {
        // if [timeInSeconds] elapsed the [_exitTimeInSeconds] && [count] is not null,
        // consider marking the simulation as "DONE"
        self.count.is_some_and(|count| {
            time_in_seconds >= f64::from(count) * self.period_in_seconds - self.initial_t
        })
    }
}

/// A fling's spring and what it was thrown with, so a reduced first tick can throw it again harder.
struct FlingSimulation {
    spring: SpringConfig,
    start: f64,
    target: f64,
    velocity: f64,
    /// The fling's own setting (`Fling::reduce_motion`, else the controller's).
    reduce_motion: ReduceMotion,
    simulation: SpringSimulation,
}

impl FlingSimulation {
    fn new(
        spring: SpringConfig,
        start: f64,
        target: f64,
        velocity: f64,
        reduce_motion: ReduceMotion,
    ) -> Self {
        FlingSimulation {
            spring,
            start,
            target,
            velocity,
            reduce_motion,
            simulation: SpringSimulation::new(spring, start, target, velocity, FLING_TOLERANCE),
        }
    }
}

/// The simulation a running controller follows. Only a repeating one reports a direction.
enum ControllerSimulation {
    Interpolation(InterpolationSimulation),
    Repeating(RepeatingSimulation),
    Fling(FlingSimulation),
    Other(Box<dyn Simulation>),
}

impl ControllerSimulation {
    fn simulation(&self) -> &dyn Simulation {
        match self {
            ControllerSimulation::Interpolation(simulation) => simulation,
            ControllerSimulation::Repeating(simulation) => simulation,
            ControllerSimulation::Fling(fling) => &fling.simulation,
            ControllerSimulation::Other(simulation) => simulation.as_ref(),
        }
    }

    /// The setting this run answers: a fling's own, else the controller's.
    fn reduce_motion(&self, controller: ReduceMotion) -> ReduceMotion {
        match self {
            ControllerSimulation::Fling(fling) => fling.reduce_motion,
            ControllerSimulation::Interpolation(_)
            | ControllerSimulation::Repeating(_)
            | ControllerSimulation::Other(_) => controller,
        }
    }

    /// [`Reduced::Faster`]: a timed run at 5% of its duration, a fling 200 times harder; the rest unchanged.
    fn run_faster(&mut self) {
        match self {
            ControllerSimulation::Interpolation(interpolation) => {
                interpolation.duration_in_seconds *= REDUCED_DURATION_SCALE;
            }
            ControllerSimulation::Fling(fling) => {
                *fling = FlingSimulation::new(
                    fling.spring,
                    fling.start,
                    fling.target,
                    fling.velocity * REDUCED_FLING_SCALE,
                    fling.reduce_motion,
                );
            }
            ControllerSimulation::Repeating(_) | ControllerSimulation::Other(_) => {}
        }
    }

    /// Where [`Reduced::Jump`] lands: the run's end, a repeat's upper end; `None` (stay) for a simulation.
    fn end(&self) -> Option<f64> {
        match self {
            ControllerSimulation::Interpolation(interpolation) => Some(interpolation.end),
            ControllerSimulation::Repeating(repeating) => Some(repeating.max),
            ControllerSimulation::Fling(fling) => Some(fling.target),
            ControllerSimulation::Other(_) => None,
        }
    }
}

/// Whether the controller's ticker is active, and on what.
enum Run {
    Idle,
    Animating {
        simulation: ControllerSimulation,
        ticker: Ticker,
        last_elapsed: Duration,
    },
}

/// Flutter's `AnimationController`: a value between two bounds, driven forward, backward, to a target, in repeats,
/// flung, or along any [`Simulation`]; with a status and queued notifications.
///
/// Pure: [`Self::tick`] advances it to a frame time. In a view, keep it in an `Entity` and call
/// [`Self::sample`] while rendering: it ticks, emits the queued [`ControllerEvent`]s (subscribe with
/// `cx.subscribe`) and asks for the next frame only while it runs.
pub struct AnimationController {
    lower_bound: f64,
    upper_bound: f64,
    /// The length of this animation when going forward.
    pub duration: Option<Duration>,
    /// The length of this animation when going in reverse (default: `duration`).
    pub reverse_duration: Option<Duration>,
    /// How this controller answers the OS reduce-motion setting (Flutter's `animationBehavior`).
    pub reduce_motion: ReduceMotion,
    /// Whose row of the reduce-motion table ([`MotionKind::reduced`]) a reduced run follows.
    pub kind: MotionKind,
    value: f64,
    direction: AnimationDirection,
    status: AnimationStatus,
    last_reported_status: AnimationStatus,
    run: Run,
    events: Vec<ControllerEvent>,
}

impl AnimationController {
    /// A controller from 0 to 1 at 0, with no duration (set [`Self::duration`] or use the builders), following the
    /// OS reduce-motion setting.
    pub fn new() -> Self {
        Self::with_bounds(0.0, 1.0)
    }

    /// A controller between `lower_bound` and `upper_bound` (`upper_bound >= lower_bound`), at `lower_bound`.
    pub fn with_bounds(lower_bound: f64, upper_bound: f64) -> Self {
        let mut controller = AnimationController {
            lower_bound,
            upper_bound,
            duration: None,
            reverse_duration: None,
            reduce_motion: ReduceMotion::System,
            kind: MotionKind::Controller,
            value: lower_bound,
            direction: AnimationDirection::Forward,
            status: AnimationStatus::Dismissed,
            last_reported_status: AnimationStatus::Dismissed,
            run: Run::Idle,
            events: Vec::new(),
        };
        controller.internal_set_value(lower_bound);
        controller
    }

    /// Flutter's `AnimationController.unbounded`: no bounds, motion never reduced (`preserve`).
    pub fn unbounded(value: f64) -> Self {
        let mut controller = Self::with_bounds(f64::NEG_INFINITY, f64::INFINITY);
        controller.reduce_motion = ReduceMotion::Never;
        controller.internal_set_value(value);
        controller
    }

    /// Sets the starting value (Flutter's `value:` constructor argument; sends no notification).
    pub fn at(mut self, value: f64) -> Self {
        self.internal_set_value(value);
        self
    }

    /// Sets [`Self::duration`].
    pub fn with_duration(mut self, duration: Duration) -> Self {
        self.duration = Some(duration);
        self
    }

    /// Sets [`Self::reverse_duration`].
    pub fn with_reverse_duration(mut self, reverse_duration: Duration) -> Self {
        self.reverse_duration = Some(reverse_duration);
        self
    }

    /// Sets [`Self::reduce_motion`].
    pub fn with_reduce_motion(mut self, reduce_motion: ReduceMotion) -> Self {
        self.reduce_motion = reduce_motion;
        self
    }

    /// Sets [`Self::kind`].
    pub fn with_kind(mut self, kind: MotionKind) -> Self {
        self.kind = kind;
        self
    }

    /// The value at which this animation is deemed to be dismissed.
    pub fn lower_bound(&self) -> f64 {
        self.lower_bound
    }

    /// The value at which this animation is deemed to be completed.
    pub fn upper_bound(&self) -> f64 {
        self.upper_bound
    }

    /// The current value of the animation.
    pub fn value(&self) -> f64 {
        self.value
    }

    /// The current status.
    pub fn status(&self) -> AnimationStatus {
        self.status
    }

    /// Whether this animation is currently animating in either the forward or reverse direction (its ticker is
    /// active; a repeat or simulation can be animating while the status is not `Forward`/`Reverse`).
    pub fn is_animating(&self) -> bool {
        matches!(self.run, Run::Animating { .. })
    }

    /// Whether the current aim of the animation is toward completion.
    pub fn is_forward_or_completed(&self) -> bool {
        self.status.is_forward_or_completed()
    }

    /// The amount of time that has passed between the time the animation started and the most recent tick of the
    /// animation (`None` when not animating).
    pub fn last_elapsed_duration(&self) -> Option<Duration> {
        match &self.run {
            Run::Idle => None,
            Run::Animating { last_elapsed, .. } => Some(*last_elapsed),
        }
    }

    /// The rate of change of [`Self::value`] per second (0 when not animating).
    pub fn velocity(&self) -> f64 {
        match &self.run {
            Run::Idle => 0.0,
            Run::Animating {
                simulation,
                last_elapsed,
                ..
            } => simulation.simulation().dx(last_elapsed.as_secs_f64()),
        }
    }

    /// `animatable` at the current value (Flutter's `controller.drive(tween)` and `tween.animate(controller)`).
    pub fn drive<T>(&self, animatable: &impl Animatable<T>) -> T {
        animatable.evaluate(self.value as f32)
    }

    /// Takes the notifications queued since the last call, oldest first.
    pub fn take_events(&mut self) -> Vec<ControllerEvent> {
        std::mem::take(&mut self.events)
    }

    /// Stops the animation and sets the value (Flutter's `value` setter): status becomes dismissed at the lower
    /// bound, completed at the upper one, and forward or reverse (by the last direction) between.
    pub fn set_value(&mut self, new_value: f64) {
        self.stop();
        self.internal_set_value(new_value);
        self.notify_listeners();
        self.check_status_changed();
    }

    /// Sets the controller's value to the lower bound, stopping the animation.
    pub fn reset(&mut self) {
        self.set_value(self.lower_bound);
    }

    fn internal_set_value(&mut self, new_value: f64) {
        self.value = clamp_double(new_value, self.lower_bound, self.upper_bound);
        self.status = if self.value == self.lower_bound {
            AnimationStatus::Dismissed
        } else if self.value == self.upper_bound {
            AnimationStatus::Completed
        } else {
            self.direction_status()
        };
    }

    fn direction_status(&self) -> AnimationStatus {
        match self.direction {
            AnimationDirection::Forward => AnimationStatus::Forward,
            AnimationDirection::Reverse => AnimationStatus::Reverse,
        }
    }

    fn end_status(&self) -> AnimationStatus {
        match self.direction {
            AnimationDirection::Forward => AnimationStatus::Completed,
            AnimationDirection::Reverse => AnimationStatus::Dismissed,
        }
    }

    /// Starts running this animation forwards (towards the end), from `from` if given.
    pub fn forward(&mut self, from: Option<f64>) -> Result<(), Error> {
        if self.duration.is_none() {
            return Err(Error::NoDuration("forward"));
        }
        self.direction = AnimationDirection::Forward;
        if let Some(from) = from {
            self.set_value(from);
        }
        self.animate_to_internal(self.upper_bound, None, Rc::new(Curves::LINEAR));
        Ok(())
    }

    /// Starts running this animation in reverse (towards the beginning), from `from` if given.
    pub fn reverse(&mut self, from: Option<f64>) -> Result<(), Error> {
        if self.duration.is_none() && self.reverse_duration.is_none() {
            return Err(Error::NoDuration("reverse"));
        }
        self.direction = AnimationDirection::Reverse;
        if let Some(from) = from {
            self.set_value(from);
        }
        self.animate_to_internal(self.lower_bound, None, Rc::new(Curves::LINEAR));
        Ok(())
    }

    /// Toggles the direction of this animation, based on whether it is moving forward or is completed.
    pub fn toggle(&mut self, from: Option<f64>) -> Result<(), Error> {
        let duration = if self.is_forward_or_completed() {
            self.duration.or(self.reverse_duration)
        } else {
            self.duration
        };
        if duration.is_none() {
            return Err(Error::NoDuration("toggle"));
        }
        self.direction = if self.is_forward_or_completed() {
            AnimationDirection::Reverse
        } else {
            AnimationDirection::Forward
        };
        if let Some(from) = from {
            self.set_value(from);
        }
        let target = match self.direction {
            AnimationDirection::Forward => self.upper_bound,
            AnimationDirection::Reverse => self.lower_bound,
        };
        self.animate_to_internal(target, None, Rc::new(Curves::LINEAR));
        Ok(())
    }

    /// Drives the animation from its current value to `target` (finite), over `duration` (default: the
    /// controller's duration scaled by the distance left), along `curve`.
    pub fn animate_to(
        &mut self,
        target: f64,
        duration: Option<Duration>,
        curve: Rc<dyn Curve>,
    ) -> Result<(), Error> {
        if self.duration.is_none() && duration.is_none() {
            return Err(Error::NoDuration("animateTo"));
        }
        if !target.is_finite() {
            return Err(Error::TargetNotFinite("animateTo", target));
        }
        self.direction = AnimationDirection::Forward;
        self.animate_to_internal(target, duration, curve);
        Ok(())
    }

    /// Drives the animation from its current value to `target`, in reverse (status `Reverse`, ends `Dismissed`).
    pub fn animate_back(
        &mut self,
        target: f64,
        duration: Option<Duration>,
        curve: Rc<dyn Curve>,
    ) -> Result<(), Error> {
        if self.duration.is_none() && self.reverse_duration.is_none() && duration.is_none() {
            return Err(Error::NoDuration("animateBack"));
        }
        if !target.is_finite() {
            return Err(Error::TargetNotFinite("animateBack", target));
        }
        self.direction = AnimationDirection::Reverse;
        self.animate_to_internal(target, duration, curve);
        Ok(())
    }

    fn animate_to_internal(
        &mut self,
        target: f64,
        duration: Option<Duration>,
        curve: Rc<dyn Curve>,
    ) {
        let simulation_duration = match duration {
            // Already at target, don't animate.
            Some(_) if target == self.value => Duration::ZERO,
            Some(duration) => duration,
            None => {
                let range = self.upper_bound - self.lower_bound;
                let remaining_fraction = if range.is_finite() {
                    (target - self.value).abs() / range
                } else {
                    1.0
                };
                let direction_duration = match (self.direction, self.reverse_duration) {
                    (AnimationDirection::Reverse, Some(reverse_duration)) => reverse_duration,
                    _ => self.duration.unwrap_or_default(),
                };
                // Flutter's `Duration * double`; a product no `Duration` holds (NaN for equal bounds, overflow for a
                // target far past them) is zero, so the controller jumps.
                Duration::try_from_secs_f64(direction_duration.as_secs_f64() * remaining_fraction)
                    .unwrap_or(Duration::ZERO)
            }
        };
        self.stop();
        if simulation_duration.is_zero() {
            if self.value != target {
                self.value = clamp_double(target, self.lower_bound, self.upper_bound);
                self.notify_listeners();
            }
            self.status = self.end_status();
            self.check_status_changed();
            return;
        }
        self.start_simulation(ControllerSimulation::Interpolation(
            InterpolationSimulation::new(self.value, target, simulation_duration, curve),
        ));
    }

    /// Starts running this animation in the forward direction, and restarts the animation when it completes.
    pub fn repeat(&mut self, repeat: Repeat) -> Result<(), Error> {
        let min = repeat.min.unwrap_or(self.lower_bound);
        let max = repeat.max.unwrap_or(self.upper_bound);
        let period = repeat
            .period
            .or(self.duration)
            .ok_or(Error::NoDuration("repeat"))?;
        if max < min || max > self.upper_bound || min < self.lower_bound {
            return Err(Error::RepeatRange { min, max });
        }
        if repeat.count == Some(0) {
            return Err(Error::RepeatCount);
        }
        if period.is_zero() {
            return Err(Error::RepeatPeriod);
        }
        self.stop();
        self.start_simulation(ControllerSimulation::Repeating(RepeatingSimulation::new(
            self.value,
            min,
            max,
            repeat.reverse,
            period,
            repeat.count,
        )));
        Ok(())
    }

    fn direction_setter(&mut self, direction: AnimationDirection) {
        self.direction = direction;
        self.status = self.direction_status();
        self.check_status_changed();
    }

    /// Drives the animation with a spring (within the bounds) and initial velocity: positive toward the upper
    /// bound, negative toward the lower.
    pub fn fling(&mut self, fling: Fling) {
        let spring = fling.spring.unwrap_or_else(fling_spring_description);
        self.direction = if fling.velocity < 0.0 {
            AnimationDirection::Reverse
        } else {
            AnimationDirection::Forward
        };
        let target = if fling.velocity < 0.0 {
            self.lower_bound - FLING_TOLERANCE.distance
        } else {
            self.upper_bound + FLING_TOLERANCE.distance
        };
        let simulation = FlingSimulation::new(
            spring,
            self.value,
            target,
            fling.velocity,
            fling.reduce_motion.unwrap_or(self.reduce_motion),
        );
        self.stop();
        self.start_simulation(ControllerSimulation::Fling(simulation));
    }

    /// Drives the animation according to the given simulation (status `Forward`). The values from the simulation
    /// are clamped to the bounds.
    pub fn animate_with(&mut self, simulation: impl Simulation + 'static) {
        self.stop();
        self.direction = AnimationDirection::Forward;
        self.start_simulation(ControllerSimulation::Other(Box::new(simulation)));
    }

    /// Drives the animation according to the given simulation with a reverse status.
    pub fn animate_back_with(&mut self, simulation: impl Simulation + 'static) {
        self.stop();
        self.direction = AnimationDirection::Reverse;
        self.start_simulation(ControllerSimulation::Other(Box::new(simulation)));
    }

    fn start_simulation(&mut self, simulation: ControllerSimulation) {
        if let ControllerSimulation::Repeating(repeating) = &simulation {
            self.direction_setter(repeating.direction_at(0.0));
        }
        self.value = clamp_double(
            simulation.simulation().x(0.0),
            self.lower_bound,
            self.upper_bound,
        );
        self.run = Run::Animating {
            simulation,
            ticker: Ticker::Started,
            last_elapsed: Duration::ZERO,
        };
        self.status = self.direction_status();
        self.check_status_changed();
    }

    /// Stops running this animation. Sends no notification and leaves the status as it is.
    pub fn stop(&mut self) {
        self.run = Run::Idle;
    }

    fn notify_listeners(&mut self) {
        if let Some(ControllerEvent::Value(last)) = self.events.last_mut() {
            *last = self.value;
        } else {
            self.events.push(ControllerEvent::Value(self.value));
        }
    }

    fn check_status_changed(&mut self) {
        let new_status = self.status;
        if self.last_reported_status != new_status {
            self.last_reported_status = new_status;
            self.events.push(ControllerEvent::Status(new_status));
        }
    }

    /// Advances to the frame at `now` (Flutter's `_tick`); `os_reduce_motion` is `App::reduce_motion`. Returns
    /// whether the controller still runs (and so wants another frame).
    pub fn tick(&mut self, now: Instant, os_reduce_motion: bool) -> bool {
        let Run::Animating {
            simulation,
            ticker,
            last_elapsed,
        } = &mut self.run
        else {
            return false;
        };
        // A run answers reduce motion on its first frame, the first time the OS setting is known (a run started
        // from a click has seen no frame yet).
        let reaction = match ticker {
            Ticker::Started => simulation
                .reduce_motion(self.reduce_motion)
                .reaction(self.kind, os_reduce_motion),
            Ticker::Ticking { .. } => None,
        };
        match reaction {
            None => {}
            // Ideally, the framework would be able to handle zero duration animations; however, the common
            // pattern of an eternally repeating animation might cause an endless loop if it weren't delayed
            // for at least one frame.
            // Instead, it's run at 5% of the normal duration to limit most animations to a single frame.
            Some(Reduced::Faster) => simulation.run_faster(),
            Some(Reduced::Jump) => {
                if let Some(end) = simulation.end() {
                    self.value = clamp_double(end, self.lower_bound, self.upper_bound);
                }
                self.status = self.end_status();
                self.stop();
                self.notify_listeners();
                self.check_status_changed();
                return false;
            }
        }
        let elapsed = ticker.elapsed(now);
        *last_elapsed = elapsed;
        let elapsed_in_seconds = elapsed.as_secs_f64();
        let direction = match simulation {
            ControllerSimulation::Repeating(repeating) => {
                Some(repeating.direction_at(elapsed_in_seconds))
            }
            ControllerSimulation::Interpolation(_)
            | ControllerSimulation::Fling(_)
            | ControllerSimulation::Other(_) => None,
        };
        let x = simulation.simulation().x(elapsed_in_seconds);
        let done = simulation.simulation().is_done(elapsed_in_seconds);
        if let Some(direction) = direction {
            self.direction_setter(direction);
        }
        self.value = clamp_double(x, self.lower_bound, self.upper_bound);
        if done {
            self.status = self.end_status();
            self.stop();
        }
        self.notify_listeners();
        self.check_status_changed();
        self.is_animating()
    }
}

impl Default for AnimationController {
    fn default() -> Self {
        Self::new()
    }
}

/// foundation's `clampDouble`: `x` within `min..=max`, never panicking (Rust's `clamp` panics when `min > max` or a
/// bound is NaN).
fn clamp_double(x: f64, min: f64, max: f64) -> f64 {
    x.max(min).min(max)
}
