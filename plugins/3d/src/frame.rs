//! The pure parts of a viewport's frame: the surface size its element asks for, and the animation clock. Plain values
//! in, plain values out, tested without a GPU.

use std::time::Duration;

use parallax::gpui::{Bounds, Pixels};
use web_time::Instant;

/// A surface size in device pixels, both sides at least 1.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SurfaceSize {
    pub width: u32,
    pub height: u32,
}

/// The surface an element at `bounds` (logical pixels) needs at `scale` device pixels per logical pixel, so the 3D is
/// as sharp as GPUI's own drawing. Each side runs between its corners snapped to device pixels, as GPUI snaps the
/// hole, so the surface is the hole's size. A side past `max` (the device's largest texture) shrinks both sides by
/// one factor, so the aspect ratio holds and the compositor scales it up. `None` when a side snaps to nothing: there
/// is nothing to draw.
pub fn surface_size(bounds: Bounds<Pixels>, scale: f32, max: u32) -> Option<SurfaceSize> {
    let snap = |at: Pixels| (f32::from(at) * scale).round();
    let width = snap(bounds.right()) - snap(bounds.left());
    let height = snap(bounds.bottom()) - snap(bounds.top());
    if width < 1. || height < 1. || max == 0 {
        return None;
    }
    let shrink = (max as f32 / width.max(height)).min(1.);
    Some(SurfaceSize {
        width: ((width * shrink).round() as u32).clamp(1, max),
        height: ((height * shrink).round() as u32).clamp(1, max),
    })
}

/// What a renderer gets each frame.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct FrameTime {
    /// Animation time: the sum of every frame's `delta` since the viewport started.
    pub elapsed: Duration,
    /// Time since the frame before; zero for the first frame after a pause.
    pub delta: Duration,
}

/// The longest step one frame takes: a stall (a hidden window, a debugger) resumes the animation where it was instead
/// of jumping. Two frames at 20 Hz.
pub const MAX_DELTA: Duration = Duration::from_millis(100);

/// The animation clock: stopped (before the first frame, or while the renderer is idle) or running since its last
/// frame. Stopping keeps the elapsed time, so an animation resumes where it paused.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FrameClock {
    Stopped { elapsed: Duration },
    Running { elapsed: Duration, last: Instant },
}

impl FrameClock {
    pub const START: Self = Self::Stopped {
        elapsed: Duration::ZERO,
    };

    /// A frame drawn at `now`: its time, and the clock after it.
    pub fn tick(self, now: Instant) -> (FrameTime, Self) {
        // state → this frame's step.
        let (elapsed, delta) = match self {
            Self::Stopped { elapsed } => (elapsed, Duration::ZERO),
            Self::Running { elapsed, last } => {
                let delta = now.saturating_duration_since(last).min(MAX_DELTA);
                (elapsed + delta, delta)
            }
        };
        (
            FrameTime { elapsed, delta },
            Self::Running { elapsed, last: now },
        )
    }

    /// The renderer asked for no more frames: the next one starts with a zero step.
    pub fn stop(self) -> Self {
        match self {
            Self::Stopped { .. } => self,
            Self::Running { elapsed, .. } => Self::Stopped { elapsed },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parallax::gpui::{bounds, point, px, size};

    /// (name, logical bounds [x, y, width, height], scale, device max, expected device size)
    type SizeRow = (&'static str, [f32; 4], f32, u32, Option<[u32; 2]>);

    #[test]
    fn surface_size_follows_the_element_and_scale() {
        let rows: &[SizeRow] = &[
            ("scale 1", [0., 0., 640., 400.], 1., 8192, Some([640, 400])),
            ("scale 2", [0., 0., 640., 400.], 2., 8192, Some([1280, 800])),
            (
                "fractional scale rounds",
                [0., 0., 333., 201.],
                1.25,
                8192,
                Some([416, 251]),
            ),
            (
                "half a pixel rounds up",
                [0., 0., 0.5, 10.],
                1.,
                8192,
                Some([1, 10]),
            ),
            (
                "a side runs between its snapped corners",
                [0.3, 0., 1.4, 10.],
                1.,
                8192,
                Some([2, 10]),
            ),
            (
                "an origin past half a pixel",
                [10.5, 0.25, 4., 4.],
                1.,
                8192,
                Some([4, 4]),
            ),
            ("zero width", [0., 0., 0., 400.], 2., 8192, None),
            ("rounds to zero height", [0., 0., 640., 0.4], 1., 8192, None),
            ("no device texture", [0., 0., 640., 400.], 1., 0, None),
            (
                "wide past the limit keeps the aspect",
                [0., 0., 4000., 1000.],
                1.,
                2048,
                Some([2048, 512]),
            ),
            (
                "tall past the limit keeps the aspect",
                [0., 0., 500., 3000.],
                2.,
                2048,
                Some([341, 2048]),
            ),
            (
                "exactly the limit",
                [0., 0., 2048., 10.],
                1.,
                2048,
                Some([2048, 10]),
            ),
            (
                "a sliver past the limit stays at least 1",
                [0., 0., 100000., 1.],
                1.,
                2048,
                Some([2048, 1]),
            ),
        ];
        for (name, [x, y, width, height], scale, max, expected) in rows {
            let element = bounds(point(px(*x), px(*y)), size(px(*width), px(*height)));
            let got = surface_size(element, *scale, *max).map(|size| [size.width, size.height]);
            assert_eq!(got, *expected, "{name}");
        }
    }

    /// What happens to the clock in a row: a frame `ms` milliseconds after the row's start, or a stop.
    #[derive(Copy, Clone)]
    enum Event {
        Frame(u64),
        Stop,
    }
    use Event::{Frame, Stop};

    /// (name, events, each frame's (elapsed ms, delta ms) in order)
    type ClockRow = (&'static str, &'static [Event], &'static [(u64, u64)]);

    #[test]
    fn the_clock_steps_by_frame_and_resumes_after_a_pause() {
        let rows: &[ClockRow] = &[
            ("first frame is at zero", &[Frame(0)], &[(0, 0)]),
            (
                "steady 60 Hz-ish frames",
                &[Frame(0), Frame(16), Frame(33), Frame(50)],
                &[(0, 0), (16, 16), (33, 17), (50, 17)],
            ),
            (
                "a stall steps at most MAX_DELTA",
                &[Frame(0), Frame(16), Frame(1016)],
                &[(0, 0), (16, 16), (116, 100)],
            ),
            (
                "a stop pauses: the next frame has a zero step",
                &[Frame(0), Frame(20), Stop, Frame(5000), Frame(5010)],
                &[(0, 0), (20, 20), (20, 0), (30, 10)],
            ),
            (
                "a stop before any frame changes nothing",
                &[Stop, Frame(7)],
                &[(0, 0)],
            ),
            (
                "two stops are one",
                &[Frame(0), Frame(10), Stop, Stop, Frame(90)],
                &[(0, 0), (10, 10), (10, 0)],
            ),
            (
                "a frame stamped before the last one steps zero",
                &[Frame(50), Frame(40)],
                &[(0, 0), (0, 0)],
            ),
        ];
        let start = Instant::now();
        for (name, events, expected) in rows {
            let mut clock = FrameClock::START;
            let mut got = Vec::new();
            for event in *events {
                clock = match event {
                    Frame(ms) => {
                        let (time, next) = clock.tick(start + Duration::from_millis(*ms));
                        got.push((
                            time.elapsed.as_millis() as u64,
                            time.delta.as_millis() as u64,
                        ));
                        next
                    }
                    Stop => clock.stop(),
                };
            }
            assert_eq!(got, *expected, "{name}");
        }
    }
}
