//! Scroll-driven timelines (CSS `animation-timeline: scroll()` / `view()` with `animation-range`, Framer's
//! `useScroll` + `useTransform`): a scroll position, read from GPUI's [`ScrollHandle`], is a chain's progress or a
//! value, in place of a clock.
//!
//! No frames of its own: scrolling re-renders the scrolled view (GPUI's scroll listener notifies it), and each render
//! reads the handle again, so the timeline follows the scroll and costs nothing at rest. It reads the layout of the
//! last frame, as Framer's `useScroll` does. The user's own scroll moves it, so reduce motion does not stop it: an app
//! that wants a parallax effect gone under reduce motion leaves the timeline out (`cx.reduce_motion()`).

use parallax::gpui::{Along, Axis, Pixels, ScrollHandle};
use parallax::motion::Lerp;
use parallax::motion::chain::Controlled;

/// Which part of an element's trip across the scrollport counts as 0 to 1 (CSS `animation-range` names on a
/// `view()` timeline). To extend: a variant and its row in [`Timeline::progress`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewRange {
    /// From its leading edge entering to its trailing edge leaving (`cover`, the default).
    Cover,
    /// While it is wholly inside (or, when larger, while it fills the scrollport) (`contain`).
    Contain,
    /// From its leading edge entering until it is wholly inside (`entry`).
    Entry,
    /// From when it starts to leave until it has left (`exit`).
    Exit,
}

/// What a scroll position is turned into progress over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Timeline {
    /// The container's scroll offset on `axis` (CSS `scroll()`, Framer's `scrollYProgress`): over the whole scroll
    /// range, or from `range.0` to `range.1` pixels scrolled (`animation-range: 0px 300px`, Framer's `scrollY`).
    Scroll {
        /// The scrolled axis.
        axis: Axis,
        /// Pixels scrolled at progress 0 and 1 (`None`: 0 to the end of the scroll range).
        range: Option<(Pixels, Pixels)>,
    },
    /// Child `item` of the scroll container crossing its scrollport on `axis` (CSS `view()`, Framer's
    /// `useScroll({ target, offset })`).
    View {
        /// The child's index among the container's children.
        item: usize,
        /// The scrolled axis.
        axis: Axis,
        /// Which part of the crossing is 0 to 1.
        range: ViewRange,
    },
}

/// The container's vertical scroll progress (CSS `animation-timeline: scroll()`, Framer's `scrollYProgress`).
pub fn scroll() -> Timeline {
    Timeline::Scroll {
        axis: Axis::Vertical,
        range: None,
    }
}

/// Child `item` crossing the scrollport vertically (CSS `animation-timeline: view()` with `animation-range: range`).
pub fn view(item: usize, range: ViewRange) -> Timeline {
    Timeline::View {
        item,
        axis: Axis::Vertical,
        range,
    }
}

impl Timeline {
    /// Progress in `[0, 1]` at the handle's current scroll; 0 before the container (or the child) has been laid out.
    pub fn progress(&self, handle: &ScrollHandle) -> f32 {
        match *self {
            Timeline::Scroll { axis, range } => {
                let (start, end) = range.unwrap_or((Pixels::ZERO, handle.max_offset().along(axis)));
                unit(
                    f32::from(-handle.offset().along(axis)),
                    f32::from(start),
                    f32::from(end),
                )
            }
            Timeline::View { item, axis, range } => {
                let Some(child) = handle.bounds_for_item(item) else {
                    return 0.0;
                };
                let port = handle.bounds();
                // Child bounds are where it lies unscrolled; the offset moves it. All lengths along `axis`, from the
                // scrollport's leading edge.
                let size = f32::from(child.size.along(axis));
                let length = f32::from(port.size.along(axis));
                let lead = f32::from(
                    child.origin.along(axis) + handle.offset().along(axis)
                        - port.origin.along(axis),
                );
                // Where its leading edge is at progress 0 and 1; it moves towards smaller values as content scrolls,
                // so the distances are negated for `unit`.
                let contain = if size <= length {
                    (length - size, 0.0)
                } else {
                    (0.0, length - size)
                };
                let (from, to) = match range {
                    ViewRange::Cover => (length, -size),
                    ViewRange::Contain => contain,
                    ViewRange::Entry => (length, contain.0),
                    ViewRange::Exit => (contain.1, -size),
                };
                unit(-lead, -from, -to)
            }
        }
    }
}

/// How far `x` has come from `from` towards `to`, clamped to `[0, 1]`. A descending range (`[300., 0.]`) runs
/// backwards; a range of no length is a step just past `from`, so a container with nothing to scroll (or not laid
/// out yet) is at 0.
fn unit(x: f32, from: f32, to: f32) -> f32 {
    if to < from {
        return 1.0 - unit(x, to, from);
    }
    if to == from {
        return if x > from { 1.0 } else { 0.0 };
    }
    ((x - from) / (to - from)).clamp(0.0, 1.0)
}

/// Drives a chain by scroll instead of by time (CSS `animation-timeline`): the chain stops playing by itself and sits
/// at the timeline's progress each render.
///
/// ```ignore
/// // CSS: .bar { animation: grow linear; animation-timeline: scroll(); }
/// div().animate("bar").scale(0.0, 1.0).scroll_timeline(&self.scroll, scroll())
/// // CSS: .card { animation: reveal linear; animation-timeline: view(); animation-range: entry; }
/// card.animate(("card", i)).fade_in().slide_y(0.2, 0.0).scroll_timeline(&self.scroll, view(i, ViewRange::Entry))
/// ```
pub trait ScrollTimelineExt: Controlled {
    /// Sets the chain's position from `timeline` on `handle` (the chain's `auto_play(false).value(progress)`).
    fn scroll_timeline(self, handle: &ScrollHandle, timeline: Timeline) -> Self {
        self.auto_play(false)
            .value(f64::from(timeline.progress(handle)))
    }
}

impl<C: Controlled> ScrollTimelineExt for C {}

/// A value from the vertical scroll offset (Framer's `useTransform(scrollY, [0, 300], [0, -100])`): `input` pixels
/// scrolled map to `output`, clamped outside. For a parallax header: `.top(scroll_value(&handle, [0., 300.],
/// [px(0.), px(-100.)]))`. More stops: `keyframes(..).sequence()?.evaluate(timeline.progress(&handle))`.
pub fn scroll_value<T: Lerp>(handle: &ScrollHandle, input: [f32; 2], output: [T; 2]) -> T {
    let timeline = Timeline::Scroll {
        axis: Axis::Vertical,
        range: Some((Pixels::from(input[0]), Pixels::from(input[1]))),
    };
    let [from, to] = output;
    T::lerp(from, to, timeline.progress(handle))
}
