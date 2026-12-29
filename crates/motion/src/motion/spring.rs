// Ported from software-mansion/react-native-reanimated packages/react-native-reanimated/src/animation/spring/
// {spring.ts, springUtils.ts, springConfigs.ts} @ 4.8.0 (9262dae6a2f9ac39aab74f31dc83ce1d4363292a). Copyright (c)
// 2016 Software Mansion. MIT, see third_party/reanimated/LICENSE.
//
// Reanimated's `withSpring` config, start and end rules, on GPUI's own spring: each frame is `SpringConfig::step`
// (upstream spring.rs, the one spring Parallax has; patch 0012 shows it passes Flutter's spring tests), where
// Reanimated evaluates its own closed forms. One spring per component, as Reanimated runs one per key of an object or
// colour. Kept: the config names and defaults, the presets, the duration form (`calculateNewStiffnessToMatchDuration`
// with `bisectRoot`), the energy end rule (`getEnergy`, `isAnimationTerminatingCalculation`, overshoot clamping), the
// 64 ms frame cap and the velocity clip toward the target. Changed: an overdamped spring runs as overdamped (Reanimated
// runs every ratio from 1 up as critically damped); the start energy uses the velocity the spring starts with
// (Reanimated: the config's `velocity`, so a retargeted spring with no config velocity and no displacement ends at
// once). Dropped: `clamp` and `scaleZetaToMatchClamps` (per-scalar bounds), the "triggered twice" continuation, the
// config `velocity` (a motion carries its own; hand one over with `Motion::release`), `checkIfConfigIsValid`'s
// warnings (its rule is kept: an invalid config skips the animation, landing on the target at once; a NaN is invalid
// too, where JavaScript's `NaN <= 0` lets it through, and so is an infinity), `reduceMotion` (per motion, see
// reduce.rs).
//
// `Spring::from_duration_bounce` is ported from flutter/flutter packages/flutter/lib/src/physics/spring_simulation.dart
// (`SpringDescription.withDurationAndBounce`) @ 3.50.1. Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.

use std::time::Duration;

use gpui::{SpringConfig, SpringState};

use super::{
    components::{MAX_COMPONENTS, MotionValue},
    driver::{Driver, Frame, Turn},
};

/// How a spring's stiffness and damping are given (Reanimated's two mutually exclusive config forms).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpringForm {
    /// `{ stiffness, damping }`.
    Physical {
        /// How bouncy the spring is.
        stiffness: f32,
        /// How quickly a spring slows down. Higher damping means the spring will come to rest faster.
        damping: f32,
    },
    /// `{ duration, dampingRatio }`: the stiffness is found when the spring starts, so it settles in 1.5 times the
    /// (perceptual) duration.
    Duration {
        /// Perceptual duration of the animation; the actual duration is 1.5 times this.
        duration: Duration,
        /// How damped the spring is: 1 is critically damped, below 1 underdamped, above 1 overdamped.
        damping_ratio: f32,
    },
}

/// A spring transition (Reanimated's `withSpring` config). Starts from the current value and velocity.
///
/// Reanimated's config names map to fields: `stiffness`/`damping` or `duration`/`dampingRatio` → [`SpringForm`],
/// `mass`, `overshootClamping`, `energyThreshold`; GPUI's [`SpringConfig`] converts with `From`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    /// Stiffness and damping.
    pub form: SpringForm,
    /// The weight of the spring. Reducing this value makes the animation faster.
    pub mass: f32,
    /// Whether a spring can bounce over the target (`true` stops it the moment it would).
    pub overshoot_clamping: bool,
    /// Relative energy threshold below which the spring will snap to the target without further oscillations.
    pub energy_threshold: f32,
}

/// Reanimated's default `energyThreshold`.
const ENERGY_THRESHOLD: f32 = 6e-9;

