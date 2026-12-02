// Ported from flutter/flutter packages/flutter/test/animation/animation_controller_test.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.
//
// Flutter's tests as the spec (AGENTS.md porting rule 6): one row per Flutter test, named after it, its calls and
// `expect`s as steps. `tick(d)` is a frame at time `d` from the row's start, as Flutter's scheduler tester. Listeners
// are the drained `ControllerEvent`s: after each step, statuses go to the status log and values to the value log.
// Dropped: "dispatches memory events" (leak tracking), "Can start the animation when resync() is called" (no
// `resync`), "toString control test" and "Disposed AnimationController toString works" (no `toString`), "methods
// assert _ticker is not null" and the `dispose` half of "error handling" (Rust ownership), "count as negative"
// (`count` is unsigned). Changed: "Can set value during status callback" handles each drained status once (GPUI's
// listeners are deferred, so a listener's own changes reach it after it returns, not re-entrantly); the error rows
// check the `Error` returned in place of the `FlutterError` text; values match within 1e-6 (curves are `f32`), not
// `moreOrLessEquals`'s 1e-10.

use std::{rc::Rc, time::Duration};

use gpui::{SpringConfig, physics::Simulation};
use web_time::Instant;

use super::{
    AnimationController, AnimationStatus, ControllerEvent, Fling, MotionKind, ReduceMotion, Repeat,
};
use crate::{Curves, Error};

use AnimationStatus::{Completed, Dismissed, Forward, Reverse};

/// Flutter's `TestSimulation`: `x(t) = t`, never done.
struct TestSimulation;

impl Simulation for TestSimulation {
    fn x(&self, time: f64) -> f64 {
        time
    }

    fn dx(&self, time: f64) -> f64 {
        time
    }

    fn is_done(&self, _time: f64) -> bool {
        false
    }
}

/// A controller method that can fail for want of a duration.
#[derive(Clone, Copy, Debug)]
enum Call {
    Forward,
    Reverse,
    AnimateTo,
    AnimateBack,
    Repeat,
}

