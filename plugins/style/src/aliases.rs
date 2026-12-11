// Values ported from tailwindlabs/tailwindcss stubs/config.full.js (`transitionDuration`, `transitionTimingFunction`,
// `spacing`, `animation`, `keyframes`) @ v3.4.17 (4f9f603e12b51cc53b8a09c7739b8f88c8eb87eb), unchanged in
// packages/tailwindcss/theme.css @ v4.3.5 (9b2c925c19aae46ff4f9cf54a2fa6d2dbac7fa19). Copyright (c) Tailwind Labs, Inc.
// MIT, see third_party/tailwindcss/LICENSE. And from jamiebuilds/tailwindcss-animate index.js (`animate-in`,
// `animate-out`, `fade-*`, `zoom-*`, `slide-*`, the `enter`/`exit` keyframes and their defaults) @ v1.0.7
// (ac0dd3a3c81681b78f1d8ea5e7478044213995e1). Copyright (c) 2020 Jamie Kyle. MIT, see
// third_party/tailwindcss/LICENSE-ANIMATE.
//
// Changed: a CSS keyframe's transform is one chain row of nested looks (scale inside the translate, as
// `translate3d(…) scale3d(…)` applies); a chain rests at its end, as `animation-fill-mode: both`. Dropped: `spin-in`,
// `spin-out` and the rotate in `enter`/`exit` (parallax-motion's chain looks have no rotation; `animate-spin` turns an
// `svg` through GPUI's own `Transformation`), `running`/`paused`, `fill-mode-*`, `direction-*` (a chain's
// `.repeat(true)` is `alternate`).

//! Tailwind's named animations and motion tokens on parallax-motion's chains (docs/plugin-style.md): tailwindcss-animate's
//! `animate-in` / `animate-out` with `fade-*`, `zoom-*` and `slide-in-from-*` / `slide-out-to-*`; `animate-ping`,
//! `animate-pulse`, `animate-bounce` and `animate-spin`; the `ease-*` and `duration-*` tokens.
//!
//! ```ignore
//! // data-[state=open]:animate-in fade-in zoom-in-95 slide-in-from-top-2 duration-200 ease-out
//! menu.animate("menu").animate_in(REST.fade(0).zoom(95).top(Shift::Spacing(2.))).duration(DURATION_200).curve(EASE_OUT)
//! // animate-out fade-out zoom-out-95, on a Presence child's exit
//! Presence::new("menus", div()).exiting(Effects::new().animate_out(REST.fade(0).zoom(95)))
//! dot.animate("live").animate_loop(&PING)    // animate-ping
//! ```

use std::time::Duration;

use parallax::gpui::{
    Animation, AnimationExt, AnyElement, Axis, ElementId, IntoElement, Point, Svg, Transformation,
    Window, percentage,
};
use parallax::motion::chain::{Chain, Controlled, Effect, EffectEntry, Look};
use parallax::motion::curves::{Cubic, Curves};

use crate::choreo::{KeyframesExt, keyframes};

/// `ease-in`: `cubic-bezier(0.4, 0, 1, 1)` (not CSS's `ease-in`, which is `Curves::EASE_IN`).
pub const EASE_IN: Cubic = Cubic::new(0.4, 0.0, 1.0, 1.0);
/// `ease-out`: `cubic-bezier(0, 0, 0.2, 1)`.
pub const EASE_OUT: Cubic = Cubic::new(0.0, 0.0, 0.2, 1.0);
/// `ease-in-out`, and `transition`'s default timing: `cubic-bezier(0.4, 0, 0.2, 1)`. `ease-linear` is `Curves::LINEAR`.
pub const EASE_IN_OUT: Cubic = Curves::FAST_OUT_SLOW_IN;

/// `duration-0`. Tailwind's delays (`delay-75` …) take the same values.
pub const DURATION_0: Duration = Duration::ZERO;
/// `duration-75`.
pub const DURATION_75: Duration = Duration::from_millis(75);
/// `duration-100`.
pub const DURATION_100: Duration = Duration::from_millis(100);
/// `duration-150`, and the default of `transition` and `animate-in` / `animate-out`.
pub const DURATION_150: Duration = Duration::from_millis(150);
/// `duration-200`.
pub const DURATION_200: Duration = Duration::from_millis(200);
/// `duration-300`.
pub const DURATION_300: Duration = Duration::from_millis(300);
/// `duration-500`.
pub const DURATION_500: Duration = Duration::from_millis(500);
/// `duration-700`.
pub const DURATION_700: Duration = Duration::from_millis(700);
/// `duration-1000`.
pub const DURATION_1000: Duration = Duration::from_millis(1000);

/// One step of Tailwind's spacing scale in rems (`--spacing: 0.25rem`): `slide-in-from-top-2` moves 0.5 rem.
pub const SPACING_REMS: f32 = 0.25;

