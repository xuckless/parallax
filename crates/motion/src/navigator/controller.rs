// stand-in until motion lands: the motion lane ports Flutter's AnimationController in `crate::motion`. This keeps the
// same shape (value 0..1, status, forward/reverse with a duration and a curve) and only what routes need; swap it for
// `crate::motion`'s controller when that lands.
//
// Ported from flutter/flutter packages/flutter/lib/src/animation/animation_controller.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7): `_animateToInternal`, `_internalSetValue`, `forward`, `reverse`,
// `animateTo`, `animateBack`, `_InterpolationSimulation`. Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.

//! A route's animation controller: a value from 0 (dismissed) to 1 (completed) moved over time.

use std::time::Duration;

/// A curve maps linear time (0..1) to progress (0..1). Stand-in until the curves lane lands its `Curve`.
pub type Curve = fn(f32) -> f32;

/// `Curves.linear`.
pub fn linear(t: f32) -> f32 {
    t
}

/// Flutter's `AnimationStatus`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimationStatus {
    /// Stopped at the beginning (value 0).
    Dismissed,
    /// Running from 0 toward 1.
    Forward,
    /// Running from 1 toward 0.
    Reverse,
    /// Stopped at the end (value 1).
    Completed,
}

/// `_AnimationDirection`: which way the last run went, so a stop between the ends keeps its status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    Forward,
    Reverse,
}

/// The run in progress, `_InterpolationSimulation`'s fields.
#[derive(Clone, Copy, Debug)]
struct Run {
    begin: f32,
    end: f32,
    duration: Duration,
    curve: Curve,
    elapsed: Duration,
}

/// Flutter's `AnimationBehavior` scale for `disableAnimations` (reduce motion): a run takes 5% of its duration.
const REDUCED_MOTION_SCALE: f32 = 0.05;

/// The part of Flutter's `AnimationController` a route uses (bounds 0 and 1).
#[derive(Clone, Debug)]
pub struct Controller {
    value: f32,
    status: AnimationStatus,
    direction: Direction,
    duration: Duration,
    reverse_duration: Duration,
    run: Option<Run>,
}

impl Controller {
    /// A dismissed controller whose `forward` takes `duration` and `reverse` takes `reverse_duration`.
    pub fn new(duration: Duration, reverse_duration: Duration) -> Self {
        Self {
            value: 0.,
            status: AnimationStatus::Dismissed,
            direction: Direction::Forward,
            duration,
            reverse_duration,
            run: None,
        }
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn status(&self) -> AnimationStatus {
        self.status
    }

    pub fn is_animating(&self) -> bool {
        self.run.is_some()
    }

    pub fn is_completed(&self) -> bool {
        self.status == AnimationStatus::Completed
    }

    pub fn is_dismissed(&self) -> bool {
        self.status == AnimationStatus::Dismissed
    }

    /// `set value`: stops any run and jumps.
    pub fn set_value(&mut self, value: f32) {
        self.run = None;
        self.value = value.clamp(0., 1.);
        self.status = match (self.value, self.direction) {
            (0., _) => AnimationStatus::Dismissed,
            (1., _) => AnimationStatus::Completed,
            (_, Direction::Forward) => AnimationStatus::Forward,
            (_, Direction::Reverse) => AnimationStatus::Reverse,
        };
    }

    /// `forward()`: to 1 over the remaining part of `duration`.
    pub fn forward(&mut self, reduce_motion: bool) {
        self.direction = Direction::Forward;
        self.animate_to_internal(1., None, linear, reduce_motion);
    }

    /// `reverse()`: to 0 over the remaining part of `reverse_duration`.
    pub fn reverse(&mut self, reduce_motion: bool) {
        self.direction = Direction::Reverse;
        self.animate_to_internal(0., None, linear, reduce_motion);
    }

    /// `animateTo(target, duration:, curve:)`: forward direction, the whole `duration`.
    pub fn animate_to(
        &mut self,
        target: f32,
        duration: Duration,
        curve: Curve,
        reduce_motion: bool,
    ) {
        self.direction = Direction::Forward;
        self.animate_to_internal(target, Some(duration), curve, reduce_motion);
    }

    /// `animateBack(target, duration:, curve:)`: reverse direction, the whole `duration`.
    pub fn animate_back(
        &mut self,
        target: f32,
        duration: Duration,
        curve: Curve,
        reduce_motion: bool,
    ) {
        self.direction = Direction::Reverse;
        self.animate_to_internal(target, Some(duration), curve, reduce_motion);
    }

    fn animate_to_internal(
        &mut self,
        target: f32,
        duration: Option<Duration>,
        curve: Curve,
        reduce_motion: bool,
    ) {
        let duration = match duration {
            None => {
                let remaining_fraction = (target - self.value).abs();
                let direction_duration = match self.direction {
                    Direction::Reverse => self.reverse_duration,
                    Direction::Forward => self.duration,
                };
                direction_duration.mul_f32(remaining_fraction)
            }
            Some(_) if target == self.value => Duration::ZERO,
            Some(duration) => duration,
        };
        self.run = None;
        if duration.is_zero() {
            self.value = target.clamp(0., 1.);
            self.status = self.stopped_status();
            return;
        }
        let scale = if reduce_motion {
            REDUCED_MOTION_SCALE
        } else {
            1.
        };
        self.run = Some(Run {
            begin: self.value,
            end: target,
            duration: duration.mul_f32(scale),
            curve,
            elapsed: Duration::ZERO,
        });
        self.status = match self.direction {
            Direction::Forward => AnimationStatus::Forward,
            Direction::Reverse => AnimationStatus::Reverse,
        };
    }

    /// The status a run ends on: completed going forward, dismissed going back (`_animateToInternal`).
    fn stopped_status(&self) -> AnimationStatus {
        match self.direction {
            Direction::Forward => AnimationStatus::Completed,
            Direction::Reverse => AnimationStatus::Dismissed,
        }
    }

    /// Advances the run by `dt` (`_tick` with `_InterpolationSimulation.x`). Returns whether the value moved.
    pub fn tick(&mut self, dt: Duration) -> bool {
        let Some(mut run) = self.run else {
            return false;
        };
        run.elapsed += dt;
        let t = (run.elapsed.as_secs_f32() / run.duration.as_secs_f32()).clamp(0., 1.);
        if t >= 1. {
            self.value = run.end;
            self.run = None;
            self.status = self.stopped_status();
        } else {
            self.value = run.begin + (run.end - run.begin) * (run.curve)(t);
            self.run = Some(run);
        }
        true
    }
}
