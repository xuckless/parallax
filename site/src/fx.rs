//! Ghosting, from the design's fx.ts, as pure functions of time:
//! - tear (slices): bands of a thing rip sideways in hard cuts for 170 ms, the first band in the tube colour;
//! - afterimage: replaced content stays as dim phosphor for 520 ms;
//! - flight: a moving thing drags echoes that catch up 55 ms late, each a value darker.
//!
//! With reduced motion callers start none of these (the design turns echoes, slices and twitches off).

use parallax::motion::curves::Cubic;
use parallax::motion::{Curve, Curves};

use crate::flicker::Rng;

/// A tear lasts 170 ms of hard cuts.
pub const TEAR_MS: f32 = 170.0;
/// Afterimage length.
pub const AFTERIMAGE_MS: f32 = 520.0;
/// Each echo of a flight starts this much later than the one in front.
pub const ECHO_LAG_MS: f32 = 55.0;
/// The ghost demo's flight: 760 ms on an arc 46 px high.
pub const FLIGHT_MS: f32 = 760.0;
const FLIGHT_ARC_PX: f32 = 46.0;

/// Moves: `cubic-bezier(.65,0,.35,1)`.
pub const EASE_MOVE: Cubic = Cubic::new(0.65, 0.0, 0.35, 1.0);
/// Entrances, popovers and lifts: `cubic-bezier(.22,1,.36,1)`.
pub const EASE_ENTER: Cubic = Cubic::new(0.22, 1.0, 0.36, 1.0);

/// The hero's and flights' ease-in-out, exactly as the design's canvas code (`4x³`, then mirrored).
pub fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x < 0.5 {
        4.0 * x * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(3) / 2.0
    }
}

/// Exponential catch-up for `dt_ms` that takes `rate` of the gap per 60 Hz frame (frame-rate independent).
pub fn approach(value: f32, target: f32, rate: f32, dt_ms: f32) -> f32 {
    let frames = (dt_ms / 16.6667).clamp(0.0, 30.0);
    let next = value + (target - value) * (1.0 - (1.0 - rate).powf(frames));
    if (target - next).abs() < 1e-3 {
        target
    } else {
        next
    }
}

/// A tear's sideways offset over time, as `(from fraction of TEAR_MS, factor of the band's dx)`: hard cuts.
/// To change the rhythm: edit a row (fractions ascending).
const TEAR_STEPS: [(f32, f32); 3] = [(0.0, 1.0), (0.4, -0.5), (0.72, 0.25)];

/// One torn band: `top` and `height` as fractions of the thing's height, `dx` in px, `tube` for the coloured band.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub top: f32,
    pub height: f32,
    pub dx: f32,
    pub tube: bool,
}

/// An impact: `bands` horizontal bands torn sideways, seeded.
#[derive(Clone, Debug, PartialEq)]
pub struct Tear {
    seed: String,
    start_ms: f32,
    bands: usize,
}

impl Tear {
    pub fn new(seed: impl Into<String>, start_ms: f32, bands: usize) -> Self {
        Self {
            seed: seed.into(),
            start_ms,
            bands,
        }
    }

    /// The bands at `now_ms`; empty before the tear starts and once it is over.
    pub fn bands_at(&self, now_ms: f32) -> Vec<Band> {
        let p = (now_ms - self.start_ms) / TEAR_MS;
        let Some(&(_, factor)) = TEAR_STEPS.iter().rev().find(|(from, _)| p >= *from) else {
            return Vec::new();
        };
        if p >= 1.0 {
            return Vec::new();
        }
        let mut r = Rng::seeded(&self.seed);
        (0..self.bands)
            .map(|i| {
                let top = r.next_f32() * 0.78;
                let height = 0.08 + r.next_f32() * 0.16;
                let side = if r.next_f32() < 0.5 { -1.0 } else { 1.0 };
                let dx = side * (10.0 + r.next_f32() * 30.0);
                Band {
                    top,
                    height: height.min(1.0 - top),
                    dx: dx * factor,
                    tube: i == 0,
                }
            })
            .collect()
    }

    pub fn is_running(&self, now_ms: f32) -> bool {
        now_ms - self.start_ms < TEAR_MS
    }
}

/// Afterimage opacity `t` ms after the content was replaced: 0.5, 0.28 at a quarter, then gone (ease-out).
pub fn afterimage_level(t: f32, ms: f32) -> f32 {
    if !(0.0..ms).contains(&t) {
        return 0.0;
    }
    let p = Curves::EASE_OUT.transform(t / ms);
    if p < 0.25 {
        0.5 - (0.5 - 0.28) * p / 0.25
    } else {
        0.28 * (1.0 - (p - 0.25) / 0.75)
    }
}

/// Where a flight from `from` to `to` (px) is `t` ms in: eased along x, on an arc above.
pub fn flight_at(t: f32, from: f32, to: f32) -> (f32, f32) {
    let e = ease(t / FLIGHT_MS);
    (
        from + (to - from) * e,
        -(std::f32::consts::PI * e).sin() * FLIGHT_ARC_PX,
    )
}

/// The brightness of echo `i` (1-based) behind a moving thing: `max(0.08, 0.54 / i)`.
pub fn echo_brightness(i: usize) -> f32 {
    (0.54 / i.max(1) as f32).max(0.08)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tear_table() {
        let tear = Tear::new("t", 100.0, 2);
        let first = tear.bands_at(100.0);
        let cases = [
            ("before", 50.0, 0, 0.0),
            ("first cut", 110.0, 2, 1.0),
            ("second cut", 100.0 + TEAR_MS * 0.5, 2, -0.5),
            ("third cut", 100.0 + TEAR_MS * 0.8, 2, 0.25),
            ("over", 100.0 + TEAR_MS, 0, 0.0),
        ];
        for (name, at, n, factor) in cases {
            let bands = tear.bands_at(at);
            assert_eq!(bands.len(), n, "{name}");
            for (b, f) in bands.iter().zip(&first) {
                assert!((b.dx - f.dx * factor).abs() < 1e-4, "{name}");
                assert!(b.top + b.height <= 1.0 + 1e-6, "{name}: inside");
            }
        }
        assert!(
            first[0].tube && !first[1].tube,
            "first band takes the tube colour"
        );
    }

    #[test]
    fn afterimage_table() {
        let cases = [
            ("before", -1.0, 0.0),
            ("start", 0.0, 0.5),
            ("gone", AFTERIMAGE_MS, 0.0),
        ];
        for (name, t, want) in cases {
            assert!(
                (afterimage_level(t, AFTERIMAGE_MS) - want).abs() < 1e-4,
                "{name}"
            );
        }
    }

    #[test]
    fn flight_table() {
        let cases = [
            ("start", 0.0, (0.0, 0.0)),
            ("middle, top of the arc", FLIGHT_MS / 2.0, (50.0, -46.0)),
            ("end", FLIGHT_MS, (100.0, 0.0)),
            ("after", FLIGHT_MS * 2.0, (100.0, 0.0)),
        ];
        for (name, t, (x, y)) in cases {
            let (gx, gy) = flight_at(t, 0.0, 100.0);
            assert!((gx - x).abs() < 1e-2 && (gy - y).abs() < 1e-2, "{name}");
        }
        assert_eq!(echo_brightness(1), 0.54);
        assert_eq!(echo_brightness(9), 0.08);
    }
}
