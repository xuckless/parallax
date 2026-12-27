// Stagger ported from motiondivision/motion packages/motion-dom/src/utils/stagger.ts (`stagger`, `getOriginIndex`)
// @ v15.0.2 (a0edfa4242aa3571eaea010e258e702117a1be6e); the repeat rule (`repeatType` loop / reverse / mirror) from
// packages/motion-dom/src/animation/track.ts at the same commit. Copyright (c) 2024 Motion B.V. MIT, see
// third_party/motion/LICENSE.
//
// Changed: distances are worked out per list (GPUI rebuilds each frame; Framer caches them per total); `from` is an
// enum (`StaggerFrom`). Dropped: `from: "random"` (no random source in a pure function), `repeatDelay`.

//! Choreography on parallax-motion's chains: stagger (Framer's `staggerChildren` / `stagger()`, CSS
//! `animation-delay: calc(var(--i) * 40ms)`) and keyframes (CSS `@keyframes`, Framer's `animate={{ x: [0, 100, 50] }}`
//! with `times` and `ease`), as chain effects and as a [`Driver`] for [`Motion`](parallax::motion::Motion).

use std::{rc::Rc, time::Duration};

use parallax::gpui::{AnyElement, Hsla, Pixels, Point, Size, point};
use parallax::motion::chain::{Animate, AnimateList, Chain, Controlled, Effect, EffectEntry, Look};
use parallax::motion::curves::{
    Animatable, ConstantTween, Curve, Curves, Lerp, Tween, TweenSequence, TweenSequenceItem,
};
use parallax::motion::motion::{Driver, Frame, MotionValue, central_difference};
use parallax::motion::{Error, Oklab};

/// Delays one chain by its place in a list: `index * each` on top of its `animate_delay` (CSS
/// `animation-delay: calc(var(--i) * 40ms)`, flutter_animate's `interval`).
///
/// ```ignore
/// rows.iter().enumerate().map(|(i, row)| row.animate(("row", i)).stagger(i, ms(40)).fade_in())
/// ```
pub trait StaggerExt: Controlled {
    /// Waits `each` once per `index` more before playing.
    fn stagger(mut self, index: usize, each: Duration) -> Self {
        let controls = self.controls_mut();
        controls.delay = controls
            .delay
            .saturating_add(each.saturating_mul(u32::try_from(index).unwrap_or(u32::MAX)));
        self
    }
}

impl<E> StaggerExt for Animate<E> {}

/// Where a stagger starts (Framer's `stagger(…, { from })`). To extend: a variant and its origin in
/// `Stagger::distances`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StaggerFrom {
    /// The first child goes first (`"first"`, the default).
    First,
    /// The last child goes first (`"last"`, Framer's `staggerDirection: -1`).
    Last,
    /// The middle goes first, the ends last (`"center"`, GSAP's `from: "center"`).
    Center,
    /// The ends go first, the middle last (`"edges"`).
    Edges,
    /// This child goes first, the others by their distance from it (`from: 3`).
    Index(usize),
}

/// A stagger over a list (Framer's `stagger(each, { from, ease, grid })`): build with [`stagger`], play with
/// [`StaggerChildrenExt::stagger_children`].
#[derive(Clone)]
pub struct Stagger {
    /// The wait per step of distance from the origin.
    pub each: Duration,
    /// Where the stagger starts.
    pub from: StaggerFrom,
    /// Eases the delays over the list (`None`: evenly spaced).
    pub ease: Option<Rc<dyn Curve>>,
    /// The list as a grid of `(columns, rows)` in reading order; delays follow the 2D distance from the origin.
    pub grid: Option<(usize, usize)>,
}

/// A stagger of `each` per child from the first (Framer's `stagger(0.04)`): `stagger(ms(40)).from(StaggerFrom::Center)`.
pub fn stagger(each: Duration) -> Stagger {
    Stagger {
        each,
        from: StaggerFrom::First,
        ease: None,
        grid: None,
    }
}

impl Stagger {
    /// Starts from `from` (Framer's `from`).
    pub fn from(mut self, from: StaggerFrom) -> Self {
        self.from = from;
        self
    }

    /// Eases the delays along `curve` (Framer's `ease`): `Curves::EASE_OUT` bunches the late starts together.
    pub fn ease(mut self, curve: impl Curve + 'static) -> Self {
        self.ease = Some(Rc::new(curve));
        self
    }

    /// Treats the list as `columns` × `rows` in reading order (Framer's `grid`).
    pub fn grid(mut self, columns: usize, rows: usize) -> Self {
        self.grid = Some((columns, rows));
        self
    }

