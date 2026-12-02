// Ported from gskinner/flutter_animate lib/src/animate.dart (`Animate.addEffect`, `defaultDuration`, `defaultCurve`),
// lib/src/flutter_animate.dart (`AnimateManager`, `EffectEntry`), lib/src/effect_list.dart (`EffectList`) and
// lib/src/effects/then_effect.dart @ v4.5.2 (62c12040b1e3f80403b4fbfa48649155df006eb5). Copyright (c) 2022, Grant
// Skinner. BSD-3-Clause, see third_party/flutter_animate/LICENSE.
//
// Chains as data: an [`Effects`] list holds one [`EffectRow`] per call (`fade_in()`, `then()`, …), each with an
// optional delay, duration and curve; [`resolve`] is `Animate.addEffect`'s timing rule over the rows (a row without a
// delay, duration or curve inherits the previous row's, `then()` starts a new baseline at the previous row's end).
// Changed: Dart's named arguments are row modifiers (`.fade_in().duration(ms)` for `fadeIn(duration: ms)`); a
// negative delay is `Delay::Before`; `Animate.defaultDuration`/`defaultCurve` are constants (Dart's are mutable
// statics; Parallax keeps no globals); a delay that would be negative is clamped to zero (Dart asserts). Dropped:
// `reparentTypes` (GPUI has no parent-data widgets), `restartOnHotReload`.

//! Chains of effects as data (flutter_animate's `Animate`), Reanimated's entering and exiting presets on them, and a
//! [`Presence`] host that keeps a removed child alive while it animates out. See docs/motion-chains.md.

mod animate;
mod effects;
mod presence;
mod presets;
#[cfg(test)]
mod tests;

use std::{rc::Rc, time::Duration};

use gpui::{AnyElement, Hsla, Pixels, Point, Window};

pub use animate::{
    Animate, AnimateExt, AnimateList, AnimateListExt, Callback, Controlled, Controls, Play,
};
pub use effects::{
    CustomEffect, CustomEffectBuilder, Effect, FadeEffect, Layer, Look, MoveEffect, Reach,
    ScaleEffect, ShakeEffect, SlideEffect, TintEffect,
};
pub use presence::{Builder, Presence};
pub use presets::{
    AnimationBuilder, Base, BaseAnimationBuilder, Driven, LayoutAnimation, Preset, SpringCurve,
    TIMING_DURATION, Values, in_out_quad,
};

use crate::curves::{Curve, Curves, Interval};

/// flutter_animate's `Animate.defaultDuration`: the duration of the first row that names none.
pub const DEFAULT_DURATION: Duration = Duration::from_millis(300);

/// Where a row starts, relative to the chain's baseline (flutter_animate's `Effect.delay`, which may be negative).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delay {
    /// After the baseline.
    After(Duration),
    /// Before the baseline (a negative delay: `blur(delay: -150.ms)` after a `then()`).
    Before(Duration),
}

impl Delay {
    fn micros(self) -> i128 {
        match self {
            Delay::After(d) => d.as_micros() as i128,
            Delay::Before(d) => -(d.as_micros() as i128),
        }
    }
}

/// What a row adds to the chain.
#[derive(Clone)]
pub enum RowKind {
    /// flutter_animate's plain `Effect`: draws nothing, sets the delay, duration and curve the next rows inherit.
    Timing,
    /// `ThenEffect`: the next rows' delays count from the previous row's end plus this row's delay.
    Then,
    /// An effect that draws.
    Draw(Rc<dyn Effect>),
}

/// One effect of a chain with its own timing; `None` inherits the previous row's (flutter_animate's `Effect` fields).
#[derive(Clone)]
pub struct EffectRow {
    /// What the row adds.
    pub kind: RowKind,
    /// When it starts, from the baseline (`None`: the previous row's start).
    pub delay: Option<Delay>,
    /// How long it runs (`None`: the previous row's, or [`DEFAULT_DURATION`]).
    pub duration: Option<Duration>,
    /// Its easing (`None`: the previous row's, or linear).
    pub curve: Option<Rc<dyn Curve>>,
}

impl EffectRow {
    /// A row of `kind` that inherits all its timing.
    pub fn new(kind: RowKind) -> Self {
        EffectRow {
            kind,
            delay: None,
            duration: None,
            curve: None,
        }
    }
}

