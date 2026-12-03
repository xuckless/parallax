//! Ported from Playwright packages/playwright-core/src/server/page.ts (`Page.expectScreenshot`, step 2: "take
//! screenshots until two consecutive ones are equal") and packages/utils/comparators.ts (`compareImages`: the
//! pixelmatch comparator and its `maxDiffPixels` / `maxDiffPixelRatio` rule) @
//! 031ea3ec9c405e52849267055b08b612bc456483. Copyright (c) Microsoft Corporation. Apache-2.0, see
//! third_party/playwright/LICENSE.
//!
//! Dropped (third_party/playwright/PORTED.md): the expectation (step 1) and `not` paths, the `ssim-cie94` comparator,
//! padding images of different sizes (a size change is a mismatch here), JPEG and WebP, the overall timeout (a cap of
//! `MAX_TRIES` instead, the Gate 10 plan's rule).

use std::time::Duration;

use crate::{Error, Image, pixelmatch};

/// How long to wait before each try: Playwright's `pollIntervals`, then 1000 ms for every later one. To change the
/// cadence, edit the table.
const POLL_INTERVALS: [Duration; 4] = [
    Duration::ZERO,
    Duration::from_millis(100),
    Duration::from_millis(250),
    Duration::from_millis(500),
];
const LATER_INTERVAL: Duration = Duration::from_millis(1000);
/// Tries before giving up (Playwright polls until its timeout, 5 s by default; the plan caps the tries).
pub const MAX_TRIES: usize = 5;

/// Playwright's image comparator: pixelmatch at `threshold`, passing when at most `max_diff_pixels` (and at most
/// `max_diff_pixel_ratio` of all pixels) differ; both unset allow none.
#[derive(Clone, Copy, Debug)]
pub struct Comparator {
    pub threshold: f64,
    pub max_diff_pixels: Option<usize>,
    pub max_diff_pixel_ratio: Option<f64>,
}

impl Comparator {
    /// Why `actual` does not match `expected`, or `None` when it does.
    pub fn mismatch(&self, actual: &Image, expected: &Image) -> Result<Option<String>, Error> {
        if actual.width == expected.width
            && actual.height == expected.height
            && actual.rgba == expected.rgba
        {
            return Ok(None);
        }
        if actual.width != expected.width || actual.height != expected.height {
            return Ok(Some(format!(
                "Expected an image {}px by {}px, received {}px by {}px.",
                expected.width, expected.height, actual.width, actual.height
            )));
        }
        let options = pixelmatch::Options {
            threshold: self.threshold,
            ..Default::default()
        };
        let (width, height) = (expected.width as usize, expected.height as usize);
        let count =
            pixelmatch::pixelmatch(&expected.rgba, &actual.rgba, None, width, height, &options)?;
        let by_ratio = self
            .max_diff_pixel_ratio
            .map(|ratio| (width * height) as f64 * ratio);
        let max_diff_pixels = match (self.max_diff_pixels, by_ratio) {
            (Some(pixels), Some(ratio)) => (pixels as f64).min(ratio),
            (Some(pixels), None) => pixels as f64,
            (None, Some(ratio)) => ratio,
            (None, None) => 0.0,
        };
        let ratio = (count as f64 / (width * height) as f64 * 100.0).ceil() / 100.0;
        Ok((count as f64 > max_diff_pixels).then(|| {
            format!("{count} pixels (ratio {ratio:.2} of all image pixels) are different.")
        }))
    }
}

/// One stable capture's progress: `state × shot → next` in `Capture::take`.
#[derive(Debug)]
pub enum Capture {
    /// No screenshot yet; `tries` failed so far.
    Start { tries: usize },
    /// The last screenshot, waiting for the next to equal it.
    Last { shot: Image, tries: usize },
    /// Two consecutive screenshots were equal: this is the second.
    Stable { shot: Image, tries: usize },
    /// `MAX_TRIES` taken without two equal in a row; the last mismatch says why.
    GaveUp { why: String },
}

impl Capture {
    pub fn new() -> Self {
        Capture::Start { tries: 0 }
    }

    /// How long to wait before the next try, or `None` when done.
    pub fn wait(&self) -> Option<Duration> {
        match self {
            Capture::Start { tries } | Capture::Last { tries, .. } => Some(
                POLL_INTERVALS
                    .get(*tries)
                    .copied()
                    .unwrap_or(LATER_INTERVAL),
            ),
            Capture::Stable { .. } | Capture::GaveUp { .. } => None,
        }
    }

    /// The next state after one try: `None` is a screenshot that failed and is safe to try again.
    pub fn take(self, shot: Option<Image>, comparator: &Comparator) -> Result<Capture, Error> {
        let next = match (self, shot) {
            (Capture::Start { tries }, None) => Capture::Start { tries: tries + 1 },
            (Capture::Start { tries }, Some(shot)) => Capture::Last {
                shot,
                tries: tries + 1,
            },
            (Capture::Last { shot, tries }, None) => Capture::Last {
                shot,
                tries: tries + 1,
            },
            (
                Capture::Last {
                    shot: previous,
                    tries,
                },
                Some(shot),
            ) => match comparator.mismatch(&shot, &previous)? {
                None => {
                    return Ok(Capture::Stable {
                        shot,
                        tries: tries + 1,
                    });
                }
                Some(why) if tries + 1 >= MAX_TRIES => return Ok(Capture::GaveUp { why }),
                Some(_) => Capture::Last {
                    shot,
                    tries: tries + 1,
                },
            },
            (done @ (Capture::Stable { .. } | Capture::GaveUp { .. }), _) => return Ok(done),
        };
        Ok(match next {
            Capture::Start { tries } | Capture::Last { tries, .. } if tries >= MAX_TRIES => {
                Capture::GaveUp {
                    why: format!("no two equal screenshots in {MAX_TRIES} tries"),
                }
            }
            next => next,
        })
    }
}

impl Default for Capture {
    fn default() -> Self {
        Self::new()
    }
}