/// How far a `slide-*` utility moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shift {
    /// Steps of the spacing scale (`slide-in-from-top-2` is `Spacing(2.)`, 0.5 rem at the window's rem size).
    Spacing(f32),
    /// A fraction of the element's own size (`slide-in-from-top-1/2` is `Fraction(0.5)`; bare `slide-in-from-top`
    /// and `-full` are `Fraction(1.)`).
    Fraction(f32),
}

/// Where `animate-in` starts or `animate-out` ends (tailwindcss-animate's `--tw-enter-*` / `--tw-exit-*`): opacity,
/// scale about the centre, and a translate in spacing steps plus fractions of the element's size. Build from
/// [`REST`]: `REST.fade(0).zoom(95).top(Shift::Spacing(2.))`; builders are `const`, so presets can be `const`s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keyframe {
    /// Opacity, multiplied into the element's own.
    pub opacity: f32,
    /// Uniform scale about the centre.
    pub scale: f32,
    /// Translate in steps of the spacing scale.
    pub spacing: Point<f32>,
    /// Translate in fractions of the element's size.
    pub fraction: Point<f32>,
}

/// The element as it is: opacity 1, scale 1, no translate (the `var(…, 1)` / `var(…, 0)` fallbacks).
pub const REST: Keyframe = Keyframe {
    opacity: 1.0,
    scale: 1.0,
    spacing: Point { x: 0.0, y: 0.0 },
    fraction: Point { x: 0.0, y: 0.0 },
};

impl Keyframe {
    /// `fade-in-{percent}` / `fade-out-{percent}`: bare `fade-in` is `fade(0)`.
    pub const fn fade(mut self, percent: u16) -> Self {
        self.opacity = percent as f32 / 100.0;
        self
    }

    /// `zoom-in-{percent}` / `zoom-out-{percent}`: `zoom-in-95` is `zoom(95)`, bare `zoom-in` is `zoom(0)`.
    pub const fn zoom(mut self, percent: u16) -> Self {
        self.scale = percent as f32 / 100.0;
        self
    }

    /// `slide-in-from-top-*` / `slide-out-to-top-*`.
    pub const fn top(self, by: Shift) -> Self {
        self.shift(by, Axis::Vertical, -1.0)
    }

    /// `slide-in-from-bottom-*` / `slide-out-to-bottom-*`.
    pub const fn bottom(self, by: Shift) -> Self {
        self.shift(by, Axis::Vertical, 1.0)
    }

    /// `slide-in-from-left-*` / `slide-out-to-left-*`.
    pub const fn left(self, by: Shift) -> Self {
        self.shift(by, Axis::Horizontal, -1.0)
    }

    /// `slide-in-from-right-*` / `slide-out-to-right-*`.
    pub const fn right(self, by: Shift) -> Self {
        self.shift(by, Axis::Horizontal, 1.0)
    }

    /// Sets the translate along `axis` (`sign` -1 towards the top or left), keeping the other axis, as each utility
    /// sets one `--tw-*-translate-{x,y}`.
    const fn shift(mut self, by: Shift, axis: Axis, sign: f32) -> Self {
        let (steps, fraction) = match by {
            Shift::Spacing(steps) => (steps * sign, 0.0),
            Shift::Fraction(fraction) => (0.0, fraction * sign),
        };
        match axis {
            Axis::Horizontal => {
                self.spacing.x = steps;
                self.fraction.x = fraction;
            }
            Axis::Vertical => {
                self.spacing.y = steps;
                self.fraction.y = fraction;
            }
        }
        self
    }
}

/// tailwindcss-animate's `enter` / `exit` keyframes as one chain row: opacity, translate and scale move together from
/// `from` to `to` along the row's curve.
struct EnterExit {
    from: Keyframe,
    to: Keyframe,
}

impl Effect for EnterExit {
    fn build(
        &self,
        child: AnyElement,
        progress: f32,
        _entry: &EffectEntry,
        window: &Window,
    ) -> AnyElement {
        let at = |from: f32, to: f32| from + (to - from) * progress;
        let rem = window.rem_size() * SPACING_REMS;
        let (from, to) = (self.from, self.to);
        let scaled = Look::Scale {
            scale: at(from.scale, to.scale),
            alignment: Point { x: 0.5, y: 0.5 },
        }
        .wrap(child);
        let moved = Look::Translate(Point {
            x: rem * at(from.spacing.x, to.spacing.x),
            y: rem * at(from.spacing.y, to.spacing.y),
        })
        .wrap(scaled);
        let slid = Look::Slide(Point {
            x: at(from.fraction.x, to.fraction.x),
            y: at(from.fraction.y, to.fraction.y),
        })
        .wrap(moved);
        Look::Opacity(at(from.opacity, to.opacity)).wrap(slid)
    }
}