/// A row with its timing resolved (flutter_animate's `EffectEntry`).
#[derive(Clone)]
pub struct EffectEntry {
    /// What the row adds.
    pub kind: RowKind,
    /// When it starts, from the start of the chain.
    pub delay: Duration,
    /// How long it runs.
    pub duration: Duration,
    /// Its easing.
    pub curve: Rc<dyn Curve>,
}

impl EffectEntry {
    /// When it ends, from the start of the chain.
    pub fn end(&self) -> Duration {
        self.delay + self.duration
    }

    /// Its eased progress when the chain's controller is at `value` (0 to 1 over `total`): flutter_animate's
    /// `buildAnimation`, `Interval(begin / total, end / total, curve)`. A chain of no length is at its value; a row
    /// of no length is a step, 0 before it and 1 from its start on (an `Interval` would divide by zero).
    pub fn progress(&self, value: f64, total: Duration) -> f32 {
        if total.is_zero() {
            return value as f32;
        }
        let total = total.as_secs_f64();
        let (begin, end) = (
            (self.delay.as_secs_f64() / total) as f32,
            (self.end().as_secs_f64() / total) as f32,
        );
        if begin == end {
            return if value as f32 >= end { 1.0 } else { 0.0 };
        }
        Interval {
            begin,
            end,
            curve: self.curve.clone(),
        }
        .transform(value as f32)
    }
}

/// A chain's rows with their timing resolved, and its length.
#[derive(Clone)]
pub struct Resolved {
    /// One entry per row, in order.
    pub entries: Vec<EffectEntry>,
    /// The chain's length: the latest end of any row but `then()` (flutter_animate's `Animate.duration`).
    pub duration: Duration,
}

/// `Animate.addEffect`'s timing rule, over a whole chain.
pub fn resolve(rows: &[EffectRow]) -> Resolved {
    let mut base: i128 = 0;
    let mut total = Duration::ZERO;
    let mut entries: Vec<EffectEntry> = Vec::with_capacity(rows.len());
    for row in rows {
        let prior = entries.last();
        let delay = match (&row.kind, row.delay) {
            (RowKind::Then, delay) => {
                let prior_end = prior.map_or(0, |p| p.end().as_micros() as i128);
                base = prior_end + delay.map_or(0, Delay::micros);
                base
            }
            (RowKind::Timing | RowKind::Draw(_), Some(delay)) => base + delay.micros(),
            (RowKind::Timing | RowKind::Draw(_), None) => {
                prior.map_or(base, |p| p.delay.as_micros() as i128)
            }
        };
        let entry = EffectEntry {
            kind: row.kind.clone(),
            delay: Duration::from_micros(delay.max(0) as u64),
            duration: row
                .duration
                .or(prior.map(|p| p.duration))
                .unwrap_or(DEFAULT_DURATION),
            curve: row.curve.clone().unwrap_or_else(|| {
                prior.map_or_else(
                    || Rc::new(Curves::LINEAR) as Rc<dyn Curve>,
                    |p| p.curve.clone(),
                )
            }),
        };
        if !matches!(entry.kind, RowKind::Then) && entry.end() > total {
            total = entry.end();
        }
        entries.push(entry);
    }
    Resolved {
        entries,
        duration: total,
    }
}

/// A chain of effects as data (flutter_animate's `EffectList`): build it once, share it, hand it to
/// [`Chain::add_effects`] on any element's [`Animate`].
#[derive(Clone, Default)]
pub struct Effects {
    /// The rows, in order.
    pub rows: Vec<EffectRow>,
}

impl Effects {
    /// An empty chain.
    pub fn new() -> Self {
        Effects::default()
    }
}

impl Chain for Effects {
    fn rows_mut(&mut self) -> &mut Vec<EffectRow> {
        &mut self.rows
    }
}

/// The chain builder on [`Effects`], [`Animate`] and [`AnimateList`] (flutter_animate's `AnimateManager` with its
/// effect extensions). Each effect call adds a row; `.delay`, `.duration` and `.curve` set the last row's timing.
/// Arguments flutter_animate takes as nullable are `impl Into<Option<_>>`: pass a value or `None` for its default.
pub trait Chain: Sized {
    /// The rows (flutter_animate's entries before timing).
    fn rows_mut(&mut self) -> &mut Vec<EffectRow>;