/// Reanimated's preset configs (springConfigs.ts). To add one: a row here and its doc line.
impl Spring {
    /// `GentleSpringConfig`, Reanimated's default: critically damped, no bounce.
    pub const GENTLE: Spring = Spring::physical(900.0, 120.0, 4.0, false);
    /// `GentleSpringConfigWithDuration`.
    pub const GENTLE_WITH_DURATION: Spring = Spring::duration(550, 1.0, false);
    /// `WigglySpringConfig`: bounces.
    pub const WIGGLY: Spring = Spring::physical(900.0, 90.0, 4.0, false);
    /// `WigglySpringConfigWithDuration`.
    pub const WIGGLY_WITH_DURATION: Spring = Spring::duration(550, 0.75, false);
    /// `SnappySpringConfig`: fast, stops at the target.
    pub const SNAPPY: Spring = Spring::physical(900.0, 110.0, 4.0, true);
    /// `SnappySpringConfigWithDuration`.
    pub const SNAPPY_WITH_DURATION: Spring = Spring::duration(550, 0.92, true);
    /// `Reanimated3DefaultSpringConfig`, Reanimated 3's default.
    pub const REANIMATED_3: Spring = Spring::physical(100.0, 10.0, 1.0, false);
    /// `Reanimated3DefaultSpringConfigWithDuration`.
    pub const REANIMATED_3_WITH_DURATION: Spring = Spring::duration(1333, 0.5, false);

    const fn physical(stiffness: f32, damping: f32, mass: f32, overshoot_clamping: bool) -> Spring {
        Spring {
            form: SpringForm::Physical { stiffness, damping },
            mass,
            overshoot_clamping,
            energy_threshold: ENERGY_THRESHOLD,
        }
    }

    const fn duration(millis: u64, damping_ratio: f32, overshoot_clamping: bool) -> Spring {
        Spring {
            form: SpringForm::Duration {
                duration: Duration::from_millis(millis),
                damping_ratio,
            },
            // The default config's mass (Gentle's), which a duration config keeps.
            mass: 4.0,
            overshoot_clamping,
            energy_threshold: ENERGY_THRESHOLD,
        }
    }

    /// A spring with this stiffness and damping and Reanimated's other defaults (mass 4).
    pub fn with_stiffness(stiffness: f32, damping: f32) -> Spring {
        Spring {
            form: SpringForm::Physical { stiffness, damping },
            ..Spring::GENTLE
        }
    }

    /// A spring that settles in about 1.5 × `duration` at `damping_ratio`, with Reanimated's other defaults.
    pub fn with_duration(duration: Duration, damping_ratio: f32) -> Spring {
        Spring {
            form: SpringForm::Duration {
                duration,
                damping_ratio,
            },
            ..Spring::GENTLE_WITH_DURATION
        }
    }

    /// A spring of `damping_ratio` (1 critically damped, below bounces) and `stiffness`, mass 1: Compose's
    /// `spring(dampingRatio, stiffness)`, Android's `SpringForce`, Flutter's `SpringDescription.withDampingRatio`. It is
    /// GPUI's `SpringConfig::with_damping_ratio(1., stiffness, damping_ratio)`.
    pub fn from_ratio_stiffness(damping_ratio: f32, stiffness: f32) -> Spring {
        SpringConfig::with_damping_ratio(1.0, stiffness, damping_ratio).into()
    }

    /// A spring whose undamped period is `response` with `damping_fraction` as its damping ratio, mass 1: SwiftUI's
    /// `spring(response:dampingFraction:)`. Stiffness is (2π / response)², so `response` is the time of one
    /// oscillation; damping follows from the ratio as in [`Spring::from_ratio_stiffness`].
    pub fn from_response(response: Duration, damping_fraction: f32) -> Spring {
        let angular = std::f32::consts::TAU / response.as_secs_f32();
        Spring::from_ratio_stiffness(damping_fraction, angular * angular)
    }

    /// A spring of perceptual `duration` and `bounce`, mass 1: SwiftUI's `Spring(duration:bounce:)`, Flutter's
    /// `SpringDescription.withDurationAndBounce`. Bounce 0 is critically damped, up to 1 bouncier (1 never stops),
    /// down to −1 more overdamped. Apple's mapping (WWDC23 "Animate with springs"): stiffness (2π / duration)², damping
    /// ratio 1 − bounce from 0 up, 1 / (1 + bounce) below. A bounce of ±1 or past it, a NaN or a zero duration is an
    /// invalid config: the motion lands on the target at once (see `check_if_config_is_valid`).
    pub fn from_duration_bounce(duration: Duration, bounce: f32) -> Spring {
        let damping_ratio = if bounce > 0.0 {
            1.0 - bounce
        } else {
            1.0 / (bounce + 1.0)
        };
        Spring::from_response(duration, damping_ratio)
    }

