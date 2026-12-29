//! The feedback widgets' two motion helpers: [`cycle`] and [`looping`], an endless animation (an indeterminate
//! progress bar, a spinner, a skeleton's pulse) painted again before each present without rendering its view, and
//! [`Tracked`], a value that animates to each new target. Both run only while their element is drawn, so a hidden or
//! removed one asks for no frames (docs/widgets-feedback.md).

use std::time::Duration;

use gpui::{
    AnyElement, App, Bounds, ElementId, IntoElement, Pixels, Point, Refineable as _, Style,
    StyleRefinement, Styled, Window, canvas,
};
use parallax_motion::{Motion, ReduceMotion, Transition, chain::Look, motion::MotionValue};
use web_time::Instant;

use crate::ActiveTheme as _;

/// An endless loop's clock: from when its element was first drawn, every `period` (there and back when `reverse`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cycle {
    pub(crate) start: Instant,
    pub(crate) period: Duration,
    pub(crate) reverse: bool,
}

impl Cycle {
    /// The phase in `0..=1` at `now`: Flutter's `AnimationController.repeat`, which runs `period` up and, with
    /// `reverse`, `period` back down.
    pub(crate) fn phase(&self, now: Instant) -> f32 {
        let laps =
            now.saturating_duration_since(self.start).as_secs_f64() / self.period.as_secs_f64();
        let up = laps.fract() as f32;
        match (self.reverse, laps as u64 % 2) {
            (true, 1) => 1. - up,
            _ => up,
        }
    }
}

/// The loop keyed by `id`, started the first time it is drawn; `None` under reduced motion
/// (`theme.motion.reduce_motion` against the OS) or for a zero period, when the caller draws a still frame.
pub(crate) fn cycle(
    id: impl Into<ElementId>,
    period: Duration,
    reverse: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<Cycle> {
    let reduced = cx.theme().motion.reduce_motion.resolve(cx.reduce_motion());
    let start = window.use_keyed_state(id.into(), cx, |_, cx| cx.background_executor().now());
    (!reduced && !period.is_zero()).then(|| Cycle {
        start: *start.read(cx),
        period,
        reverse,
    })
}

/// A box (style it to size it) painting `paint(phase, bounds, window, cx)`: with a running `cycle`, a GPUI paint
/// animation (patch 0132) paints it again before each present, so the loop re-renders no view; else once, still
/// (`phase` `None`).
pub(crate) fn looping(
    cycle: Option<Cycle>,
    paint: impl Fn(Option<f32>, Bounds<Pixels>, &mut Window, &mut App) + 'static,
) -> impl IntoElement + Styled {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| match cycle {
            Some(cycle) => window.paint_animation_in(
                bounds,
                move |now, window, cx| paint(Some(cycle.phase(now)), bounds, window, cx),
                cx,
            ),
            None => paint(None, bounds, window, cx),
        },
    )
}

/// What a painted part draws: `style`'s background, border and shadow (the look its element would have painted) on
/// top of `base`. Pair it with [`layout_only`] on the element that lays the part out.
pub(crate) fn paint_style(base: StyleRefinement, style: &StyleRefinement) -> Style {
    let mut painted = Style::default();
    painted.refine(&base);
    painted.refine(style);
    painted
}

/// `style` without what [`paint_style`] paints instead, for the element that only lays a painted part out.
pub(crate) fn layout_only(style: &StyleRefinement) -> StyleRefinement {
    StyleRefinement {
        background: None,
        border_color: None,
        box_shadow: None,
        ..style.clone()
    }
}

/// `element` moved by `by` and shown `opacity` of the way: paint only, its layout stays.
pub(crate) fn shifted(
    element: impl IntoElement,
    (by, opacity): (Point<Pixels>, f32),
) -> AnyElement {
    Look::Opacity(opacity).wrap(Look::Translate(by).wrap(element.into_any_element()))
}

/// A value animating toward a target it remembers, so it is retargeted only when the target changes.
pub(crate) struct Tracked<T: MotionValue> {
    pub(crate) motion: Motion<T>,
    pub(crate) target: T,
}

impl<T: MotionValue + PartialEq + Copy> Tracked<T> {
    pub(crate) fn at(value: T, reduce: ReduceMotion) -> Self {
        Self {
            motion: Motion::new(value)
                .with_reduce_motion(reduce)
                .keeping_speed(),
            target: value,
        }
    }

    /// Moves toward `target` with `transition`, or jumps there when `animate` is false.
    pub(crate) fn aim(&mut self, target: T, transition: &Transition, animate: bool) {
        if self.target == target {
            return;
        }
        self.target = target;
        match animate {
            true => self.motion.to(target, transition.clone()),
            false => self.motion.set(target),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flutter's `repeat(period: 1 s)` and `repeat(period: 1 s, reverse: true)`: (elapsed ms, reverse, phase).
    #[test]
    fn a_cycle_repeats_as_flutters_controller() {
        let rows = [
            (0, false, 0.),
            (250, false, 0.25),
            (1250, false, 0.25),
            (250, true, 0.25),
            (1250, true, 0.75),
            (2250, true, 0.25),
        ];
        let start = Instant::now();
        for (elapsed, reverse, phase) in rows {
            let cycle = Cycle {
                start,
                period: Duration::from_secs(1),
                reverse,
            };
            let at = cycle.phase(start + Duration::from_millis(elapsed));
            assert!(
                (at - phase).abs() < 1e-4,
                "{elapsed} ms, reverse {reverse}: {at}"
            );
        }
    }
}