    /// Each child's distance from the origin, in steps, and the distance easing normalises by (Framer's
    /// `distances` with its last entry).
    fn distances(&self, total: usize) -> (Vec<f32>, f32) {
        let (columns, rows) = self.grid.unwrap_or((usize::MAX, 1));
        let columns = columns.max(1);
        let last_x = columns.min(total).saturating_sub(1) as f32;
        let last_y = (rows.max(total.div_ceil(columns))).saturating_sub(1) as f32;
        let (origin_x, origin_y) = match self.from {
            StaggerFrom::Index(index) => ((index % columns) as f32, (index / columns) as f32),
            StaggerFrom::First => (0.0, 0.0),
            StaggerFrom::Last => (last_x, last_y),
            StaggerFrom::Center | StaggerFrom::Edges => (last_x * 0.5, last_y * 0.5),
        };
        let distances: Vec<f32> = (0..total)
            .map(|j| {
                let (x, y) = ((j % columns) as f32, (j / columns) as f32);
                let (edge_x, edge_y) = ((x).min(last_x - x), (y).min(last_y - y));
                match self.from {
                    StaggerFrom::Edges => {
                        let first = if last_x > 0.0 { edge_x } else { edge_y };
                        let second = if last_y > 0.0 { edge_y } else { edge_x };
                        first.min(second)
                    }
                    StaggerFrom::First
                    | StaggerFrom::Last
                    | StaggerFrom::Center
                    | StaggerFrom::Index(_) => (x - origin_x).hypot(y - origin_y),
                }
            })
            .collect();
        let norm = match self.grid {
            Some(_) => distances.iter().copied().fold(0.0, f32::max),
            None => total as f32,
        };
        (distances, norm)
    }
}

/// Framer's `staggerChildren` on an [`AnimateList`]: each child's chain waits by its distance from the origin.
///
/// ```ignore
/// div().children(rows.animate_list("rows", Duration::ZERO).fade_in().stagger_children(stagger(ms(40)).from(StaggerFrom::Center)))
/// ```
pub trait StaggerChildrenExt {
    /// The children, each delayed by the list's `animate_delay` (Framer's `startDelay`, `delayChildren`) plus its
    /// stagger. Replaces the list's `interval`.
    fn stagger_children(self, stagger: Stagger) -> Vec<Animate<AnyElement>>;
}

impl StaggerChildrenExt for AnimateList {
    fn stagger_children(mut self, stagger: Stagger) -> Vec<Animate<AnyElement>> {
        let start = self.controls_mut().delay;
        let children: Vec<_> = self.into_iter().collect();
        let (distances, norm) = stagger.distances(children.len());
        let max = stagger.each.as_secs_f32() * norm;
        children
            .into_iter()
            .zip(distances)
            .map(|(child, distance)| {
                let delay = stagger.each.as_secs_f32() * distance;
                let delay = match &stagger.ease {
                    Some(curve) if max > 0.0 => {
                        curve.transform((delay / max).clamp(0.0, 1.0)) * max
                    }
                    Some(_) | None => delay,
                };
                // A NaN or negative delay (a curve's overshoot) is none; one past `Duration`'s range is its max.
                let delay = match delay.is_nan() {
                    true => Duration::ZERO,
                    false => Duration::try_from_secs_f32(delay.max(0.0)).unwrap_or(Duration::MAX),
                };
                child.animate_delay(start.saturating_add(delay))
            })
            .collect()
    }
}

/// Values at points of progress (CSS `@keyframes`, Framer's keyframe arrays with `times`), each segment eased by
/// its own curve. Build with [`keyframes`]; play as a chain effect ([`KeyframesExt`]) or drive a `Motion` with
/// [`KeyframesDriver`].
#[derive(Clone)]
pub struct Keyframes<T> {
    frames: Vec<(f32, T)>,
    ease: Vec<Rc<dyn Curve>>,
}

/// Keyframes at `(time, value)` pairs, times in `[0, 1]` (CSS `0% { … } 40% { … } 100% { … }`, Framer's
/// `animate={{ x: [0, 100, 50] }}` with `times: [0, 0.4, 1]`): `keyframes([(0.0, 0.0), (0.4, 1.0), (1.0, 0.5)])`.
///
/// Times are clamped to `[0, 1]` (NaN is 0) and sorted; before the first time the value is the first, after the last the last
/// (CSS fills a missing `0%`/`100%` the same way). Two frames at one time jump there. No frames: nothing animates.
pub fn keyframes<T>(frames: impl IntoIterator<Item = (f32, T)>) -> Keyframes<T> {
    let mut frames: Vec<(f32, T)> = frames
        .into_iter()
        .map(|(time, value)| {
            (
                if time.is_nan() {
                    0.0
                } else {
                    time.clamp(0.0, 1.0)
                },
                value,
            )
        })
        .collect();
    frames.sort_by(|a, b| a.0.total_cmp(&b.0));
    Keyframes {
        frames,
        ease: Vec::new(),
    }
}

