//! [`Motion`]: an animated value that can be retargeted mid-flight and keeps its velocity (Reanimated's shared value
//! with `withTiming`, `withSpring` and `withDecay`: a new animation starts from the current value and velocity).

use web_time::Instant;

use super::{
    components::{MotionValue, zero},
    decay::Decay,
    driver::{Driver, Release, Transition},
    reduce::ReduceMotion,
    ticker::Ticker,
};

/// Whether a motion moves, and what moves it.
enum State<T> {
    /// At rest: no frames wanted.
    Rest,
    /// A driver moves the value from its first frame on.
    Running {
        driver: Box<dyn Driver<T>>,
        ticker: Ticker,
    },
}

/// An animated value. Start it with [`Self::to`] (timed or spring), [`Self::decay`] or [`Self::drive`]; link it to a
/// gesture or scroll offset with [`Self::set`] and hand the gesture's velocity over with [`Self::release`]. Each
/// start begins at the current value and velocity, so retargeting mid-flight is smooth.
///
/// Pure: [`Self::tick`] advances it to a frame time. In a view, call [`Self::sample`] while rendering: it ticks and
/// asks for the next frame only while the value moves.
pub struct Motion<T: MotionValue> {
    value: T,
    velocity: T,
    state: State<T>,
    reduce_motion: ReduceMotion,
}

impl<T: MotionValue> Motion<T> {
    /// A motion resting at `value`, following the OS reduce-motion setting.
    pub fn new(value: T) -> Self {
        Motion {
            value,
            velocity: zero(),
            state: State::Rest,
            reduce_motion: ReduceMotion::System,
        }
    }

    /// Sets how this motion answers the OS reduce-motion setting: when reduced, a started animation jumps to where
    /// its driver ends.
    pub fn with_reduce_motion(mut self, reduce_motion: ReduceMotion) -> Self {
        self.reduce_motion = reduce_motion;
        self
    }

    /// The value at the last frame.
    pub fn value(&self) -> T {
        self.value.clone()
    }

    /// The velocity at the last frame, in value units per second (zero at rest).
    pub fn velocity(&self) -> T {
        self.velocity.clone()
    }

    /// Whether a driver moves the value (and so the motion wants frames).
    pub fn is_animating(&self) -> bool {
        matches!(self.state, State::Running { .. })
    }

    /// Animates to `target` by a timed or spring transition, from the current value and velocity.
    pub fn to(&mut self, target: T, transition: impl Into<Transition>) {
        let driver = transition
            .into()
            .driver(self.value(), self.velocity(), target);
        self.start(driver);
    }

    /// Coasts from the current velocity to a stop.
    pub fn decay(&mut self, decay: Decay<T>) {
        let driver = Box::new(decay.driver(self.value(), self.velocity()));
        self.start(driver);
    }

    /// Runs the app's own driver.
    pub fn drive(&mut self, driver: impl Driver<T> + 'static) {
        self.start(Box::new(driver));
    }

    /// Sets the value and stops (Flutter's `value` setter): what a gesture or scroll offset does on each move.
    pub fn set(&mut self, value: T) {
        self.value = value;
        self.stop();
    }

    /// Ends a gesture: takes `velocity` (the gesture's, from the velocity tracker) and hands it to `then`.
    pub fn release(&mut self, velocity: T, then: Release<T>) {
        self.velocity = velocity;
        match then {
            Release::To(target, transition) => self.to(target, transition),
            Release::Decay(decay) => self.decay(decay),
        }
    }

    /// Stops where the value is.
    pub fn stop(&mut self) {
        self.velocity = zero();
        self.state = State::Rest;
    }

    fn start(&mut self, driver: Box<dyn Driver<T>>) {
        self.state = State::Running {
            driver,
            ticker: Ticker::Started,
        };
    }