/// One call or `expect` of a Flutter test.
#[derive(Clone, Debug)]
enum Step {
    ForwardFrom(Option<f64>),
    ReverseFrom(Option<f64>),
    Toggle,
    /// `animateTo(target, duration: ms)`.
    AnimateTo(f64, Option<u64>),
    /// `animateTo(controller.value, duration: ms)`.
    AnimateToCurrent(u64),
    /// `animateBack(target)`.
    AnimateBack(f64),
    Repeat(Repeat),
    Fling(Fling),
    AnimateWith,
    Stop,
    Reset,
    SetValue(f64),
    /// `debugSemanticsDisableAnimations`: the OS setting every later `Tick` passes.
    OsReduce(bool),
    /// `tick(Duration(microseconds: n))`.
    Tick(u64),
    Value(f64),
    ValueIn(f64, f64),
    Velocity(f64),
    VelocityIn(f64, f64),
    Status(AnimationStatus),
    ForwardOrCompleted(bool),
    Animating(bool),
    LastElapsed(Duration),
    ReduceMotionIs(ReduceMotion),
    Statuses(&'static [AnimationStatus]),
    Values(&'static [f64]),
    Clear,
    Fails(Call, Error),
}

use Step::*;

/// `tick` at `n` milliseconds.
fn ms(n: u64) -> Step {
    Tick(n * 1000)
}

/// What the row's status listener does.
#[derive(Clone, Copy, PartialEq)]
enum Listener {
    /// Only logs.
    Log,
    /// "Can set value during status callback": on completed or dismissed, `value = 0.0` and `forward()`.
    RestartOnEnd,
}

struct Row {
    name: &'static str,
    controller: AnimationController,
    listener: Listener,
    steps: Vec<Step>,
}

fn row(name: &'static str, controller: AnimationController, steps: Vec<Step>) -> Row {
    Row {
        name,
        controller,
        listener: Listener::Log,
        steps,
    }
}

fn millis(n: u64) -> AnimationController {
    AnimationController::new().with_duration(Duration::from_millis(n))
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < 1e-6
}

/// Runs one row's steps; `Err` names the failing step.
fn run(row: Row) -> Result<(), String> {
    let Row {
        name,
        mut controller,
        listener,
        steps,
    } = row;
    let start = Instant::now();
    let mut os_reduce = false;
    let (mut statuses, mut values) = (Vec::new(), Vec::new());
    for (index, step) in steps.into_iter().enumerate() {
        let fail = |what: String| Err(format!("{name}, step {index} ({step:?}): {what}"));
        let result = match &step {
            ForwardFrom(from) => controller.forward(*from),
            ReverseFrom(from) => controller.reverse(*from),
            Toggle => controller.toggle(None),
            AnimateTo(target, duration) => controller.animate_to(
                *target,
                duration.map(Duration::from_millis),
                Rc::new(Curves::LINEAR),
            ),
            AnimateToCurrent(duration) => controller.animate_to(
                controller.value(),
                Some(Duration::from_millis(*duration)),
                Rc::new(Curves::LINEAR),
            ),
            AnimateBack(target) => controller.animate_back(*target, None, Rc::new(Curves::LINEAR)),
            Repeat(repeat) => controller.repeat(*repeat),
            Fling(fling) => {
                controller.fling(*fling);
                Ok(())
            }
            AnimateWith => {
                controller.animate_with(TestSimulation);
                Ok(())
            }
            Stop => {
                controller.stop();
                Ok(())
            }
            Reset => {
                controller.reset();
                Ok(())
            }
            SetValue(value) => {
                controller.set_value(*value);
                Ok(())
            }
            OsReduce(reduce) => {
                os_reduce = *reduce;
                Ok(())
            }
            Tick(micros) => {
                controller.tick(start + Duration::from_micros(*micros), os_reduce);
                Ok(())
            }
            Fails(call, error) => {
                let result = match call {
                    Call::Forward => controller.forward(None),
                    Call::Reverse => controller.reverse(None),
                    Call::AnimateTo => controller.animate_to(0.8, None, Rc::new(Curves::LINEAR)),
                    Call::AnimateBack => {
                        controller.animate_back(0.8, None, Rc::new(Curves::LINEAR))
                    }
                    Call::Repeat => controller.repeat(super::Repeat::default()),
                };
                if result.as_ref() != Err(error) {
                    return fail(format!("got {result:?}"));
                }
                Ok(())
            }
            Value(_)
            | ValueIn(..)
            | Velocity(_)
            | VelocityIn(..)
            | Status(_)
            | ForwardOrCompleted(_)
            | Animating(_)
            | LastElapsed(_)
            | ReduceMotionIs(_)
            | Statuses(_)
            | Values(_)
            | Clear => Ok(()),
        };
        if let Err(error) = result {
            return fail(format!("{error}"));
        }
        let drained = controller.take_events();
        for event in drained {
            match event {
                ControllerEvent::Value(value) => values.push(value),
                ControllerEvent::Status(status) => {
                    statuses.push(status);
                    if listener == Listener::RestartOnEnd && matches!(status, Completed | Dismissed)
                    {
                        controller.set_value(0.0);
                        controller
                            .forward(None)
                            .map_err(|error| error.to_string())?;
                    }
                }
            }
        }
        // The listener's own changes, logged without calling it again.
        for event in controller.take_events() {
            match event {
                ControllerEvent::Value(value) => values.push(value),
                ControllerEvent::Status(status) => statuses.push(status),
            }
        }
        let checked = match &step {
            Value(expected) => close(controller.value(), *expected),
            ValueIn(low, high) => (*low..=*high).contains(&controller.value()),
            Velocity(expected) => close(controller.velocity(), *expected),
            VelocityIn(low, high) => (*low..=*high).contains(&controller.velocity()),
            Status(status) => controller.status() == *status,
            ForwardOrCompleted(expected) => controller.is_forward_or_completed() == *expected,
            Animating(expected) => controller.is_animating() == *expected,
            LastElapsed(expected) => controller.last_elapsed_duration() == Some(*expected),
            ReduceMotionIs(expected) => controller.reduce_motion == *expected,
            Statuses(expected) => statuses == *expected,
            Values(expected) => {
                values.len() == expected.len()
                    && values.iter().zip(*expected).all(|(a, b)| close(*a, *b))
            }
            Clear => {
                statuses.clear();
                values.clear();
                true
            }
            _ => true,
        };
        if !checked {
            return fail(format!(
                "value {}, velocity {}, status {:?}, statuses {statuses:?}, values {values:?}",
                controller.value(),
                controller.velocity(),
                controller.status()
            ));
        }
    }
    Ok(())
}

fn rows() -> Vec<Row> {
    vec![
        Row {
            name: "Can set value during status callback",
            controller: millis(100),
            listener: Listener::RestartOnEnd,
            steps: vec![
                ForwardFrom(None),
                Statuses(&[Forward]),
                Tick(1_000_000),
                Statuses(&[Forward]),
                Tick(2_000_000),
                Statuses(&[Forward, Completed, Dismissed, Forward]),
            ],
        },
        row(
            "Receives status callbacks for forward and reverse",
            millis(100),
            vec![
                Values(&[]),
                Statuses(&[]),
                ForwardFrom(None),
                Statuses(&[Forward]),
                Values(&[]),
                ReverseFrom(None),
                Statuses(&[Forward, Dismissed]),
                Values(&[]),
                ReverseFrom(None),
                Statuses(&[Forward, Dismissed]),
                Values(&[]),
                Clear,
                ForwardFrom(None),
                Statuses(&[Forward]),
                Values(&[]),
                ForwardFrom(None),
                Statuses(&[Forward]),
                Values(&[]),
                ReverseFrom(None),
                Clear,
                Tick(10_000_000),
                Tick(20_000_000),
                Tick(30_000_000),
                Tick(40_000_000),
                Statuses(&[]),
                Values(&[]),
            ],
        ),
        row(
            "Forward and reverse from values",
            millis(100),
            vec![
                ReverseFrom(Some(0.2)),
                Statuses(&[Reverse]),
                Values(&[0.2]),
                Value(0.2),
                Clear,
                ForwardFrom(Some(0.0)),
                Statuses(&[Dismissed, Forward]),
                Values(&[0.0]),
                Value(0.0),
            ],
        ),
        row(
            "Forward and reverse with different durations",
            millis(100).with_reverse_duration(Duration::from_millis(50)),
            vec![
                ForwardFrom(None),
                ms(10),
                ms(30),
                Value(0.2),
                ms(60),
                Value(0.5),
                ms(90),
                Value(0.8),
                ms(120),
                Value(1.0),
                Stop,
                ReverseFrom(None),
                ms(210),
                ms(220),
                Value(0.8),
                ms(230),
                Value(0.6),
                ms(240),
                Value(0.4),
                ms(260),
                Value(0.0),
                Stop,
            ],
        ),
        row(
            "Forward and reverse with different durations (swap which duration is longer)",
            millis(50).with_reverse_duration(Duration::from_millis(100)),
            vec![
                ForwardFrom(None),
                ms(10),
                ms(30),
                Value(0.4),
                ms(60),
                Value(1.0),
                ms(90),
                Value(1.0),
                Stop,
                ReverseFrom(None),
                ms(210),
                ms(220),
                Value(0.9),
                ms(230),
                Value(0.8),
                ms(240),
                Value(0.7),
                ms(260),
                Value(0.5),
                ms(310),
                Value(0.0),
                Stop,
            ],
        ),
        row(
            "toggle() with different durations",
            millis(100).with_reverse_duration(Duration::from_millis(50)),
            vec![
                Toggle,
                ms(10),
                ms(30),
                Value(0.2),
                ms(60),
                Value(0.5),
                ms(90),
                Value(0.8),
                ms(120),
                Value(1.0),
                Stop,
                Toggle,
                ms(210),
                ms(220),
                Value(0.8),
                ms(230),
                Value(0.6),
                ms(240),
                Value(0.4),
                ms(260),
                Value(0.0),
                Stop,
            ],
        ),
        row(
            "toggle() with different durations (swap which duration is longer)",
            millis(50).with_reverse_duration(Duration::from_millis(100)),
            vec![
                Toggle,
                ms(10),
                ms(30),
                Value(0.4),
                ms(60),
                Value(1.0),
                ms(90),
                Value(1.0),
                Stop,
                Toggle,
                ms(210),
                ms(220),
                Value(0.9),
                ms(230),
                Value(0.8),
                ms(240),
                Value(0.7),
                ms(260),
                Value(0.5),
                ms(310),
                Value(0.0),
                Stop,
            ],
        ),
        row(
            "toggle() acts correctly based on the animation state",
            millis(100).with_reverse_duration(Duration::from_millis(100)),
            vec![
                ForwardFrom(None),
                Status(Forward),
                ForwardOrCompleted(true),
                ms(10),
                ms(60),
                Value(0.5),
                ForwardOrCompleted(true),
                Toggle,
                ms(10),
                Status(Reverse),
                ForwardOrCompleted(false),
                ms(110),
                Value(0.0),
                Status(Dismissed),
                ForwardOrCompleted(false),
            ],
        ),
        row(
            "Forward only from value",
            millis(100),
            vec![
                ForwardFrom(Some(0.2)),
                Statuses(&[Forward]),
                Values(&[0.2]),
                Value(0.2),
            ],
        ),
        row(
            "Can fling to upper and lower bounds",
            millis(100),
            vec![
                Fling(super::Fling::default()),
                ms(1000),
                ms(2000),
                Value(1.0),
                Stop,
            ],
        ),
        row(
            "Can fling to upper and lower bounds (large range)",
            AnimationController::with_bounds(-30.0, 45.0).with_duration(Duration::from_millis(100)),
            vec![
                Fling(super::Fling::default()),
                ms(3000),
                ms(4000),
                Value(45.0),
                Fling(super::Fling {
                    velocity: -1.0,
                    ..super::Fling::default()
                }),
                ms(5000),
                ms(6000),
                Value(-30.0),
                Stop,
            ],
        ),
        row(
            "lastElapsedDuration control test",
            millis(100),
            vec![
                ForwardFrom(None),
                ms(20),
                ms(30),
                ms(40),
                LastElapsed(Duration::from_millis(20)),
                Stop,
            ],
        ),
        row(
            "velocity test - linear",
            millis(1000),
            vec![
                // mid-flight
                ForwardFrom(None),
                ms(0),
                ms(500),
                VelocityIn(0.9, 1.1),
                // edges
                ForwardFrom(None),
                VelocityIn(0.4, 0.6),
                ms(0),
                VelocityIn(0.4, 0.6),
                ms(5),
                VelocityIn(0.9, 1.1),
                ForwardFrom(Some(0.5)),
                VelocityIn(0.4, 0.6),
                ms(0),
                VelocityIn(0.4, 0.6),
                ms(5),
                VelocityIn(0.9, 1.1),
                // stopped
                ForwardFrom(Some(1.0)),
                Velocity(0.0),
                ms(0),
                Velocity(0.0),
                ms(500),
                Velocity(0.0),
                ForwardFrom(None),
                ms(0),
                ms(1000),
                Velocity(0.0),
                Stop,
            ],
        ),
        row(
            "AnimationController error handling",
            AnimationController::new(),
            vec![
                Fails(Call::Forward, Error::NoDuration("forward")),
                Fails(Call::Reverse, Error::NoDuration("reverse")),
                Fails(Call::AnimateTo, Error::NoDuration("animateTo")),
                Fails(Call::Repeat, Error::NoDuration("repeat")),
            ],
        ),
        row(
            "AnimationController repeat() throws if period is not specified",
            AnimationController::new(),
            vec![
                Fails(Call::Repeat, Error::NoDuration("repeat")),
                Fails(Call::Repeat, Error::NoDuration("repeat")),
            ],
        ),
        row(
            "Do not animate if already at target",
            AnimationController::new().at(0.5),
            vec![
                Value(0.5),
                AnimateTo(0.5, Some(100)),
                Statuses(&[Completed]),
                Value(0.5),
            ],
        ),
        row(
            "Do not animate to upperBound if already at upperBound",
            AnimationController::new().at(1.0),
            vec![
                Value(1.0),
                AnimateTo(1.0, Some(100)),
                Statuses(&[Completed]),
                Value(1.0),
            ],
        ),
        row(
            "Do not animate to lowerBound if already at lowerBound",
            AnimationController::new().at(0.0),
            vec![
                Value(0.0),
                AnimateTo(0.0, Some(100)),
                Statuses(&[Completed]),
                Value(0.0),
            ],
        ),
        row(
            "Do not animate if already at target mid-flight (forward)",
            millis(1000),
            vec![
                Value(0.0),
                ForwardFrom(None),
                ms(0),
                ms(500),
                ValueIn(0.4, 0.6),
                Statuses(&[Forward]),
                AnimateToCurrent(100),
                Statuses(&[Forward, Completed]),
                ValueIn(0.4, 0.6),
            ],
        ),
        row(
            "Do not animate if already at target mid-flight (reverse)",
            millis(1000).at(1.0),
            vec![
                Value(1.0),
                ReverseFrom(None),
                ms(0),
                ms(500),
                ValueIn(0.4, 0.6),
                Statuses(&[Reverse]),
                AnimateToCurrent(100),
                Statuses(&[Reverse, Completed]),
                ValueIn(0.4, 0.6),
            ],
        ),
        row(
            "animateTo can deal with duration == Duration.zero",
            millis(100),
            vec![
                ForwardFrom(Some(0.2)),
                Value(0.2),
                AnimateTo(1.0, Some(0)),
                Animating(false),
                Value(1.0),
            ],
        ),
        row(
            "resetting animation works at all phases",
            millis(100),
            vec![
                Value(0.0),
                Status(Dismissed),
                Reset,
                Value(0.0),
                Status(Dismissed),
                Clear,
                ForwardFrom(None),
                ms(0),
                ms(50),
                Status(Forward),
                Reset,
                Value(0.0),
                Status(Dismissed),
                Statuses(&[Forward, Dismissed]),
                SetValue(1.0),
                Clear,
                ReverseFrom(None),
                ms(0),
                ms(50),
                Status(Reverse),
                Reset,
                Value(0.0),
                Status(Dismissed),
                Statuses(&[Reverse, Dismissed]),
                Clear,
                ForwardFrom(None),
                ms(0),
                ms(150),
                Status(Completed),
                Reset,
                Value(0.0),
                Status(Dismissed),
                Statuses(&[Forward, Completed, Dismissed]),
            ],
        ),
        row(
            "setting value directly sets correct status",
            AnimationController::new(),
            vec![
                Value(0.0),
                Status(Dismissed),
                SetValue(0.5),
                Status(Forward),
                SetValue(1.0),
                Status(Completed),
                SetValue(0.5),
                Status(Forward),
                SetValue(0.0),
                Status(Dismissed),
            ],
        ),
        row(
            "animateTo sets correct status",
            millis(100),
            vec![
                Status(Dismissed),
                AnimateTo(0.5, None),
                ms(0),
                ms(150),
                Value(0.5),
                Statuses(&[Forward, Completed]),
                Clear,
                AnimateTo(1.0, None),
                ms(0),
                ms(150),
                Value(1.0),
                Statuses(&[Forward, Completed]),
                Clear,
                AnimateTo(0.5, None),
                ms(0),
                ms(150),
                Value(0.5),
                Statuses(&[Forward, Completed]),
                Clear,
                AnimateTo(0.0, None),
                ms(0),
                ms(150),
                Value(0.0),
                Statuses(&[Forward, Completed]),
            ],
        ),
        row(
            "after a reverse call animateTo sets correct status",
            millis(100).at(1.0),
            vec![
                Value(1.0),
                Status(Completed),
                ReverseFrom(None),
                ms(0),
                ms(150),
                Value(0.0),
                Statuses(&[Reverse, Dismissed]),
                Clear,
                AnimateTo(0.5, None),
                ms(0),
                ms(150),
                Value(0.5),
                Statuses(&[Forward, Completed]),
            ],
        ),
        row(
            "after a forward call animateTo sets correct status",
            millis(100),
            vec![
                Status(Dismissed),
                ForwardFrom(None),
                ms(0),
                ms(150),
                Value(1.0),
                Statuses(&[Forward, Completed]),
                Clear,
                AnimateTo(0.5, None),
                ms(0),
                ms(150),
                Value(0.5),
                Statuses(&[Forward, Completed]),
            ],
        ),
        row(
            "calling repeat with reverse set to true makes the animation alternate between lowerBound and \
             upperBound values on each repeat",
            millis(100),
            vec![
                Repeat(super::Repeat {
                    reverse: true,
                    ..Default::default()
                }),
                ms(0),
                ms(25),
                Value(0.25),
                ms(0),
                ms(125),
                Value(0.75),
                Reset,
                SetValue(1.0),
                Value(1.0),
                Repeat(super::Repeat {
                    reverse: true,
                    ..Default::default()
                }),
                ms(0),
                ms(25),
                Value(0.75),
                ms(0),
                ms(125),
                Value(0.25),
                Reset,
                SetValue(0.5),
                Value(0.5),
                Repeat(super::Repeat {
                    reverse: true,
                    ..Default::default()
                }),
                ms(0),
                ms(50),
                Value(1.0),
                ms(0),
                ms(150),
                Value(0.0),
            ],
        ),
        row(
            "calling repeat with specified min and max values between 0 and 1 makes the animation alternate \
             between min and max values on each repeat",
            millis(100),
            vec![
                Repeat(super::Repeat {
                    reverse: true,
                    min: Some(0.5),
                    max: Some(1.0),
                    ..Default::default()
                }),
                ms(0),
                ms(50),
                Value(0.75),
                ms(0),
                ms(100),
                Value(1.0),
                ms(0),
                ms(200),
                Value(0.5),
                Reset,
                SetValue(0.0),
                Repeat(super::Repeat {
                    reverse: true,
                    min: Some(1.0),
                    max: Some(1.0),
                    ..Default::default()
                }),
                ms(0),
                ms(25),
                Value(1.0),
                ms(0),
                ms(125),
                Value(1.0),
                Reset,
                SetValue(0.2),
                Repeat(super::Repeat {
                    reverse: true,
                    min: Some(0.2),
                    max: Some(0.6),
                    ..Default::default()
                }),
                ms(0),
                ms(50),
                Value(0.4),
            ],
        ),
        row(
            "calling repeat with negative min value and positive max value makes the animation alternate between \
             min and max values on each repeat",
            AnimationController::with_bounds(-1.0, 3.0)
                .at(1.0)
                .with_duration(Duration::from_millis(100)),
            vec![
                Value(1.0),
                Repeat(super::Repeat {
                    min: Some(1.0),
                    max: Some(3.0),
                    ..Default::default()
                }),
                ms(0),
                Value(1.0),
                ms(50),
                Value(2.0),
                Reset,
                SetValue(0.0),
                Repeat(super::Repeat {
                    min: Some(-1.0),
                    max: Some(3.0),
                    ..Default::default()
                }),
                ms(0),
                Value(0.0),
                ms(25),
                Value(1.0),
            ],
        ),
        row(
            "AnimationBehavior: Default values for constructor",
            AnimationController::new(),
            vec![ReduceMotionIs(ReduceMotion::System)],
        ),
        row(
            "AnimationBehavior: Default values for constructor (unbounded)",
            AnimationController::unbounded(0.0),
            vec![ReduceMotionIs(ReduceMotion::Never)],
        ),
        row(
            "AnimationBehavior.preserve runs at normal speed when animatingTo",
            AnimationController::new().with_reduce_motion(ReduceMotion::Never),
            vec![
                OsReduce(true),
                Value(0.0),
                Status(Dismissed),
                AnimateTo(1.0, Some(100)),
                ms(0),
                ms(50),
                Value(0.5),
                Status(Forward),
                ms(0),
                ms(150),
                Value(1.0),
                Status(Completed),
            ],
        ),
        row(
            "AnimationBehavior.normal runs at 20x speed when animatingTo",
            AnimationController::new(),
            vec![
                OsReduce(true),
                Value(0.0),
                Status(Dismissed),
                AnimateTo(1.0, Some(100)),
                ms(0),
                Tick(2500),
                Value(0.5),
                Status(Forward),
                ms(0),
                Tick(6000),
                Value(1.0),
                Status(Completed),
            ],
        ),
        row(
            "Simulations run forward",
            millis(1000),
            vec![AnimateWith, ms(0), ms(2000), Statuses(&[Forward])],
        ),
        row(
            "Simulations run forward even after a reverse run",
            millis(1000),
            vec![
                ReverseFrom(Some(1.0)),
                ms(0),
                ms(2000),
                Statuses(&[Completed, Reverse, Dismissed]),
                Clear,
                AnimateWith,
                ms(0),
                ms(2000),
                Statuses(&[Forward]),
            ],
        ),
        row(
            "Repeating animation with reverse: true report as forward and reverse",
            millis(1000),
            vec![
                Repeat(super::Repeat {
                    reverse: true,
                    ..Default::default()
                }),
                ms(0),
                ms(999),
                Statuses(&[Forward]),
                Clear,
                ms(1000),
                Statuses(&[Reverse]),
            ],
        ),
        row(
            "AnimateBack can runs successfully with just \"reverseDuration\" property set",
            AnimationController::new().with_reverse_duration(Duration::from_secs(2)),
            vec![
                AnimateBack(0.8),
                Statuses(&[Reverse]),
                Clear,
                ms(0),
                ms(2000),
                Statuses(&[Dismissed]),
            ],
        ),
        row(
            "AnimationController forward() will throw an error if there is no default duration",
            AnimationController::new(),
            vec![Fails(Call::Forward, Error::NoDuration("forward"))],
        ),
        row(
            "AnimationController animateTo() will throw an error if there is no explicit duration and default \
             duration",
            AnimationController::new(),
            vec![Fails(Call::AnimateTo, Error::NoDuration("animateTo"))],
        ),
        row(
            "AnimationController reverse() will throw an error if there is no default duration or reverseDuration",
            AnimationController::new(),
            vec![Fails(Call::Reverse, Error::NoDuration("reverse"))],
        ),
        row(
            "AnimationController animateBack() will throw an error if there is no explicit duration and no default \
             duration or reverseDuration",
            AnimationController::new(),
            vec![Fails(Call::AnimateBack, Error::NoDuration("animateBack"))],
        ),
        row(
            "calling repeat by setting count as valid with reverse as false, shall run animation accordingly",
            millis(100),
            vec![
                Value(0.0),
                Repeat(super::Repeat {
                    count: Some(1),
                    ..Default::default()
                }),
                ms(0),
                ms(25),
                Value(0.25),
                ms(50),
                Value(0.5),
                ms(99),
                Value(0.99),
                ms(100),
                Value(0.0),
                Reset,
                Value(0.0),
                Repeat(super::Repeat {
                    count: Some(2),
                    ..Default::default()
                }),
                ms(0),
                ms(25),
                Value(0.25),
                ms(50),
                Value(0.5),
                ms(200),
                Value(0.0),
                Reset,
            ],
        ),
        row(
            "calling repeat by setting count as valid with reverse as true, shall run animation accordingly",
            millis(100),
            vec![
                Value(0.0),
                Repeat(super::Repeat {
                    reverse: true,
                    count: Some(4),
                    ..Default::default()
                }),
                ms(0),
                ms(25),
                Value(0.25),
                ms(50),
                Value(0.5),
                ms(99),
                Value(0.99),
                ms(100),
                Value(1.0),
                ms(60),
                Value(0.6),
                Reset,
            ],
        ),
    ]
}

#[test]
fn animation_controller_test() {
    let failures: Vec<String> = rows()
        .into_iter()
        .filter_map(|row| run(row).err())
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Parallax's rows on the same runner: reduce motion decided on the first tick, its `MotionKind` rows, and inputs
/// Flutter's `Duration *` would throw on.
#[test]
fn parallax_controller_rows() {
    let chain = || millis(1000).with_kind(MotionKind::Chain);
    let rows = vec![
        row(
            "forward before the first tick, the OS reduces: 5% of the duration",
            millis(1000),
            vec![
                ForwardFrom(None),
                OsReduce(true),
                ms(0),
                ms(51),
                Value(1.0),
                Status(Completed),
            ],
        ),
        row(
            "a fling before the first tick, the OS reduces: thrown 200 times harder",
            millis(1000),
            vec![
                Fling(super::Fling::default()),
                OsReduce(true),
                ms(0),
                ms(50),
                ValueIn(0.9, 1.0),
            ],
        ),
        row(
            "a jumping kind lands on its first tick",
            chain(),
            vec![
                OsReduce(true),
                ForwardFrom(None),
                Status(Forward),
                ms(0),
                Value(1.0),
                Status(Completed),
                Animating(false),
            ],
        ),
        row(
            "a jumping kind's reverse lands at the lower bound",
            chain(),
            vec![
                OsReduce(true),
                ReverseFrom(Some(1.0)),
                ms(0),
                Value(0.0),
                Status(Dismissed),
            ],
        ),
        row(
            "a jumping kind's repeat lands at its upper end and stops",
            chain(),
            vec![
                OsReduce(true),
                Repeat(super::Repeat {
                    reverse: true,
                    ..Default::default()
                }),
                ms(0),
                Value(1.0),
                Animating(false),
            ],
        ),
        row(
            "a jumping kind that never reduces runs",
            chain().with_reduce_motion(ReduceMotion::Never),
            vec![
                OsReduce(true),
                ForwardFrom(None),
                ms(0),
                ms(500),
                Value(0.5),
            ],
        ),
        row(
            "equal bounds: forward completes at once",
            AnimationController::with_bounds(1.0, 1.0).with_duration(Duration::from_millis(100)),
            vec![ForwardFrom(None), Value(1.0), Status(Completed)],
        ),
        row(
            "a target far past the bounds jumps to the bound",
            millis(100),
            vec![AnimateTo(1e30, None), Value(1.0), Status(Completed)],
        ),
    ];
    let failures: Vec<String> = rows.into_iter().filter_map(|row| run(row).err()).collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// `ReverseAnimation`'s status: each status and its reversal.
#[test]
fn status_reversed_table() {
    let rows = [
        (Forward, Reverse),
        (Reverse, Forward),
        (Completed, Dismissed),
        (Dismissed, Completed),
    ];
    for (status, reversed) in rows {
        assert_eq!(status.reversed(), reversed, "{status:?}");
    }
}

/// Calls Parallax rejects where Flutter would run on NaN or forever.
#[test]
fn invalid_calls_are_errors() {
    let curve = || Rc::new(Curves::LINEAR);
    // (name, the call's result, the error)
    let rows: [(&str, Result<(), Error>, &str); 4] = [
        (
            "animateTo NaN",
            millis(100).animate_to(f64::NAN, None, curve()),
            "AnimationController.animateTo() target NaN is not finite",
        ),
        (
            "animateTo infinity",
            millis(100).animate_to(f64::INFINITY, Some(Duration::from_millis(10)), curve()),
            "AnimationController.animateTo() target inf is not finite",
        ),
        (
            "animateBack NaN",
            millis(100).animate_back(f64::NAN, None, curve()),
            "AnimationController.animateBack() target NaN is not finite",
        ),
        (
            "repeat with a zero period",
            millis(100).repeat(super::Repeat {
                period: Some(Duration::ZERO),
                ..Default::default()
            }),
            "AnimationController.repeat() period shall be greater than zero",
        ),
    ];
    for (name, result, error) in rows {
        assert_eq!(
            result.map_err(|error| error.to_string()),
            Err(error.to_string()),
            "{name}"
        );
    }
}

/// Flutter tests that compare two controllers after `tick(0)` and `tick(50 ms)`: the first's value is below the
/// second's.
#[test]
fn animation_controller_comparisons() {
    let slower_fling = Fling {
        spring: Some(SpringConfig::with_damping_ratio(0.01, 10.0, 2.0)),
        ..Fling::default()
    };
    // (Flutter test, OS reduces motion, slower controller's fling, faster controller's fling)
    let rows = [
        (
            "Custom springDescription can be applied",
            false,
            slower_fling,
            Fling::default(),
        ),
        (
            "AnimationBehavior.normal runs \"faster\" than AnimationBehavior.preserve",
            true,
            Fling {
                reduce_motion: Some(ReduceMotion::Never),
                ..Fling::default()
            },
            Fling {
                reduce_motion: Some(ReduceMotion::System),
                ..Fling::default()
            },
        ),
    ];
    for (name, os_reduce, slower, faster) in rows {
        let start = Instant::now();
        let values = [slower, faster].map(|fling| {
            let mut controller = AnimationController::new();
            controller.fling(fling);
            controller.tick(start, os_reduce);
            controller.tick(start + Duration::from_millis(50), os_reduce);
            controller.value()
        });
        assert!(values[0] < values[1], "{name}: {values:?}");
    }
}

/// "calling repeat by setting count as zero shall throw Assertion" (the table's `Fails` calls take no options).
#[test]
fn repeat_count_zero_is_an_error() {
    let mut controller = millis(100);
    let repeat = super::Repeat {
        reverse: true,
        count: Some(0),
        ..Default::default()
    };
    assert_eq!(controller.repeat(repeat), Err(Error::RepeatCount));
}