    /// `checkIfConfigIsValid`: every field the form uses, the mass and the energy threshold must be above zero (a
    /// negative duration can't be written).
    fn check_if_config_is_valid(&self) -> bool {
        // Finite too: a zero `from_response` period gives an infinite stiffness, which would step to NaN.
        let positive = |value: f32| value > 0.0 && value.is_finite();
        let form = match self.form {
            SpringForm::Physical { stiffness, damping } => positive(stiffness) && positive(damping),
            SpringForm::Duration { damping_ratio, .. } => positive(damping_ratio),
        };
        form && positive(self.mass) && positive(self.energy_threshold)
    }

    pub(super) fn driver<T: MotionValue>(
        self,
        from: T,
        velocity: T,
        target: T,
        turn: Turn,
    ) -> SpringDriver<T> {
        let (from, velocity, targets) = (
            from.to_components(),
            velocity.to_components(),
            target.to_components(),
        );
        // `config.skipAnimation = !checkIfConfigIsValid(config)`.
        let skip = !self.check_if_config_is_valid();
        let lanes = std::array::from_fn(|i| {
            (i < T::COMPONENTS).then(|| self.lane(from[i], velocity[i], targets[i], turn, skip))
        });
        SpringDriver {
            spring: self,
            target,
            targets,
            lanes,
            last_elapsed: Duration::ZERO,
        }
    }

    /// `onStart` for one component; `skip` lands it on the target at once.
    fn lane(&self, value: f32, velocity: f32, to_value: f32, turn: Turn, skip: bool) -> Lane {
        let x0 = value - to_value;
        // Clip velocity that would drive the first frame away from the new target.
        // Inertia is only preserved when it already points toward toValue.
        let away = (to_value > value && velocity < 0.0) || (to_value < value && velocity > 0.0);
        let velocity = match (away, turn) {
            (true, Turn::Stops) => 0.0,
            (true, Turn::KeepsSpeed) | (false, _) => velocity,
        };
        let (config, skip) = match self.form {
            SpringForm::Physical { stiffness, damping } => {
                (SpringConfig::new(stiffness, damping, self.mass), skip)
            }
            SpringForm::Duration {
                duration,
                damping_ratio,
            } => {
                let stiffness = calculate_new_stiffness_to_match_duration(
                    f64::from(x0),
                    f64::from(velocity),
                    duration,
                    f64::from(damping_ratio),
                    f64::from(self.energy_threshold),
                    f64::from(self.mass),
                ) as f32;
                (
                    SpringConfig::with_damping_ratio(self.mass, stiffness, damping_ratio),
                    skip || duration.is_zero(),
                )
            }
        };
        let initial_energy = get_energy(x0, velocity, config.stiffness, config.mass);
        Lane {
            config,
            state: SpringState {
                position: value,
                velocity,
            },
            start_value: x0,
            away: away && turn == Turn::KeepsSpeed,
            initial_energy,
            done: skip || initial_energy == 0.0,
        }
    }
}

impl Default for Spring {
    fn default() -> Self {
        Spring::GENTLE
    }
}

impl From<SpringConfig> for Spring {
    fn from(config: SpringConfig) -> Self {
        Spring {
            form: SpringForm::Physical {
                stiffness: config.stiffness,
                damping: config.damping,
            },
            mass: config.mass,
            overshoot_clamping: false,
            energy_threshold: ENERGY_THRESHOLD,
        }
    }
}

/// One component's spring.
#[derive(Clone, Copy, Debug)]
struct Lane {
    config: SpringConfig,
    state: SpringState,
    /// Reanimated's `startValue`: the start's displacement from the target.
    start_value: f32,
    /// Sent back at speed: it first goes on past its start, which is no overshoot.
    away: bool,
    initial_energy: f32,
    done: bool,
}

/// A running spring, one lane per component.
pub(super) struct SpringDriver<T> {
    spring: Spring,
    target: T,
    targets: [f32; MAX_COMPONENTS],
    lanes: [Option<Lane>; MAX_COMPONENTS],
    last_elapsed: Duration,
}

/// Reanimated's frame cap: a frame never advances a spring by more than 64 ms.
const MAX_FRAME: Duration = Duration::from_millis(64);