    /// Adds a row (flutter_animate's `addEffect`).
    fn add_row(mut self, row: EffectRow) -> Self {
        self.rows_mut().push(row);
        self
    }

    /// Adds an effect that draws, inheriting its timing.
    fn add_effect(self, effect: impl Effect + 'static) -> Self {
        self.add_row(EffectRow::new(RowKind::Draw(Rc::new(effect))))
    }

    /// Adds every row of `effects` (flutter_animate's `addEffects`; also takes a Reanimated preset).
    fn add_effects(mut self, effects: impl Into<Effects>) -> Self {
        self.rows_mut().extend(effects.into().rows);
        self
    }

    /// Edits the last row; on an empty chain, adds a [`RowKind::Timing`] row first, so timing set before any effect
    /// is inherited by the effects after it.
    fn edit_last(mut self, edit: impl FnOnce(&mut EffectRow)) -> Self {
        let rows = self.rows_mut();
        if rows.is_empty() {
            rows.push(EffectRow::new(RowKind::Timing));
        }
        if let Some(row) = rows.last_mut() {
            edit(row);
        }
        self
    }

    /// The last row starts `delay` after the baseline (flutter_animate's `delay:`).
    fn delay(self, delay: Duration) -> Self {
        self.edit_last(|row| row.delay = Some(Delay::After(delay)))
    }

    /// The last row starts `lead` before the baseline (a negative `delay:`).
    fn early(self, lead: Duration) -> Self {
        self.edit_last(|row| row.delay = Some(Delay::Before(lead)))
    }

    /// The last row runs for `duration` (flutter_animate's `duration:`).
    fn duration(self, duration: Duration) -> Self {
        self.edit_last(|row| row.duration = Some(duration))
    }

    /// The last row eases along `curve` (flutter_animate's `curve:`).
    fn curve(self, curve: impl Curve + 'static) -> Self {
        self.edit_last(|row| row.curve = Some(Rc::new(curve)))
    }

    /// A row that draws nothing and sets the timing the next rows inherit (flutter_animate's `effect()`).
    fn effect(self) -> Self {
        self.add_row(EffectRow::new(RowKind::Timing))
    }

    /// The next rows count their delays from the previous row's end (flutter_animate's `then()`).
    fn then(self) -> Self {
        self.add_row(EffectRow::new(RowKind::Then))
    }

    /// Fades between `begin` and `end` (default 0 to 1; `end` alone fades from 1).
    fn fade(self, begin: impl Into<Option<f32>>, end: impl Into<Option<f32>>) -> Self {
        self.add_effect(FadeEffect::new(begin.into(), end.into()))
    }

    /// Fades in from 0 to 1.
    fn fade_in(self) -> Self {
        self.add_effect(FadeEffect::new(Some(FadeEffect::DEFAULT_VALUE), Some(1.0)))
    }

    /// Fades out from 1 to 0.
    fn fade_out(self) -> Self {
        self.add_effect(FadeEffect::new(Some(FadeEffect::NEUTRAL_VALUE), Some(0.0)))
    }

    /// Moves by fractions of the element's size (default from `(0, -0.5)` to `(0, 0)`).
    fn slide(
        self,
        begin: impl Into<Option<Point<f32>>>,
        end: impl Into<Option<Point<f32>>>,
    ) -> Self {
        self.add_effect(SlideEffect::new(begin.into(), end.into()))
    }

    /// Moves horizontally by fractions of the element's width (default from -0.5 to 0).
    fn slide_x(self, begin: impl Into<Option<f32>>, end: impl Into<Option<f32>>) -> Self {
        let (begin, end) = SlideEffect::axis(begin.into(), end.into());
        self.add_effect(SlideEffect::new(
            Some(Point::new(begin, 0.)),
            Some(Point::new(end, 0.)),
        ))
    }

    /// Moves vertically by fractions of the element's height (default from -0.5 to 0).
    fn slide_y(self, begin: impl Into<Option<f32>>, end: impl Into<Option<f32>>) -> Self {
        let (begin, end) = SlideEffect::axis(begin.into(), end.into());
        self.add_effect(SlideEffect::new(
            Some(Point::new(0., begin)),
            Some(Point::new(0., end)),
        ))
    }

