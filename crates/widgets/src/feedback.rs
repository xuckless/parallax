// Written for Parallax, to the owner's baseline (docs/widget-harness.md). Shared by the generic feedback widgets
// (spinner, progress, level bar, skeleton, badge, banner, toast, tooltip). Ease-out and its durations are the owner's
// Encouraged #1; the fixed-step clock is the elastic switch's.

//! What the generic feedback widgets share: one clock and state shape ([`Motion`], [`Live`]), the ease-out tween
//! ([`Eased`]) and the drawing helpers that put every edge on a whole device pixel.

use gpui::{
    App, Bounds, Context, Corners, Entity, Hsla, PathBuilder, PathStyle, Pixels, Point, ShapedLine,
    StrokeOptions, TextAlign, TextRun, Window, point, px, size,
};

pub use crate::slider::elastic::{
    Clock, Measure, Part, Rule, STEP, Side, Timed, When, elastic_font, kick_for, measure, spring_for,
};
pub(crate) use crate::slider::elastic::{dev, even, even_const, rect, rule};
pub use crate::switch::elastic::{contrast, mix};
use crate::ActiveTheme as _;

/// A feedback widget's motion: a pure model advanced to a clock time and fed timed inputs, so a harness can replay
/// recorded input at any time. Clone it to replay from a point.
pub trait Motion: Clone + 'static {
    /// What the app or the pointer can do to the widget.
    type Input: Copy + std::fmt::Debug + 'static;
    /// The clock time the model has reached, seconds.
    fn time(&self) -> f64;
    /// Sets the clock time without stepping (going live again).
    fn set_time(&mut self, t: f64);
    /// Moves the model to `t` (whole steps; the rest waits for the next call).
    fn advance_to(&mut self, t: f64);
    /// Advances to `timed.t`, then applies its input; every input retargets from the current values.
    fn apply(&mut self, timed: Timed<Self::Input>);
    /// Whether anything still moves (a frame is needed).
    fn moving(&self) -> bool;
}

/// A feedback widget's state: its motion model, its clock and whether it is disabled.
pub struct Live<M: Motion> {
    /// The motion.
    pub model: M,
    /// Where time comes from.
    pub clock: Clock,
    /// Disabled: no input from the user, muted colours.
    pub disabled: bool,
    /// Every input since recording began, when recording.
    pub journal: Option<Vec<Timed<M::Input>>>,
}

impl<M: Motion> Live<M> {
    /// A state whose model `make` builds at the clock's time now.
    pub fn new(make: impl FnOnce(f64) -> M) -> Self {
        let clock = Clock::Live(web_time::Instant::now());
        Self {
            model: make(clock.now()),
            clock,
            disabled: false,
            journal: None,
        }
    }

    /// Applies `input` now: records it, advances the model, asks for a frame.
    pub fn input(&mut self, input: M::Input, cx: &mut Context<Self>) {
        let timed = Timed {
            t: self.clock.now(),
            input,
        };
        if let Some(journal) = &mut self.journal {
            journal.push(timed);
        }
        self.model.apply(timed);
        cx.notify();
    }
}

/// The model of `state` advanced to now, and whether it should be drawn disabled. Call once per paint.
pub fn frame_of<M: Motion>(state: &Entity<Live<M>>, cx: &mut App) -> (M, bool) {
    state.update(cx, |s, _| {
        let now = s.clock.now();
        s.model.advance_to(now);
        (s.model.clone(), s.disabled)
    })
}

/// Asks for the next frame while the model moves on the live clock.
pub fn keep_moving<M: Motion>(model: &M, clock: Clock, window: &mut Window) {
    if model.moving() && matches!(clock, Clock::Live(_)) {
        window.request_animation_frame();
    }
}

/// Runs `f` for every whole step from `time` up to `t`, moving `time` with it.
pub fn steps(time: &mut f64, t: f64, mut f: impl FnMut(f32)) {
    while *time + STEP <= t + 1e-9 {
        f(STEP as f32);
        *time += STEP;
    }
}

/// Ease-out: fast at first, settling softly (Penner's easeOutCubic; the owner's Encouraged #1, no overshoot).
pub fn ease_out(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    1. - (1. - x).powi(3)
}

/// A value moving from `from` to `to` over `dur` seconds from `t0`, eased out. A new target starts from the value
/// on screen (nothing jumps).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eased {
    /// Value at `t0`.
    pub from: f32,
    /// Value at the end.
    pub to: f32,
    /// Start, seconds.
    pub t0: f64,
    /// Length, seconds (0 = already there).
    pub dur: f64,
}

impl Eased {
    /// At rest at `v`.
    pub const fn rest(v: f32) -> Self {
        Self {
            from: v,
            to: v,
            t0: 0.,
            dur: 0.,
        }
    }

    /// The value at `t`.
    pub fn at(&self, t: f64) -> f32 {
        if self.dur <= 0. || t >= self.t0 + self.dur {
            return self.to;
        }
        self.from + (self.to - self.from) * ease_out(((t - self.t0) / self.dur) as f32)
    }

    /// Whether it has arrived at `t`.
    pub fn done(&self, t: f64) -> bool {
        self.dur <= 0. || t >= self.t0 + self.dur
    }

    /// Heads for `to` over `dur` from the value at `t`.
    pub fn retarget(&mut self, t: f64, to: f32, dur: f64) {
        *self = Self {
            from: self.at(t),
            to,
            t0: t,
            dur,
        };
    }
}