impl<T: MotionValue> Driver<T> for SpringDriver<T> {
    fn frame(&mut self, elapsed: Duration) -> Frame<T> {
        let delta_time = elapsed
            .saturating_sub(self.last_elapsed)
            .min(MAX_FRAME)
            .as_secs_f32();
        self.last_elapsed = elapsed;
        let mut position = [0.; MAX_COMPONENTS];
        let mut velocity = [0.; MAX_COMPONENTS];
        let mut done = true;
        for (i, lane) in self.lanes.iter_mut().enumerate() {
            let Some(lane) = lane else { continue };
            let to_value = self.targets[i];
            if !lane.done {
                lane.state = lane.config.step(lane.state, to_value, delta_time);
                if is_animation_terminating(lane, to_value, &self.spring) {
                    lane.state = SpringState {
                        position: to_value,
                        velocity: 0.0,
                    };
                    lane.done = true;
                }
            }
            if lane.done {
                lane.state = SpringState {
                    position: to_value,
                    velocity: 0.0,
                };
            }
            position[i] = lane.state.position;
            velocity[i] = lane.state.velocity;
            done &= lane.done;
        }
        Frame {
            value: if done {
                self.target.clone()
            } else {
                T::from_components(position)
            },
            velocity: T::from_components(velocity),
            done,
        }
    }

    fn reduced(&self, _current: &T) -> T {
        self.target.clone()
    }
}

/// `isAnimationTerminatingCalculation`.
fn is_animation_terminating(lane: &Lane, to_value: f32, spring: &Spring) -> bool {
    let current = lane.state.position;
    let start_value = lane.start_value;
    if spring.overshoot_clamping {
        let left_bound = if start_value >= 0.0 {
            to_value
        } else {
            to_value + start_value
        };
        let right_bound = left_bound + start_value.abs();
        let (low, high) = match (lane.away, start_value >= 0.0) {
            (true, true) => (left_bound, f32::INFINITY),
            (true, false) => (f32::NEG_INFINITY, right_bound),
            (false, _) => (left_bound, right_bound),
        };
        if current < low || current > high {
            return true;
        }
    }
    let current_energy = get_energy(
        to_value - current,
        lane.state.velocity,
        lane.config.stiffness,
        lane.config.mass,
    );
    lane.initial_energy == 0.0 || current_energy / lane.initial_energy <= spring.energy_threshold
}

/// `getEnergy`.
fn get_energy(displacement: f32, velocity: f32, stiffness: f32, mass: f32) -> f32 {
    let potential_energy = 0.5 * stiffness * displacement.powi(2);
    let kinetic_energy = 0.5 * mass * velocity.powi(2);
    potential_energy + kinetic_energy
}

/// `bisectRoot`.
fn bisect_root(
    mut min: f64,
    mut max: f64,
    func: impl Fn(f64) -> f64,
    precision: f64,
    max_iterations: u32,
) -> f64 {
    let direction = if func(max) >= func(min) { 1.0 } else { -1.0 };
    let mut idx = max_iterations;
    let mut current = (max + min) / 2.0;
    while func(current).abs() > precision && idx > 0 {
        idx -= 1;
        if func(current) * direction < 0.0 {
            min = current;
        } else {
            max = current;
        }
        current = (min + max) / 2.0;
    }
    current
}

