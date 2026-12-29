// Written for Parallax, to the owner's baseline (docs/widget-harness.md). Shared by the generic feedback widgets
// (spinner, progress, level bar, skeleton, badge, banner, toast, tooltip). Ease-out and its durations are the owner's
// Encouraged #1; the fixed-step clock is the elastic switch's.

//! What the generic feedback widgets share: one clock and state shape ([`Motion`], [`Live`]), the ease-out tween
//! ([`Eased`]) and the drawing helpers that put every edge on a whole device pixel.

use gpui::{
    App, Bounds, Context, Corners, Entity, Hsla, PathBuilder, PathStyle, Pixels, Point, ShapedLine,
    StrokeOptions, TextAlign, TextRun, Window, point, px, size,
};

use crate::ActiveTheme as _;
use crate::RadiusTokens;
use crate::TouchHold;
use crate::icons::feedback::status_icon;
pub use crate::slider::elastic::{
    Clock, Measure, Part, Rule, STEP, Side, Timed, When, elastic_font, kick_for, measure,
    spring_for,
};
pub(crate) use crate::slider::elastic::{dev, even, even_const, rect, rule};
pub use crate::switch::elastic::{contrast, mix};
use crate::theme_feedback::Status;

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
    /// Whether it only waits (a tooltip's delay): reduced motion ends a motion at once, never a wait.
    fn waiting(&self) -> bool {
        false
    }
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
    /// A finger's drag, for a widget that follows one (the toast's swipe).
    pub(crate) touch: TouchHold,
}

impl<M: Motion> Live<M> {
    /// A state whose model `make` builds at the clock's time now.
    pub fn new(make: impl FnOnce(f64) -> M) -> Self {
        Self {
            model: make(0.),
            clock: Clock::Live(web_time::Instant::now()),
            disabled: false,
            journal: None,
            touch: TouchHold::IDLE,
        }
    }

    /// The clock's time now. The state is made without the app at hand, so where the animations' clock was slowed
    /// before, its start is still ahead of that clock: it starts here instead.
    fn time(&mut self, cx: &App) -> f64 {
        if let Clock::Live(start) = &mut self.clock {
            *start = (*start).min(parallax_motion::animation_now(cx));
        }
        self.clock.now(cx)
    }

    /// Brings the model to the clock; what moves lands at once with reduced motion.
    pub(crate) fn advance(&mut self, cx: &App) {
        // Sets the clock's start straight first.
        self.time(cx);
        crate::slider::elastic::advance(
            &mut self.clock,
            &mut self.model,
            cx,
            |m, t| m.advance_to(t),
            |m| m.moving() && !m.waiting(),
        );
    }