impl<T: Lerp + Clone + 'static> Keyframes<T> {
    /// The easing of each segment, in order (Framer's `ease: [..]`, CSS's per-keyframe `animation-timing-function`);
    /// the last curve also eases the segments after it, so one curve eases them all. Default: ease-in-out
    /// (Framer's default for keyframes).
    pub fn ease<C: Curve + 'static>(mut self, curves: impl IntoIterator<Item = C>) -> Self {
        self.ease = curves
            .into_iter()
            .map(|curve| Rc::new(curve) as Rc<dyn Curve>)
            .collect();
        self
    }

    /// The keyframes as parallax-motion's `TweenSequence` over progress `[0, 1]`: a hold before the first time,
    /// one eased tween per segment of positive length, a hold after the last time. Fails on no frames.
    pub fn sequence(&self) -> Result<TweenSequence<T>, Error> {
        let mut items = Vec::new();
        if let Some((time, value)) = self.frames.first()
            && *time > 0.0
        {
            items.push(TweenSequenceItem::new(ConstantTween(value.clone()), *time));
        }
        for (segment, pair) in self.frames.windows(2).enumerate() {
            let [(t0, v0), (t1, v1)] = pair else { continue };
            if t1 > t0 {
                let curve = self
                    .ease
                    .get(segment)
                    .or(self.ease.last())
                    .cloned()
                    .unwrap_or_else(|| Rc::new(Curves::EASE_IN_OUT));
                let tween = Tween::new(v0.clone(), v1.clone()).chain(curve);
                items.push(TweenSequenceItem::new(tween, t1 - t0));
            }
        }
        if let [rest @ .., (time, value)] = self.frames.as_slice() {
            // Frames after the last segment: a hold to the end, or a jump at it (two frames at time 1), which takes
            // the least share a sequence can give.
            let weight = match rest.last() {
                _ if *time < 1.0 => Some(1.0 - time),
                _ if items.is_empty() => Some(1.0),
                Some((before, _)) if before == time => Some(f32::EPSILON),
                _ => None,
            };
            if let Some(weight) = weight {
                items.push(TweenSequenceItem::new(ConstantTween(value.clone()), weight));
            }
        }
        TweenSequence::new(items)
    }

    /// The values in reverse order at the same times, with the same easing (Framer's mirrored generator).
    fn mirrored(&self) -> Self {
        let values = self.frames.iter().rev().map(|(_, value)| value.clone());
        Keyframes {
            frames: self
                .frames
                .iter()
                .map(|(time, _)| *time)
                .zip(values)
                .collect(),
            ease: self.ease.clone(),
        }
    }
}

/// A chain effect that sets one [`Look`] from keyframes over the row's progress.
pub struct KeyframeEffect<T> {
    /// The keyframes as a sequence over progress.
    pub sequence: TweenSequence<T>,
    /// How a value looks.
    pub look: fn(T) -> Look,
}

impl<T> Effect for KeyframeEffect<T> {
    fn look(&self, progress: f32, _entry: &EffectEntry, _viewport: Size<Pixels>) -> Option<Look> {
        Some((self.look)(
            self.sequence.evaluate(progress.clamp(0.0, 1.0)),
        ))
    }
}

/// Keyframes as chain rows (CSS `animation: pulse 1s` with `@keyframes pulse`): each runs over its row's duration;
/// `.duration`, `.delay` and `.repeat(reverse)` on the chain apply as to any effect.
///
/// ```ignore
/// div().animate("pop").scale_keyframes(keyframes([(0.0, 0.8), (0.6, 1.1), (1.0, 1.0)])).duration(ms(400))
/// ```
pub trait KeyframesExt: Chain {
    /// Keyframes drawn through `look` (the engine under the named rows below); empty keyframes add no row.
    fn keyframes<T: Lerp + Clone + 'static>(
        self,
        frames: Keyframes<T>,
        look: fn(T) -> Look,
    ) -> Self {
        match frames.sequence() {
            Ok(sequence) => self.add_effect(KeyframeEffect { sequence, look }),
            Err(_) => self,
        }
    }

    /// Opacity keyframes (`@keyframes { 0% { opacity: 0 } … }`).
    fn fade_keyframes(self, frames: Keyframes<f32>) -> Self {
        self.keyframes(frames, Look::Opacity)
    }

    /// Uniform scale keyframes about the centre (`transform: scale(…)`).
    fn scale_keyframes(self, frames: Keyframes<f32>) -> Self {
        self.keyframes(frames, |scale| Look::Scale {
            scale,
            alignment: point(0.5, 0.5),
        })
    }

    /// Offset keyframes in pixels (`transform: translate(…)`, Framer's `x`/`y` arrays).
    fn move_keyframes(self, frames: Keyframes<Point<Pixels>>) -> Self {
        self.keyframes(frames, Look::Translate)
    }

    /// Tint keyframes painted over the element (its alpha is the strength), interpolated in premultiplied OKLab.
    fn tint_keyframes(self, frames: Keyframes<Hsla>) -> Self {
        let frames = Keyframes {
            frames: frames
                .frames
                .into_iter()
                .map(|(time, tint)| (time, Oklab::from(tint)))
                .collect(),
            ease: frames.ease,
        };
        self.keyframes(frames, |tint| Look::Tint(tint.into()))
    }
}