/// `calculateNewStiffnessToMatchDuration`: the stiffness whose energy, 1.5 × `target_duration` in, is the threshold
/// fraction of the start's.
fn calculate_new_stiffness_to_match_duration(
    x0: f64,
    v0: f64,
    target_duration: Duration,
    zeta: f64,
    threshold: f64,
    m: f64,
) -> f64 {
    //          ⎛ ⎛ c⎞           ⎞
    //          ⎜-⎜──⎟ ⋅ duration⎟
    //          ⎝ ⎝2m⎠           ⎠
    //     A ⋅ e                   = threshold
    let energy_diff_for_stiffness = |stiffness: f64| {
        let perceptual_coefficient = 1.5;
        let settling_duration = target_duration.as_secs_f64() * perceptual_coefficient;
        let omega0 = (stiffness / m).sqrt() * zeta;
        let xtk =
            (x0 + (v0 + x0 * omega0) * settling_duration) * (-omega0 * settling_duration).exp();
        let vtk = (x0 + (v0 + x0 * omega0) * settling_duration)
            * (-omega0 * settling_duration).exp()
            * -omega0
            + (v0 + x0 * omega0) * (-omega0 * settling_duration).exp();
        let e0 = f64::from(get_energy(x0 as f32, v0 as f32, stiffness as f32, m as f32));
        let etk = f64::from(get_energy(
            xtk as f32,
            vtk as f32,
            stiffness as f32,
            m as f32,
        ));
        let energy_fraction = etk / e0;
        energy_fraction - threshold
    };
    // Experimentally seems to be good enough.
    let precision = threshold * 1e-3;
    // Bisection turns out to be much faster than Newton's method in our case.
    // Stiffness for 8ms animation doesn't exceed 2e3, we add some safety margin on top of that.
    bisect_root(f64::EPSILON, 8e3, energy_diff_for_stiffness, precision, 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The constructors as GPUI's `SpringConfig` (G12): (name, spring, the config it must equal, its (ω₀, ζ)).
    #[test]
    fn constructors_equal_gpuis_spring_config() {
        let tau = std::f32::consts::TAU;
        #[rustfmt::skip]
        let rows: [(&str, Spring, SpringConfig, (f32, f32)); 4] = [
            // Compose's `Spring.DampingRatioMediumBouncy` at `Spring.StiffnessMedium`.
            ("ratio and stiffness", Spring::from_ratio_stiffness(0.5, 1500.),
                SpringConfig::with_damping_ratio(1., 1500., 0.5), (1500f32.sqrt(), 0.5)),
            ("critically damped", Spring::from_ratio_stiffness(1., 400.),
                SpringConfig::new(400., 40., 1.), (20., 1.)),
            // SwiftUI's default `spring()`: response 0.55 s, damping fraction 0.825.
            ("response and fraction", Spring::from_response(Duration::from_millis(550), 0.825),
                SpringConfig::with_damping_ratio(1., (tau / 0.55).powi(2), 0.825), (tau / 0.55, 0.825)),
            ("a one-second period", Spring::from_response(Duration::from_secs(1), 1.),
                SpringConfig::new(tau * tau, 2. * tau, 1.), (tau, 1.)),
        ];
        for (name, spring, config, (omega, zeta)) in rows {
            let close = |a: f32, b: f32| (a - b).abs() <= 1e-3 * b.abs().max(1.);
            // A duration form fails every comparison below.
            let (stiffness, damping) = match spring.form {
                SpringForm::Physical { stiffness, damping } => (stiffness, damping),
                SpringForm::Duration { .. } => (f32::NAN, f32::NAN),
            };
            let got = SpringConfig::new(stiffness, damping, spring.mass);
            assert!(
                close(got.stiffness, config.stiffness)
                    && close(got.damping, config.damping)
                    && close(got.mass, config.mass),
                "{name}: {got:?} vs {config:?}"
            );
            let (w, z) = got.canonical();
            assert!(close(w, omega) && close(z, zeta), "{name}: ({w}, {z})");
        }
    }

    /// Runs a spring on one value at 60 Hz until it settles; returns the frames.
    fn run(spring: Spring, from: f32, velocity: f32, to: f32) -> Vec<Frame<f32>> {
        let mut driver = spring.driver(from, velocity, to, Turn::Stops);
        let mut frames = Vec::new();
        for frame in 0..600u64 {
            let next = driver.frame(Duration::from_micros(frame * 16_667));
            let done = next.done;
            frames.push(next);
            if done {
                break;
            }
        }
        frames
    }

    #[test]
    fn presets_settle_at_the_target() {
        let presets = [
            ("GENTLE", Spring::GENTLE),
            ("GENTLE_WITH_DURATION", Spring::GENTLE_WITH_DURATION),
            ("WIGGLY", Spring::WIGGLY),
            ("WIGGLY_WITH_DURATION", Spring::WIGGLY_WITH_DURATION),
            ("SNAPPY", Spring::SNAPPY),
            ("SNAPPY_WITH_DURATION", Spring::SNAPPY_WITH_DURATION),
            ("REANIMATED_3", Spring::REANIMATED_3),
            (
                "REANIMATED_3_WITH_DURATION",
                Spring::REANIMATED_3_WITH_DURATION,
            ),
        ];
        for (name, spring) in presets {
            let frames = run(spring, 0.0, 0.0, 100.0);
            let last = frames.last().expect("a frame");
            assert!(last.done, "{name} never settled");
            assert_eq!((last.value, last.velocity), (100.0, 0.0), "{name}");
        }
    }

    #[test]
    fn duration_form_settles_near_one_and_a_half_times_the_duration() {
        // (name, spring, the settling time's window in frames at 60 Hz)
        let rows = [
            (
                "550 ms critically damped",
                Spring::with_duration(Duration::from_millis(550), 1.0),
                30..=60,
            ),
            (
                "300 ms underdamped",
                Spring::with_duration(Duration::from_millis(300), 0.5),
                15..=35,
            ),
        ];
        for (name, spring, window) in rows {
            let frames = run(spring, 0.0, 0.0, 1.0);
            assert!(
                window.contains(&frames.len()),
                "{name}: settled after {} frames",
                frames.len()
            );
        }
    }

    #[test]
    fn an_invalid_config_skips_to_the_target() {
        // (field made invalid, the spring): `checkIfConfigIsValid` rows, plus NaN and infinity.
        let physical = |stiffness, damping, mass, energy_threshold| Spring {
            form: SpringForm::Physical { stiffness, damping },
            mass,
            overshoot_clamping: false,
            energy_threshold,
        };
        let duration =
            |damping_ratio| Spring::with_duration(Duration::from_millis(300), damping_ratio);
        let rows = [
            ("stiffness 0", physical(0.0, 120.0, 4.0, ENERGY_THRESHOLD)),
            (
                "stiffness negative",
                physical(-1.0, 120.0, 4.0, ENERGY_THRESHOLD),
            ),
            ("damping 0", physical(900.0, 0.0, 4.0, ENERGY_THRESHOLD)),
            (
                "damping NaN",
                physical(900.0, f32::NAN, 4.0, ENERGY_THRESHOLD),
            ),
            ("mass 0", physical(900.0, 120.0, 0.0, ENERGY_THRESHOLD)),
            (
                "mass negative",
                physical(900.0, 120.0, -4.0, ENERGY_THRESHOLD),
            ),
            ("energy threshold 0", physical(900.0, 120.0, 4.0, 0.0)),
            ("dampingRatio 0", duration(0.0)),
            ("dampingRatio negative", duration(-0.5)),
            ("duration 0", Spring::with_duration(Duration::ZERO, 1.0)),
            (
                "response 0: infinite stiffness",
                Spring::from_response(Duration::ZERO, 1.0),
            ),
        ];
        for (name, spring) in rows {
            let frames = run(spring, 0.0, 0.0, 100.0);
            assert_eq!(frames.len(), 1, "{name}: ran {} frames", frames.len());
            assert_eq!(
                (frames[0].value, frames[0].velocity),
                (100.0, 0.0),
                "{name}"
            );
            assert!(frames[0].done, "{name}");
        }
    }

    #[test]
    fn overshoot_clamping_stops_at_the_target() {
        let bouncy = run(Spring::REANIMATED_3, 0.0, 0.0, 1.0);
        assert!(
            bouncy.iter().any(|frame| frame.value > 1.0),
            "an underdamped spring overshoots"
        );
        let clamped = run(
            Spring {
                overshoot_clamping: true,
                ..Spring::REANIMATED_3
            },
            0.0,
            0.0,
            1.0,
        );
        assert!(clamped.iter().all(|frame| frame.value <= 1.0));
        assert!(clamped.len() < bouncy.len());
    }

    #[test]
    fn velocity_toward_the_target_is_kept_and_away_is_clipped() {
        // (name, start velocity, the spring's velocity on its first frame)
        let rows = [
            ("toward", 500.0, 500.0),
            ("away", -500.0, 0.0),
            ("none", 0.0, 0.0),
        ];
        for (name, velocity, first) in rows {
            let frames = run(Spring::GENTLE, 0.0, velocity, 100.0);
            assert_eq!(frames[0].velocity, first, "{name}");
        }
    }

    #[test]
    fn a_long_frame_advances_at_most_64_ms() {
        let mut capped = Spring::GENTLE.driver(0.0_f32, 0.0, 100.0, Turn::Stops);
        let mut stepped = Spring::GENTLE.driver(0.0_f32, 0.0, 100.0, Turn::Stops);
        capped.frame(Duration::ZERO);
        stepped.frame(Duration::ZERO);
        assert_eq!(
            capped.frame(Duration::from_millis(500)),
            stepped.frame(Duration::from_millis(64))
        );
    }

    #[test]
    fn components_spring_separately() {
        use gpui::{point, px};
        let mut driver = Spring::GENTLE.driver(
            point(px(0.), px(0.)),
            point(px(0.), px(0.)),
            point(px(100.), px(0.)),
            Turn::Stops,
        );
        driver.frame(Duration::ZERO);
        let frame = driver.frame(Duration::from_millis(16));
        assert!(
            frame.value.x > px(0.) && frame.value.y == px(0.),
            "{frame:?}"
        );
    }
}