    /// Advances to the frame at `now`; `os_reduce_motion` is `App::reduce_motion`. Returns whether the value still
    /// moves (and so wants another frame).
    pub fn tick(&mut self, now: Instant, os_reduce_motion: bool) -> bool {
        let State::Running { driver, ticker } = &mut self.state else {
            return false;
        };
        if self.reduce_motion.resolve(os_reduce_motion) {
            self.value = driver.reduced(&self.value);
            self.stop();
            return false;
        }
        let frame = driver.frame(ticker.elapsed(now));
        self.value = frame.value;
        self.velocity = frame.velocity;
        if frame.done {
            self.stop();
        }
        !frame.done
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::{Pixels, px};

    use super::*;
    use crate::motion::{Decay, Simulated, Spring, Timing};

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    /// Ticks at 60 Hz from `start` until the motion rests; returns how many frames moved it.
    fn settle<T: MotionValue>(motion: &mut Motion<T>, start: Instant) -> u64 {
        (0..1000)
            .find(|frame| !motion.tick(start + Duration::from_micros(frame * 16_667), false))
            .unwrap_or(1000)
    }

    #[test]
    fn timing_follows_its_curve_and_ends_at_the_target() {
        let start = Instant::now();
        let mut motion = Motion::new(0.0_f32);
        motion.to(100.0, Timing::new(ms(100), |t: f32| t * t));
        // (time, value)
        let rows = [(0, 0.0), (50, 25.0), (100, 100.0)];
        for (time, value) in rows {
            motion.tick(start + ms(time), false);
            assert!(
                (motion.value() - value).abs() < 1e-3,
                "at {time} ms: {}",
                motion.value()
            );
        }
        assert!(!motion.tick(start + ms(101), false));
        assert_eq!((motion.value(), motion.velocity()), (100.0, 0.0));
    }

    #[test]
    fn retargeting_a_spring_keeps_its_velocity() {
        let start = Instant::now();
        let mut motion = Motion::new(px(0.));
        motion.to(px(100.), Spring::default());
        motion.tick(start, false);
        motion.tick(start + ms(50), false);
        let (value, velocity) = (motion.value(), motion.velocity());
        assert!(velocity > px(0.));
        // Retarget further on, from where it is: the next frame carries on at its speed, not from rest.
        motion.to(px(200.), Spring::default());
        motion.tick(start + ms(50), false);
        assert!((motion.value() - value).abs() < px(1e-3) && motion.velocity() == velocity);
        motion.tick(start + ms(66), false);
        let from_rest = {
            let mut rest = Motion::new(value);
            rest.to(px(200.), Spring::default());
            rest.tick(start, false);
            rest.tick(start + ms(16), false);
            rest.value()
        };
        assert!(
            motion.value() > from_rest,
            "{:?} <= {from_rest:?}",
            motion.value()
        );
    }

    #[test]
    fn a_gesture_hands_its_velocity_to_a_decay() {
        let start = Instant::now();
        let mut motion: Motion<Pixels> = Motion::new(px(0.));
        // The gesture moves the value directly; no frames.
        motion.set(px(40.));
        assert!(!motion.is_animating() && !motion.tick(start, false));
        motion.release(px(1000.), Release::Decay(Decay::new()));
        assert!(motion.is_animating());
        let frames = settle(&mut motion, start);
        assert!(frames > 10, "coasted {frames} frames");
        assert!(motion.value() > px(40.) && motion.velocity() == px(0.));
    }

    #[test]
    fn a_clamped_decay_stops_at_the_bound() {
        let start = Instant::now();
        let mut motion = Motion::new(0.0_f32);
        motion.release(5000.0, Release::Decay(Decay::new().clamp(-10.0, 100.0)));
        settle(&mut motion, start);
        assert_eq!(motion.value(), 100.0);
    }

    #[test]
    fn a_rubber_band_decay_springs_back_to_the_bound() {
        let start = Instant::now();
        let mut motion = Motion::new(0.0_f32);
        motion.release(
            5000.0,
            Release::Decay(Decay::new().rubber_band(-10.0, 100.0)),
        );
        let mut furthest = 0.0_f32;
        for frame in 0..1000 {
            if !motion.tick(start + Duration::from_micros(frame * 16_667), false) {
                break;
            }
            furthest = furthest.max(motion.value());
        }
        assert!(furthest > 100.0, "ran past the bound");
        assert!(
            (motion.value() - 100.0).abs() < 1.0,
            "came back: {}",
            motion.value()
        );
    }

    #[test]
    fn reduced_motion_jumps_to_the_end() {
        // (name, reduce setting, OS reduces, value after one frame)
        let rows = [
            ("system, OS reduces", ReduceMotion::System, true, 100.0),
            ("system, OS animates", ReduceMotion::System, false, 0.0),
            ("always", ReduceMotion::Always, false, 100.0),
            ("never", ReduceMotion::Never, true, 0.0),
        ];
        for (name, reduce, os, value) in rows {
            let mut motion = Motion::new(0.0_f32).with_reduce_motion(reduce);
            motion.to(100.0, Timing::new(ms(300), |t| t));
            motion.tick(Instant::now(), os);
            assert_eq!(motion.value(), value, "{name}");
        }
        // A decay has no target: it clamps into its bounds and stops.
        let mut motion = Motion::new(150.0_f32).with_reduce_motion(ReduceMotion::Always);
        motion.release(1000.0, Release::Decay(Decay::new().clamp(0.0, 100.0)));
        assert!(!motion.tick(Instant::now(), false));
        assert_eq!(motion.value(), 100.0);
    }

    #[test]
    fn any_simulation_drives_a_scalar() {
        use gpui::physics::{FrictionSimulation, Tolerance};
        let start = Instant::now();
        let mut motion = Motion::new(0.0_f32);
        motion.drive(Simulated(FrictionSimulation::new(
            0.135,
            0.0,
            100.0,
            Tolerance::DEFAULT_TOLERANCE,
            0.0,
        )));
        settle(&mut motion, start);
        let final_x = (100.0 / -0.135_f64.ln()) as f32;
        assert!(
            (motion.value() - final_x).abs() < 0.1,
            "{} vs {final_x}",
            motion.value()
        );
    }
}
