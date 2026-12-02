// Ported from software-mansion/react-native-reanimated packages/react-native-reanimated/src/animation/decay/
// {decay.ts, rigidDecay.ts, utilsCommon.ts, utils.ts} @ 4.8.0 (9262dae6a2f9ac39aab74f31dc83ce1d4363292a). Copyright
// (c) 2016 Software Mansion. MIT, see third_party/reanimated/LICENSE.
//
// Reanimated's `withDecay` config and rules on patch 0012's ports of Flutter's simulations, one per component:
// `deceleration` (the velocity kept per millisecond, UIScrollView's rate) becomes `FrictionSimulation`'s drag per
// second (`deceleration ^ 1000`, 0.135 for 0.998, the drag 0012's iOS scroll uses), and the decay ends below
// `VELOCITY_EPS`. Kept: the defaults, `clamp` (stop at the bound the velocity heads to, rigidDecay.ts), the reduced
// motion start (clamp the value into the bounds and stop). Changed: Reanimated integrates its decay frame by frame
// and multiplies each frame's velocity by the decay since the start (so its curve depends on the frame rate); the
// friction simulation is exact. `rubberBandEffect` runs Flutter's `BouncingScrollSimulation` (friction, then a
// spring back to the bound it crossed, iOS's overscroll) in place of rubberBandDecay.ts's per-frame pull, so its
// `rubberBandFactor` becomes the spring. Dropped: `velocityFactor`, the config `velocity` (the motion's own velocity
// is used; hand one over with `Motion::release`), `validateConfig`'s errors (the enum makes them unrepresentable; a
// `deceleration` outside 0..1, or NaN, would coast forever or run away, so such a decay stops where it is).

use std::time::Duration;

use gpui::{
    ScrollPhysics, SpringConfig,
    physics::{FrictionSimulation, Simulation, Tolerance},
};

use super::{
    components::{MAX_COMPONENTS, MotionValue},
    driver::{Driver, Frame},
};
use gpui::BouncingScrollSimulation;

/// Reanimated's `VELOCITY_EPS`: a decay ends below this speed (value units per second).
const VELOCITY_EPS: f64 = 1.0 / 20.0;

/// Where a decay may go (Reanimated's `clamp` and `rubberBandEffect`, one enum for the three legal combinations).
#[derive(Clone, Debug, PartialEq)]
pub enum DecayBounds<T> {
    /// Anywhere.
    Free,
    /// Stops at the bound it reaches.
    Clamp {
        /// The lowest value, per component.
        min: T,
        /// The highest value, per component.
        max: T,
    },
    /// Runs past a bound, then springs back to it.
    RubberBand {
        /// The lowest value, per component.
        min: T,
        /// The highest value, per component.
        max: T,
        /// The spring back (default: Flutter's scroll spring, `ScrollPhysics::spring`).
        spring: SpringConfig,
    },
}

/// A decay: the value coasts from its velocity to a stop (Reanimated's `withDecay` config).
#[derive(Clone, Debug, PartialEq)]
pub struct Decay<T> {
    /// The fraction of velocity kept per millisecond (default 0.998, UIScrollView's normal rate; 0.99 is its fast
    /// one).
    pub deceleration: f64,
    /// Where the value may go.
    pub bounds: DecayBounds<T>,
}

impl<T> Decay<T> {
    /// Reanimated's default: deceleration 0.998, no bounds.
    pub fn new() -> Self {
        Decay {
            deceleration: 0.998,
            bounds: DecayBounds::Free,
        }
    }

    /// Stop at `min` or `max`.
    pub fn clamp(self, min: T, max: T) -> Self {
        Decay {
            bounds: DecayBounds::Clamp { min, max },
            ..self
        }
    }

    /// Run past `min` or `max`, then spring back with Flutter's scroll spring.
    pub fn rubber_band(self, min: T, max: T) -> Self {
        Decay {
            bounds: DecayBounds::RubberBand {
                min,
                max,
                spring: ScrollPhysics::Clamping.spring(),
            },
            ..self
        }
    }
}

impl<T> Default for Decay<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// One component's decay and its clamp (rigid decay only).
struct Lane {
    simulation: Box<dyn Simulation>,
    /// The bound a clamped decay stops at, the one its start velocity heads to, with that velocity's sign (`None`
    /// when free, rubber-banded or not moving).
    stop_at: Option<(f64, f64)>,
    /// Where it stopped, once done.
    stopped: Option<f64>,
}

/// A running decay, one lane per component.
pub(super) struct DecayDriver<T> {
    lanes: [Option<Lane>; MAX_COMPONENTS],
    bounds: DecayBounds<T>,
}