/// A looping Tailwind animation as data (`animation: ping 1s cubic-bezier(0, 0, 0.2, 1) infinite` with its
/// `@keyframes`): one track per property, `(time, value)` pairs, an empty track adds no row. To add one: a `const`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loop {
    /// One iteration.
    pub duration: Duration,
    /// The easing of each keyframe segment, in order (the last eases the rest).
    pub ease: &'static [Cubic],
    /// Opacity keyframes.
    pub opacity: &'static [(f32, f32)],
    /// Scale keyframes, about the centre.
    pub scale: &'static [(f32, f32)],
    /// Vertical translate keyframes, in fractions of the element's height.
    pub slide_y: &'static [(f32, f32)],
}

/// `animate-ping`: scales to 2 and fades out by 75 %, every second.
pub const PING: Loop = Loop {
    duration: Duration::from_secs(1),
    ease: &[EASE_OUT],
    opacity: &[(0.0, 1.0), (0.75, 0.0), (1.0, 0.0)],
    scale: &[(0.0, 1.0), (0.75, 2.0), (1.0, 2.0)],
    slide_y: &[],
};

/// `animate-pulse`: opacity to 0.5 and back every 2 s (skeletons).
pub const PULSE: Loop = Loop {
    duration: Duration::from_secs(2),
    ease: &[Cubic::new(0.4, 0.0, 0.6, 1.0)],
    opacity: &[(0.0, 1.0), (0.5, 0.5), (1.0, 1.0)],
    scale: &[],
    slide_y: &[],
};

/// `animate-bounce`: up a quarter of its height and down every second, easing in on the way down.
pub const BOUNCE: Loop = Loop {
    duration: Duration::from_secs(1),
    ease: &[Cubic::new(0.8, 0.0, 1.0, 1.0), EASE_OUT],
    opacity: &[],
    scale: &[],
    slide_y: &[(0.0, -0.25), (0.5, 0.0), (1.0, -0.25)],
};

/// `animate-spin`'s iteration: one turn a second, linear.
pub const SPIN: Duration = Duration::from_secs(1);

/// tailwindcss-animate and Tailwind's looping animations on any chain ([`Chain`]: `Animate`, `AnimateList`,
/// `Effects` for a `Presence`).
pub trait TailwindAnimateExt: Chain {
    /// `animate-in`: from `from` to the element as it is, over 150 ms with CSS's default `ease`; `.duration(..)` and
    /// `.curve(..)` after it set its timing (`duration-200 ease-out`).
    fn animate_in(self, from: Keyframe) -> Self {
        self.add_effect(EnterExit { from, to: REST })
            .duration(DURATION_150)
            .curve(Curves::EASE)
    }

    /// `animate-out`: from the element as it is to `to`, timed as [`Self::animate_in`]; it rests at `to`.
    fn animate_out(self, to: Keyframe) -> Self {
        self.add_effect(EnterExit { from: REST, to })
            .duration(DURATION_150)
            .curve(Curves::EASE)
    }

    /// One iteration of `animation` as rows (pair with `.repeat(false)`, or use [`LoopExt::animate_loop`]).
    fn loop_rows(self, animation: &Loop) -> Self {
        let track = |frames: &'static [(f32, f32)]| {
            keyframes(frames.iter().copied()).ease(animation.ease.iter().copied())
        };
        self.effect()
            .duration(animation.duration)
            .curve(Curves::LINEAR)
            .fade_keyframes(track(animation.opacity))
            .scale_keyframes(track(animation.scale))
            .keyframes(track(animation.slide_y), |y| {
                Look::Slide(Point { x: 0.0, y })
            })
    }
}

impl<C: Chain> TailwindAnimateExt for C {}

/// `animate-ping`, `animate-pulse`, `animate-bounce` on an element's chain: forever (`infinite`). Reduce motion rests
/// it at the end of an iteration; gate it with `.motion_safe(cx, ..)` for Tailwind's `motion-safe:`.
pub trait LoopExt: TailwindAnimateExt + Controlled {
    /// Plays `animation` forever: `.animate_loop(&PULSE)`.
    fn animate_loop(self, animation: &Loop) -> Self {
        self.loop_rows(animation).repeat(false)
    }
}

impl<C: Chain + Controlled> LoopExt for C {}

/// `animate-spin` on an icon: one linear turn per [`SPIN`], forever, through GPUI's `svg` transformation (chain looks
/// have no rotation; another element spins by GPUI's `.rotate(percentage(turn))` in a `with_animation`).
pub trait SpinExt: Sized {
    /// `svg().path(..).animate_spin("spinner")`.
    fn animate_spin(self, id: impl Into<ElementId>) -> impl IntoElement;
}

impl SpinExt for Svg {
    fn animate_spin(self, id: impl Into<ElementId>) -> impl IntoElement {
        self.with_animation(id, Animation::new(SPIN).repeat(), |svg, turn| {
            svg.with_transformation(Transformation::rotate(percentage(turn)))
        })
    }
}
