//! Ghosting, from the design's fx.ts, as pure functions of time: a tear (slices), bands of a thing ripping sideways
//! in hard cuts for 170 ms, the first band in the tube colour.
//!
//! With reduced motion callers start none of these (the design turns echoes, slices and twitches off).

use parallax::motion::curves::Cubic;

use crate::flicker::Rng;

/// A tear lasts 170 ms of hard cuts.
pub const TEAR_MS: f32 = 170.0;

/// Moves: `cubic-bezier(.65,0,.35,1)`.
pub const EASE_MOVE: Cubic = Cubic::new(0.65, 0.0, 0.35, 1.0);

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
}