impl<C: Chain> KeyframesExt for C {}

/// How a repeating keyframe animation runs its odd iterations (Framer's `repeatType`). To extend: a variant and
/// its row in `KeyframesDriver::value_at`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RepeatType {
    /// Every iteration from the start (`"loop"`, CSS `animation-direction: normal`).
    #[default]
    Loop,
    /// Odd iterations run backwards in time, easing included (`"reverse"`, CSS `alternate`).
    Reverse,
    /// Odd iterations play the values in reverse order with the same times and easing (`"mirror"`).
    Mirror,
}

/// How many times a keyframe animation plays (CSS `animation-iteration-count`; Framer's `repeat: n` is `Count(n + 1)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Iterations {
    /// This many plays; zero rests at the first value.
    Count(u32),
    /// Forever (`infinite`, Framer's `repeat: Infinity`).
    Infinite,
}

/// Drives a [`Motion`](parallax::motion::Motion) through keyframes (Framer's `animate(x, [0, 100, 50], { duration,
/// times, ease, repeat, repeatType })`): `motion.drive(KeyframesDriver::new(frames, ms(800))?.repeat(RepeatType::Mirror,
/// Iterations::Infinite))`. Reduced motion jumps to where the last iteration ends.
pub struct KeyframesDriver<T> {
    forward: TweenSequence<T>,
    mirrored: TweenSequence<T>,
    duration: Duration,
    repeat: RepeatType,
    iterations: Iterations,
}

impl<T: MotionValue> KeyframesDriver<T> {
    /// Plays `frames` once over `duration`; fails on no frames.
    pub fn new(frames: Keyframes<T>, duration: Duration) -> Result<Self, Error> {
        Ok(KeyframesDriver {
            forward: frames.sequence()?,
            mirrored: frames.mirrored().sequence()?,
            duration,
            repeat: RepeatType::Loop,
            iterations: Iterations::Count(1),
        })
    }

    /// Plays `iterations` times, odd ones as `repeat` says.
    pub fn repeat(mut self, repeat: RepeatType, iterations: Iterations) -> Self {
        self.repeat = repeat;
        self.iterations = iterations;
        self
    }

    /// Where the animation rests once it ends (or at once, under reduced motion): the end of the last iteration;
    /// an endless one rests at the end of its first.
    fn rest(&self) -> (u32, f32) {
        match self.iterations {
            Iterations::Count(0) => (0, 0.0),
            Iterations::Count(plays) => (plays - 1, 1.0),
            Iterations::Infinite => (0, 1.0),
        }
    }

    /// Which iteration and how far into it, `seconds` after the start, and whether the animation has ended.
    fn position(&self, seconds: f64) -> (u32, f32, bool) {
        let length = self.duration.as_secs_f64();
        let ended = match self.iterations {
            Iterations::Count(plays) => seconds >= length * f64::from(plays),
            Iterations::Infinite => false,
        };
        if length <= 0.0 || ended {
            let (iteration, t) = self.rest();
            return (iteration, t, true);
        }
        let runs = (seconds.max(0.0) / length).floor();
        (
            runs.min(f64::from(u32::MAX)) as u32,
            (seconds / length - runs) as f32,
            false,
        )
    }

    fn value_at(&self, iteration: u32, t: f32) -> T {
        let t = t.clamp(0.0, 1.0);
        match (iteration % 2 == 1, self.repeat) {
            (false, _) | (true, RepeatType::Loop) => self.forward.evaluate(t),
            (true, RepeatType::Reverse) => self.forward.evaluate(1.0 - t),
            (true, RepeatType::Mirror) => self.mirrored.evaluate(t),
        }
    }
}

impl<T: MotionValue> Driver<T> for KeyframesDriver<T> {
    fn frame(&mut self, elapsed: Duration) -> Frame<T> {
        let seconds = elapsed.as_secs_f64();
        let velocity = central_difference(
            |at| {
                let (iteration, t, _) = self.position(at);
                self.value_at(iteration, t)
            },
            seconds,
        );
        let (iteration, t, done) = self.position(seconds);
        Frame {
            value: self.value_at(iteration, t),
            velocity,
            done,
        }
    }

    fn reduced(&self, _current: &T) -> T {
        let (iteration, t) = self.rest();
        self.value_at(iteration, t)
    }
}
