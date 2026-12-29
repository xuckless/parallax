// Ported from flutter/flutter packages/flutter/lib/src/widgets/implicit_animations.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.
//
// `ImplicitlyAnimatedWidgetState`'s rule as a value: when the target changes, animate from the current value to the
// new target (`didUpdateWidget`: `tween.begin = tween.evaluate(animation); tween.end = target`, then `forward` from
// 0), report the end once (`onEnd` on `AnimationStatus.completed`). The value is a `Motion`, so a spring keeps its
// velocity when retargeted, where Flutter's controller restarts from rest. Every Flutter implicit widget is this rule
// over a field: see docs/motion-implicit.md for the table. Dropped: the widget classes (a GPUI element reads the
// value as a style), `TweenAnimationBuilder` (this is it), the `AnimationController` and `Tween` per field (one
// `Motion` per field), curve changes mid-flight (a transition applies from the next change on). Added: a target with a
// NaN or infinite component is ignored (it would never equal itself and restart every frame).

//! Implicit animations: a value that animates whenever its target changes ([`Implicit`], or
//! `window.animated(key, target, transition, cx)` in render), layout transitions for elements that move
//! ([`LayoutExt::layout`], Reanimated's presets) and a box that animates to its child's size
//! ([`LayoutExt::animate_size`], Flutter's `AnimatedSize`). See docs/motion-implicit.md.

mod layout;
mod presets;
mod size;
mod steps;
#[cfg(test)]
mod tests;

use gpui::{App, ElementId, Window};
use web_time::Instant;

pub use layout::{
    AnimatedLayout, AnimatedLayoutExt, LayoutAnimated, LayoutExt, layout_frame, with_layout_frame,
};
pub use presets::{
    CurvedTransition, EntryExitTransition, FadingTransition, JumpingTransition, Layout,
    LayoutTransition, LinearTransition, Plan, SequencedTransition,
};
pub use size::AnimatedSize;
pub use steps::{Step, Steps};

use crate::motion::{Motion, MotionKind, MotionValue, ReduceMotion, Transition};

/// Where an implicit animation is. `Ended` lasts one frame: the one its animation completed on (Flutter's `onEnd`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// At the target, nothing to report.
    Resting,
    /// Moving to the target.
    Animating,
    /// Reached the target on this frame.
    Ended,
}

/// A value that animates to each new target from wherever it is (Flutter's `ImplicitlyAnimatedWidget`). Hold one in
/// a view and call [`Self::animate`] while rendering with the target the view wants now; or let the window keep it
/// with [`ImplicitExt::animated`].
pub struct Implicit<T: MotionValue> {
    motion: Motion<T>,
    target: T,
    phase: Phase,
}

impl<T: MotionValue> Implicit<T> {
    /// Resting at `value` (Flutter's first build: no animation).
    pub fn new(value: T) -> Self {
        Implicit {
            motion: Motion::new(value.clone()).with_kind(MotionKind::Implicit),
            target: value,
            phase: Phase::Resting,
        }
    }

    /// Sets how this value answers the OS reduce-motion setting (reduced: it jumps to each new target).
    pub fn with_reduce_motion(mut self, reduce_motion: ReduceMotion) -> Self {
        self.motion = self.motion.with_reduce_motion(reduce_motion);
        self
    }

    /// The value at the last frame.
    pub fn value(&self) -> T {
        self.motion.value()
    }

    /// Where it is: resting, animating, or ended on the last frame.
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Wants `target`: starts a `transition` to it if it is new, then advances to the frame at `now`
    /// (`os_reduce_motion` is `App::reduce_motion`). Returns the value. A target that is not finite is ignored.
    pub fn update(
        &mut self,
        target: T,
        transition: impl Into<Transition>,
        now: Instant,
        os_reduce_motion: bool,
    ) -> T {
        let components = target.to_components();
        let finite = components[..T::COMPONENTS].iter().all(|c| c.is_finite());
        let started = finite && target != self.target;
        if started {
            self.motion.to(target.clone(), transition);
            self.target = target;
        }
        let moving = self.motion.tick(now, os_reduce_motion);
        // phase × (started now, still moving) → next. A start that lands at once (reduced motion, zero duration)
        // still ends, as Flutter's controller completes at once then.
        self.phase = match (self.phase, started, moving) {
            (_, _, true) => Phase::Animating,
            (Phase::Animating, _, false) | (_, true, false) => Phase::Ended,
            (Phase::Resting | Phase::Ended, false, false) => Phase::Resting,
        };
        self.motion.value()
    }

    /// [`Self::update`] at this frame; asks for the next frame while the value moves. Call it while rendering.
    pub fn animate(
        &mut self,
        target: T,
        transition: impl Into<Transition>,
        window: &mut Window,
        cx: &App,
    ) -> T {
        let value = self.update(
            target,
            transition,
            crate::animation_now(cx),
            crate::AppReduceMotion::resolve(cx),
        );
        if self.phase == Phase::Animating {
            window.request_animation_frame();
        }
        value
    }
}

/// An implicit value the window keeps for you, keyed like any element state.
pub trait ImplicitExt {
    /// The value under `key`, animating to `target` by `transition` whenever `target` changes: `div().w(window
    /// .animated("width", px(if wide { 300. } else { 80. }), Spring::GENTLE, cx))`. The value lives while an
    /// element renders it with this key in consecutive frames (GPUI's `use_keyed_state`); the first frame rests at
    /// `target`.
    fn animated<T: MotionValue>(
        &mut self,
        key: impl Into<ElementId>,
        target: T,
        transition: impl Into<Transition>,
        cx: &mut App,
    ) -> T;
}

impl ImplicitExt for Window {
    fn animated<T: MotionValue>(
        &mut self,
        key: impl Into<ElementId>,
        target: T,
        transition: impl Into<Transition>,
        cx: &mut App,
    ) -> T {
        let initial = target.clone();
        let state = self.use_keyed_state(key, cx, |_, _| Implicit::new(initial));
        state.update(cx, |implicit, cx| {
            implicit.animate(target, transition, self, cx)
        })
    }
}