/// The exit's length for an enter of `dur`: 20% shorter (the owner's Encouraged #1: exits about 20% faster).
pub const EXIT_RATIO: f64 = 0.8;

/// Logical bounds of a part measured in device px.
pub fn logical(b: &Bounds<f32>, s: f32) -> Bounds<Pixels> {
    Bounds::new(
        point(px(b.origin.x / s), px(b.origin.y / s)),
        size(px(b.size.width / s), px(b.size.height / s)),
    )
}

/// Fills a part with `color`, its corners `radius` device px.
pub fn fill_part(window: &mut Window, b: &Bounds<f32>, s: f32, radius: f32, color: Hsla) {
    window.paint_quad(
        gpui::fill(logical(b, s), color).corner_radii(Corners::all(px(radius.max(0.) / s))),
    );
}

/// A round dot of `r` device px at `at` (device px).
pub fn dot(window: &mut Window, at: Point<f32>, r: f32, s: f32, color: Hsla) {
    if r > 0.01 {
        let b = Bounds::new(
            point(at.x - r, at.y - r),
            size(2. * r, 2. * r),
        );
        fill_part(window, &b, s, r, color);
    }
}

/// Strokes the polyline `pts` (device px) `width` device px wide, round caps and joins.
pub fn polyline(window: &mut Window, pts: &[Point<f32>], s: f32, width: f32, color: Hsla) {
    let at = |p: &Point<f32>| point(px(p.x / s), px(p.y / s));
    let mut path = PathBuilder::stroke(px(width / s)).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width / s,
        line_cap: gpui::LineCap::Round,
        line_join: gpui::LineJoin::Round,
        ..Default::default()
    }));
    for (i, p) in pts.iter().enumerate() {
        match i {
            0 => path.move_to(at(p)),
            _ => path.line_to(at(p)),
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// `text` shaped at `size` px in the theme's font with tabular digits (owner's Avoid #17), in `color`.
pub fn shape(window: &mut Window, cx: &App, text: &str, size: f32, color: Hsla) -> ShapedLine {
    let run = TextRun {
        len: text.len(),
        font: elastic_font(window, cx),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text.to_string().into(), px(size), &[run], None)
}

/// Paints a shaped line with its box at `origin` (device px) and `height` device px tall.
pub fn paint_line(
    window: &mut Window,
    cx: &mut App,
    line: &ShapedLine,
    origin: Point<f32>,
    height: f32,
    s: f32,
) {
    let at = point(px(origin.x / s), px(origin.y / s));
    if let Err(error) = line.paint(at, px(height / s), TextAlign::Left, None, window, cx) {
        log::warn!("feedback text: {error}");
    }
}

/// Text on `fill`: the higher-contrast of the theme's background and foreground (WCAG 1.4.3).
pub fn ink_on(cx: &App, fill: Hsla) -> Hsla {
    let c = cx.theme().colors;
    if contrast(c.background, fill) >= contrast(c.foreground, fill) {
        c.background
    } else {
        c.foreground
    }
}

/// The first of `candidates`, quietest first, with at least `min` contrast on `on`; else the last. To extend, add a
/// role to the list.
pub fn first_with_contrast(candidates: &[Hsla], on: Hsla, min: f32) -> Hsla {
    candidates
        .iter()
        .copied()
        .find(|c| contrast(*c, on) >= min)
        .or(candidates.last().copied())
        .unwrap_or(on)
}

/// The grid's base numbers every feedback widget derives from (the switch's and slider's: u = 2, T = 44, φ, √2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    /// Grid unit, px: even, so half of any multiple lands on a whole pixel at 1x.
    pub u: f32,
    /// Minimum touch target, px (Fitts; Apple HIG 44 pt, WCAG 2.5.8 24 px minimum).
    pub target: f32,
    /// The golden ratio.
    pub phi: f32,
    /// Line-height ratio for one line of text (√2, inside the 1.3–1.5 UI band).
    pub line: f32,
    /// Least contrast of non-text parts (WCAG 1.4.11).
    pub contrast: f32,
    /// Least contrast of text (WCAG 1.4.3).
    pub text_contrast: f32,
    /// The moderate duration, s (Material medium 300 ms).
    pub medium: f32,
}

impl Grid {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        u: 2.,
        target: 44.,
        phi: std::f32::consts::GOLDEN_RATIO,
        line: std::f32::consts::SQRT_2,
        contrast: 3.,
        text_contrast: 4.5,
        medium: 0.3,
    };
}

impl Default for Grid {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The rect `b` as the harness-visible union of parts named `names` (device px), if any is drawn.
pub fn union(parts: &[Part], names: &[&str]) -> Option<Bounds<f32>> {
    let mut found = parts
        .iter()
        .filter(|p| names.contains(&p.name) && p.opacity > 0.)
        .map(|p| p.bounds);
    let first = found.next()?;
    Some(found.fold(first, |a, b| {
        let (l, t) = (a.origin.x.min(b.origin.x), a.origin.y.min(b.origin.y));
        let r = (a.origin.x + a.size.width).max(b.origin.x + b.size.width);
        let bt = (a.origin.y + a.size.height).max(b.origin.y + b.size.height);
        Bounds::new(point(l, t), size(r - l, bt - t))
    }))
}