impl<T: MotionValue> Decay<T> {
    pub(super) fn driver(self, from: T, velocity: T) -> DecayDriver<T> {
        let (from, velocity) = (from.to_components(), velocity.to_components());
        let drag = self.deceleration.powi(1000);
        // Only a fraction strictly between 0 and 1 slows the value down; any other stops it at once.
        let stopped = !(self.deceleration > 0.0 && self.deceleration < 1.0);
        let tolerance = Tolerance {
            velocity: VELOCITY_EPS,
            ..Tolerance::DEFAULT_TOLERANCE
        };
        let components = |bound: &T| bound.to_components();
        let lanes = std::array::from_fn(|i| {
            (i < T::COMPONENTS).then(|| {
                let (x, v) = (f64::from(from[i]), f64::from(velocity[i]));
                let friction = || -> Box<dyn Simulation> {
                    Box::new(FrictionSimulation::new(drag, x, v, tolerance, 0.0))
                };
                let (simulation, stop_at) = match &self.bounds {
                    DecayBounds::Free => (friction(), None),
                    DecayBounds::Clamp { min, max } => {
                        let bound = if v < 0.0 {
                            components(min)[i]
                        } else {
                            components(max)[i]
                        };
                        (
                            friction(),
                            (v != 0.0).then_some((f64::from(bound), v.signum())),
                        )
                    }
                    DecayBounds::RubberBand { min, max, spring } => (
                        Box::new(BouncingScrollSimulation::new(
                            x,
                            v,
                            f64::from(components(min)[i]),
                            f64::from(components(max)[i]),
                            *spring,
                            0.0,
                            tolerance,
                        )) as Box<dyn Simulation>,
                        None,
                    ),
                };
                Lane {
                    simulation,
                    stop_at,
                    stopped: stopped.then_some(x),
                }
            })
        });
        DecayDriver {
            lanes,
            bounds: self.bounds,
        }
    }
}

impl<T: MotionValue> Driver<T> for DecayDriver<T> {
    fn frame(&mut self, elapsed: Duration) -> Frame<T> {
        let seconds = elapsed.as_secs_f64();
        let mut position = [0.; MAX_COMPONENTS];
        let mut velocity = [0.; MAX_COMPONENTS];
        let mut done = true;
        for (i, lane) in self.lanes.iter_mut().enumerate() {
            let Some(lane) = lane else { continue };
            if lane.stopped.is_none() {
                let x = lane.simulation.x(seconds);
                // rigidDecay.ts: at or past the bound the start velocity heads to, stop on it.
                let reached = lane
                    .stop_at
                    .filter(|&(bound, sign)| (x - bound) * sign >= 0.0);
                lane.stopped = match reached {
                    Some((bound, _)) => Some(bound),
                    None if lane.simulation.is_done(seconds) => Some(x),
                    None => {
                        position[i] = x as f32;
                        velocity[i] = lane.simulation.dx(seconds) as f32;
                        done = false;
                        continue;
                    }
                };
            }
            position[i] = lane.stopped.unwrap_or_default() as f32;
        }
        Frame {
            value: T::from_components(position),
            velocity: T::from_components(velocity),
            done,
        }
    }

    fn reduced(&self, current: &T) -> T {
        // decay.ts `onStart` under reduced motion: clamp the value into the bounds, then stop.
        match &self.bounds {
            DecayBounds::Free => current.clone(),
            DecayBounds::Clamp { min, max } | DecayBounds::RubberBand { min, max, .. } => {
                let (value, min, max) = (
                    current.to_components(),
                    min.to_components(),
                    max.to_components(),
                );
                T::from_components(std::array::from_fn(|i| value[i].max(min[i]).min(max[i])))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deceleration_outside_zero_to_one_stops_at_once() {
        // (deceleration, whether it coasts)
        let rows = [
            (0.998, true),
            (0.99, true),
            (1.0, false),
            (1.5, false),
            (0.0, false),
            (-0.5, false),
            (f64::NAN, false),
        ];
        for (deceleration, coasts) in rows {
            let decay = Decay {
                deceleration,
                ..Decay::new()
            };
            let mut driver = decay.driver(10.0_f32, 1000.0);
            let frame = driver.frame(Duration::from_millis(16));
            assert_eq!(!frame.done, coasts, "deceleration {deceleration}");
            if !coasts {
                assert_eq!(
                    (frame.value, frame.velocity),
                    (10.0, 0.0),
                    "deceleration {deceleration}"
                );
            }
        }
    }
}
