//! The feedback widgets' two motion helpers: [`cycle`], the phase of an endless animation (an indeterminate
//! progress bar, a spinner, a skeleton's pulse), and [`Tracked`], a value that animates to each new target. Both
//! tick only while their element renders, so a hidden or removed one asks for no frames (docs/widgets-feedback.md).

use std::time::Duration;

use gpui::{App, ElementId, Window};
use parallax_motion::{
    AnimationController, Motion, ReduceMotion, Transition,
    motion::{MotionValue, Repeat},
};

use crate::ActiveTheme as _;

/// This frame's phase in `0..=1` of the loop keyed by `id`, running every `period` (there and back when `reverse`):
/// one parallax-motion `AnimationController` repeating in the element's keyed state, as Flutter's indicators repeat
/// theirs. `None` under reduced motion (`theme.motion.reduce_motion` against the OS), when the caller draws a still
/// frame. A zero period never starts.
pub(crate) fn cycle(
    id: impl Into<ElementId>,
    period: Duration,
    reverse: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<f32> {
    let reduced = cx.theme().motion.reduce_motion.resolve(cx.reduce_motion());
    let controller = window.use_keyed_state(id.into(), cx, |_, _| {
        AnimationController::new().with_duration(period)
    });
    controller.update(cx, |controller, cx| {
        let running = match (reduced, controller.is_animating()) {
            (true, true) => {
                controller.stop();
                false
            }
            (true, false) => false,
            (false, true) => true,
            (false, false) => controller
                .repeat(Repeat {
                    reverse,
                    period: Some(period),
                    ..Repeat::default()
                })
                .is_ok(),
        };
        let phase = controller.sample(window, cx) as f32;
        running.then_some(phase)
    })
}

/// A value animating toward a target it remembers, so it is retargeted only when the target changes.
pub(crate) struct Tracked<T: MotionValue> {
    pub(crate) motion: Motion<T>,
    pub(crate) target: T,
}

impl<T: MotionValue + PartialEq + Copy> Tracked<T> {
    pub(crate) fn at(value: T, reduce: ReduceMotion) -> Self {
        Self {
            motion: Motion::new(value).with_reduce_motion(reduce),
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