    /// Applies `input` now: records it, advances the model, asks for a frame.
    pub fn input(&mut self, input: M::Input, cx: &mut Context<Self>) {
        let timed = Timed {
            t: self.time(cx),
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
    state.update(cx, |s, cx| {
        s.advance(cx);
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

/// A value that eases to a target as a critically damped spring (ζ = 1: ease-out with no overshoot, the owner's
/// Encouraged #1). `dur` is its settle time (2%): ω = 5.83 / dur, as [`spring_for`]. A new target starts from the value
/// *and the speed* on screen, so an interruption carries its velocity (Ultra Reactivate). Closed form, so any time can
/// be asked for without stepping.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eased {
    /// Value at `t0`.
    pub from: f32,
    /// Velocity at `t0`, per second.
    pub v: f32,
    /// The target.
    pub to: f32,
    /// Start, seconds; before it the value holds at `from`.
    pub t0: f64,
    /// Settle time, seconds (0 = already there).
    pub dur: f64,
}

impl Eased {
    /// At rest at `v`.
    pub const fn rest(v: f32) -> Self {
        Self {
            from: v,
            v: 0.,
            to: v,
            t0: 0.,
            dur: 0.,
        }
    }

    /// The (value, speed) at `t`; exactly (target, 0) once both are within a thousandth.
    pub fn state(&self, t: f64) -> (f32, f32) {
        if self.dur <= 0. {
            return (self.to, 0.);
        }
        let w = 5.83 / self.dur as f32;
        let tau = (t - self.t0).max(0.) as f32;
        let a = self.from - self.to;
        let b = self.v + w * a;
        let e = (-w * tau).exp();
        let x = self.to + (a + b * tau) * e;
        let vel = (b - w * (a + b * tau)) * e;
        if (x - self.to).abs() < 1e-3 && vel.abs() < 1e-2 {
            (self.to, 0.)
        } else {
            (x, vel)
        }
    }

    /// The value at `t`.
    pub fn at(&self, t: f64) -> f32 {
        self.state(t).0
    }

    /// The value at `t` held to 0..=1 (a fraction cannot overshoot when a reversal carries speed).
    pub fn frac(&self, t: f64) -> f32 {
        self.at(t).clamp(0., 1.)
    }

    /// Whether it has arrived at `t`.
    pub fn done(&self, t: f64) -> bool {
        let (x, v) = self.state(t);
        x == self.to && v == 0.
    }

    /// Heads for `to` with settle time `dur` from the value and speed at `t`.
    pub fn retarget(&mut self, t: f64, to: f32, dur: f64) {
        let (from, v) = self.state(t);
        *self = Self {
            from,
            v,
            to,
            t0: t,
            dur,
        };
    }

    /// Holds still until `t0`, then starts (an Overlap lag).
    pub fn delay_until(&mut self, t0: f64) {
        self.t0 = t0;
        self.v = 0.;
    }
}

/// Every measured row loosened to `tol` px (whole-pixel rows ±0.5 px, text ±0.5: the slider's `Rule::tol` convention).
pub fn tol_half(rows: Vec<Rule>) -> Vec<Rule> {
    rows.into_iter()
        .map(|r| {
            if r.measure == Measure::None {
                r
            } else {
                r.tol(0.5)
            }
        })
        .collect()
}

/// `color` moved toward the page (darker on a light surface, lighter on a dark one) in its own hue until it has
/// `min` contrast on `on`: a yellow warning stays yellow-family and meets WCAG 1.4.11.
pub fn on_surface(color: Hsla, on: Hsla, min: f32) -> Hsla {
    let step = if on.l > 0.5 { -0.02 } else { 0.02 };
    let mut c = color;
    for _ in 0..50 {
        if contrast(c, on) >= min {
            break;
        }
        c.l = (c.l + step).clamp(0., 1.);
    }
    c
}

/// The cap height of the theme's font at `size` px, logical px.
pub fn cap_height(window: &Window, cx: &App, size: f32) -> f32 {
    let font = elastic_font(window, cx);
    let id = window.text_system().resolve_font(&font);
    f32::from(window.text_system().cap_height(id, px(size)))
}

/// The cap box of text centred on `cy` (device px): (top, height). The baseline lands on a whole pixel half a cap below
/// the centre line (optical centring, as the Button).
pub fn cap_box(cy: f32, cap: f32, s: f32) -> (f32, f32) {
    let h = (cap * s).round();
    let baseline = (cy + cap * s / 2.).round();
    (baseline - h, h)
}

/// Paints `line` with its baseline on the bottom of `cap` box `b` (device px).
pub fn paint_cap(window: &mut Window, cx: &mut App, line: &ShapedLine, b: &Bounds<f32>, s: f32) {
    let origin = point(
        px(b.origin.x / s),
        px((b.origin.y + b.size.height) / s) - line.ascent,
    );
    if let Err(error) = line.paint(
        origin,
        line.ascent + line.descent,
        TextAlign::Left,
        None,
        window,
        cx,
    ) {
        log::warn!("feedback text: {error}");
    }
}

/// Strokes the theme's icon `name` into the square `b` (device px) in `color`.
pub fn paint_named(
    window: &mut Window,
    cx: &App,
    name: &str,
    b: &Bounds<f32>,
    s: f32,
    color: Hsla,
) {
    let theme = &cx.theme().parts.icons;
    let Some(paths) = theme.set.get(name) else {
        log::warn!("feedback icon: no icon named `{name}`");
        return;
    };
    let style = parallax_icons::IconStyle {
        size: px(b.size.width / s),
        ..theme.style
    };
    parallax_icons::paint_paths(paths, logical(b, s), &style, color, window);
}

/// The status icon `was` on its way to `now`, `t` of it, in the slot [`paint_named`] fills.
pub(crate) fn paint_status_change(
    window: &mut Window,
    cx: &App,
    (was, now, t): (Status, Status, f32),
    b: &Bounds<f32>,
    s: f32,
    color: Hsla,
) {
    let style = parallax_icons::IconStyle {
        size: px(b.size.width / s),
        ..cx.theme().parts.icons.style
    };
    let (was, now) = (status_icon(was), status_icon(now));
    parallax_icons::paint_morph(was, now, t, logical(b, s), &style, color, window, cx);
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
    fill_box(window, &RadiusTokens::CIRCULAR, b, s, radius, color);
}

/// [`fill_part`] with the corners of the theme's set.
pub(crate) fn fill_box(
    window: &mut Window,
    set: &RadiusTokens,
    b: &Bounds<f32>,
    s: f32,
    radius: f32,
    color: Hsla,
) {
    window.paint_quad(set.shaped(
        gpui::fill(logical(b, s), color).corner_radii(Corners::all(px(radius.max(0.) / s))),
    ));
}

/// A round dot of `r` device px at `at` (device px).
pub fn dot(window: &mut Window, at: Point<f32>, r: f32, s: f32, color: Hsla) {
    if r > 0.01 {
        let b = Bounds::new(point(at.x - r, at.y - r), size(2. * r, 2. * r));
        fill_part(window, &b, s, r, color);
    }
}

/// Strokes the polyline `pts` (device px) `width` device px wide, round caps and joins.
pub fn polyline(window: &mut Window, pts: &[Point<f32>], s: f32, width: f32, color: Hsla) {
    let at = |p: &Point<f32>| point(px(p.x / s), px(p.y / s));
    let mut path =
        PathBuilder::stroke(px(width / s)).with_style(PathStyle::Stroke(StrokeOptions {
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
    crate::surface::ink_on(&cx.theme().colors, fill)
}

/// The quiet track behind a feedback widget's primary fill (a switch's off track, a progress bar's groove): the
/// first role, quietest first, with `min` contrast on `on`. A role equal to the primary is skipped, so a look whose
/// focus ring is its accent never draws "off" in the "on" colour. To extend, add a role to the list.
pub(crate) fn quiet_track(c: &crate::theme_tokens::ColorTokens, on: Hsla, min: f32) -> Hsla {
    [c.secondary, c.input, c.ring, c.muted_foreground]
        .into_iter()
        .filter(|role| *role != c.primary)
        .find(|role| contrast(*role, on) >= min)
        .unwrap_or(c.muted_foreground)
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