    /// Moves by pixels (flutter_animate's `move`; default from `(0, -16)` to `(0, 0)`).
    fn move_(
        self,
        begin: impl Into<Option<Point<Pixels>>>,
        end: impl Into<Option<Point<Pixels>>>,
    ) -> Self {
        self.add_effect(MoveEffect::new(
            begin.into().map(Reach::from),
            end.into().map(Reach::from),
        ))
    }

    /// Moves horizontally by pixels (default from -16 to 0).
    fn move_x(self, begin: impl Into<Option<Pixels>>, end: impl Into<Option<Pixels>>) -> Self {
        let (begin, end) = MoveEffect::axis(begin.into(), end.into());
        self.add_effect(MoveEffect::new(
            Some(Point::new(begin, Pixels::ZERO).into()),
            Some(Point::new(end, Pixels::ZERO).into()),
        ))
    }

    /// Moves vertically by pixels (default from -16 to 0).
    fn move_y(self, begin: impl Into<Option<Pixels>>, end: impl Into<Option<Pixels>>) -> Self {
        let (begin, end) = MoveEffect::axis(begin.into(), end.into());
        self.add_effect(MoveEffect::new(
            Some(Point::new(Pixels::ZERO, begin).into()),
            Some(Point::new(Pixels::ZERO, end).into()),
        ))
    }

    /// Scales about the element's centre (flutter_animate's `scaleXY`, the only scale GPUI's paint transform draws;
    /// default 0 to 1, `end` alone from 1).
    fn scale(self, begin: impl Into<Option<f32>>, end: impl Into<Option<f32>>) -> Self {
        self.add_effect(ScaleEffect::new(begin.into(), end.into()))
    }

    /// Tints with `color` (default black) from strength `begin` to `end` (default 0 to 1).
    fn tint(
        self,
        color: impl Into<Option<Hsla>>,
        begin: impl Into<Option<f32>>,
        end: impl Into<Option<f32>>,
    ) -> Self {
        self.add_effect(TintEffect::new(color.into(), begin.into(), end.into()))
    }

    /// Takes a tint away (default strength 1 to 0).
    fn untint(
        self,
        color: impl Into<Option<Hsla>>,
        begin: impl Into<Option<f32>>,
        end: impl Into<Option<f32>>,
    ) -> Self {
        self.add_effect(TintEffect::new(
            color.into(),
            Some(begin.into().unwrap_or(1.0)),
            Some(end.into().unwrap_or(TintEffect::NEUTRAL_VALUE)),
        ))
    }

    /// Shakes `hz` times a second (default 8) by `offset` (default 5 px sideways; see [`ShakeEffect`]).
    fn shake(self, hz: impl Into<Option<f32>>, offset: impl Into<Option<Point<Pixels>>>) -> Self {
        self.add_effect(ShakeEffect::new(hz.into(), offset.into()))
    }

    /// Shakes sideways by `amount` (default 5 px).
    fn shake_x(self, hz: impl Into<Option<f32>>, amount: impl Into<Option<Pixels>>) -> Self {
        let amount = amount.into().unwrap_or(ShakeEffect::DEFAULT_MOVE);
        self.add_effect(ShakeEffect::new(
            hz.into(),
            Some(Point::new(amount, Pixels::ZERO)),
        ))
    }

    /// Shakes up and down by `amount` (default 5 px).
    fn shake_y(self, hz: impl Into<Option<f32>>, amount: impl Into<Option<Pixels>>) -> Self {
        let amount = amount.into().unwrap_or(ShakeEffect::DEFAULT_MOVE);
        self.add_effect(ShakeEffect::new(
            hz.into(),
            Some(Point::new(Pixels::ZERO, amount)),
        ))
    }

    /// The app's own effect: `builder` wraps the element for each value from `begin` to `end` (default 0 to 1).
    fn custom(
        self,
        begin: impl Into<Option<f32>>,
        end: impl Into<Option<f32>>,
        builder: impl Fn(AnyElement, f32, &Window) -> AnyElement + 'static,
    ) -> Self {
        self.add_effect(CustomEffect::new(begin.into(), end.into(), builder))
    }
}
