// Ported from the owner's design: overlays.tsx / overlays.css / touch-swap.tsx / alive-overlap.ts (surfaces enter from
// their trigger in 200 ms ease-out and leave 20% faster, rows arrive 30 ms apart after a 40 ms beat, a dialog rises in
// 300 ms and leaves in 210 ms, one indicator travels between tabs with its leading edge first (260 ms) and its
// trailing edge 60 ms behind (300 ms), state layers overlap instead of swapping). Changed ("calmer"): no overshoot
// anywhere (the owner's `--ur-spring` is not used), shorter travel offsets, concentric radii derived from one
// grid unit. Added: a pure model on a fixed-step clock (sub-frame replay), every edge on a whole device pixel, one
// geometry table per widget, icons as stroke paths drawn in code that morph on one skeleton.

//! The generic overlay widgets (popover, menu, dialog, tabs, tab bar, app bar, bottom app bar, navigation drawer,
//! floating toolbar): one motion vocabulary ([`Tween`], [`Presence`], [`Travel`]), one drawn-piece type ([`Piece`]),
//! one model enum ([`OverlayModel`]) and one element ([`ElasticOverlay`]). Each widget's own file holds its metrics,
//! tuning, geometry table and model; this file holds what they share.

use std::{cell::Cell, fmt::Debug, rc::Rc};

use gpui::{
    App, AppContext as _, Bounds, Context, Entity, EventEmitter, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels, Point, RenderOnce, Role, ScrollEvent,
    SharedString, StatefulInteractiveElement as _, Styled as _, TextAlign, TextRun, Window, canvas,
    deferred, div, note_vertical_scroll_room, point, prelude::FluentBuilder as _, px, size,
};
use parallax_motion::touch_physics::{SpringState, band, spring_step};

use crate::ActiveTheme as _;
use crate::actions::Confirm;
use crate::adaptive::{OverlayPresentation, OverlaySurface, open_sheet, present_native_choice};
use crate::dialog::DialogId;
use crate::fluid::Ruler;
use crate::positioner::below;
use crate::select::elastic::{ListTarget, Row, SheetList, Shown, key_input};
use crate::select_list::{ListInput, resolve};
use crate::sizing::step;
pub use crate::slider::elastic::{
    Clock, Measure, Part, Rule, STEP, Side, Timed, When, elastic_font, spring_for,
};
use crate::slider::elastic::{dev, even, even_const, rect, rule};
use crate::switch::elastic::{contrast, mix};
use crate::text_scale::AtTextScale as _;

// ───────────────────────────── the base numbers ─────────────────────────────

/// The numbers every overlay derives from. Change one, call the widget's `derive`, and every size and time hanging
/// off it follows. Shared by all nine widgets so one grid and one clock rule them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlayBase {
    /// Grid unit, px: even, so half of any multiple lands on a whole pixel at 1x.
    pub u: f32,
    /// Minimum touch target, px (Fitts; Apple HIG 44 pt, WCAG 2.5.8 24 px minimum).
    pub target: f32,
    /// The golden ratio.
    pub phi: f32,
    /// Line-height ratio (√2, inside the 1.3–1.5 UI band).
    pub line: f32,
    /// Body font size, px (the owner's 14).
    pub font: f32,
    /// A floating surface enters in this long, s (the owner's `.ur-o-surface` 200 ms).
    pub surface_in: f32,
    /// ...and leaves in this fraction of that (the owner's 160 ms: Encouraged #1, about 20% faster).
    pub surface_out: f32,
    /// A sheet (dialog, drawer) enters in this long, s (the owner's dialog 300 ms).
    pub sheet_in: f32,
    /// ...and leaves in this fraction of that (the owner's 210 ms).
    pub sheet_out: f32,
    /// A detail (row, text) settles in this long after its body starts, s (the owner's 240 ms).
    pub detail_in: f32,
    /// ...and leaves in this long, s (the owner's 120 ms).
    pub detail_out: f32,
    /// The first detail starts this long after the body, s (the owner's 40 ms beat).
    pub detail_delay: f32,
    /// Each next detail starts this much later, s (the owner's 30 ms).
    pub stagger: f32,
    /// A travelling indicator's leading edge takes this long, s (the owner's 260 ms).
    pub lead: f32,
    /// ...its trailing edge this long, s (the owner's 300 ms)...
    pub trail: f32,
    /// ...starting this much later, s (the owner's 60 ms).
    pub trail_gap: f32,
    /// A highlight fades in or out in this long, s (the owner's hover 150 ms).
    pub fade: f32,
    /// Least contrast for text (WCAG 1.4.3).
    pub contrast_text: f32,
    /// Least contrast for UI parts (WCAG 1.4.11).
    pub contrast_ui: f32,
}

impl OverlayBase {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        u: 2.,
        target: 44.,
        phi: std::f32::consts::GOLDEN_RATIO,
        line: std::f32::consts::SQRT_2,
        font: 14.,
        surface_in: 0.2,
        surface_out: 0.8,
        sheet_in: 0.3,
        sheet_out: 0.7,
        detail_in: 0.24,
        detail_out: 0.12,
        detail_delay: 0.04,
        stagger: 0.03,
        lead: 0.26,
        trail: 0.3,
        trail_gap: 0.06,
        fade: 0.15,
        contrast_text: 4.5,
        contrast_ui: 3.,
    };

    /// A text row's height: even(font · line) = 20.
    pub const fn row(&self) -> f32 {
        even_const(self.font * self.line)
    }
}

impl OverlayBase {
    /// The room on each side of a button's or a tab's words: 9u on a 44 px target = 18, the generic button's.
    pub(crate) const fn label_pad(&self) -> f32 {
        step(9., self.u, self.target)
    }
}

/// A text's width in logical px, by (text, font size).
pub(crate) type Words<'a> = &'a dyn Fn(&str, f32) -> f32;

/// The width of a box for `words` at `font`: the widest with `pad` on each side, on even px, and at least `least`.
pub(crate) fn hold<'a>(
    words: impl IntoIterator<Item = &'a SharedString>,
    font: f32,
    pad: f32,
    least: f32,
    measure: Words,
) -> f32 {
    let widest = words
        .into_iter()
        .map(|t| measure(t, font))
        .fold(0f32, f32::max);
    least.max(2. * (widest / 2. + pad).ceil())
}

impl Default for OverlayBase {
    fn default() -> Self {
        Self::DEFAULT
    }
}

// ───────────────────────────── motion: tweens ─────────────────────────────

/// A CSS timing curve of the owner's design, as its cubic-bezier control points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    /// `--ur-ease` cubic-bezier(.22, 1, .36, 1): an ease-out for entrances.
    Ease,
    /// `--ur-io` cubic-bezier(.65, 0, .35, 1): both ends soft, for travel.
    Io,
    /// CSS `ease-in`: for exits.
    In,
}

/// Curve → control points. Add a row for another curve.
const CURVES: [(Curve, [f32; 4]); 3] = [
    (Curve::Ease, [0.22, 1., 0.36, 1.]),
    (Curve::Io, [0.65, 0., 0.35, 1.]),
    (Curve::In, [0.42, 0., 1., 1.]),
];

impl Curve {
    /// The curve's eased progress for linear progress `x` in 0..=1 (bisection on the bezier's x, as CSS does).
    pub fn at(self, x: f32) -> f32 {
        let [x1, y1, x2, y2] = CURVES
            .iter()
            .find(|(c, _)| *c == self)
            .map_or([0., 0., 1., 1.], |(_, p)| *p);
        let bez = |a: f32, b: f32, t: f32| {
            let s = 1. - t;
            3. * s * s * t * a + 3. * s * t * t * b + t * t * t
        };
        let (mut lo, mut hi) = (0f32, 1f32);
        for _ in 0..24 {
            let mid = (lo + hi) / 2.;
            if bez(x1, x2, mid) < x {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        bez(y1, y2, (lo + hi) / 2.)
    }
}

/// A value on its way from `from` to `to` over `dur` s after `delay` s, from time `t0`. A pure function of the clock,
/// so any time can be replayed; retargeting starts from the value on screen, so nothing ever jumps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tween {
    /// Where it started.
    pub from: f32,
    /// Where it is going.
    pub to: f32,
    /// When it started, s.
    pub t0: f64,
    /// Wait before it moves, s.
    pub delay: f32,
    /// Time it takes, s.
    pub dur: f32,
    /// Its curve.
    pub curve: Curve,
}

impl Tween {
    /// At rest at `v`.
    pub const fn rest(v: f32) -> Self {
        Self {
            from: v,
            to: v,
            t0: 0.,
            delay: 0.,
            dur: 0.,
            curve: Curve::Ease,
        }
    }

    /// The value at `now`.
    pub fn at(&self, now: f64) -> f32 {
        let k = ((now - self.t0) as f32 - self.delay) / self.dur.max(1e-6);
        if k >= 1. {
            self.to
        } else if k <= 0. {
            self.from
        } else {
            self.from + (self.to - self.from) * self.curve.at(k)
        }
    }

    /// Whether it has arrived.
    pub fn done(&self, now: f64) -> bool {
        now - self.t0 >= f64::from(self.delay + self.dur) - 1e-9
    }

    /// Heads for `to` from where it is now. A target it already has is left alone (no restart).
    pub fn go(&mut self, now: f64, to: f32, delay: f32, dur: f32, curve: Curve) {
        if to != self.to {
            *self = Self {
                from: self.at(now),
                to,
                t0: now,
                delay,
                dur,
                curve,
            };
        }
    }
}

/// Linear interpolation.
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The parts only the harness's page has: the tabs' picture and copy line.
const DEMO: [&str; 2] = ["art", "copy"];

/// The parts of a popover or a menu that are not on its surface.
const AROUND: [&str; 7] = [
    "screen",
    "panel",
    "anchor",
    "anchor-label",
    "anchor-chevron",
    "ring",
    "hint",
];

/// Most details a presence staggers.
pub const MAX_ROWS: usize = 8;

/// A surface that comes and goes: its body, and its details arriving a beat later, one stagger apart (Overlap).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Presence {
    /// Whether it is open (or on its way there).
    pub open: bool,
    /// The body's progress, 0 closed to 1 open.
    pub body: Tween,
    /// Each detail's progress.
    pub rows: [Tween; MAX_ROWS],
}

/// How a [`Presence`] moves: derived from the base (`PresenceTuning::derive`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresenceTuning {
    /// Body enter time, s.
    pub enter: f32,
    /// Body exit time, s.
    pub exit: f32,
    /// Detail enter time, s.
    pub detail_in: f32,
    /// Detail exit time, s.
    pub detail_out: f32,
    /// First detail's delay, s.
    pub delay: f32,
    /// Stagger between details, s.
    pub stagger: f32,
}

impl PresenceTuning {
    /// A floating surface (popover, menu, toolbar, bars): the surface times.
    pub const fn surface(b: &OverlayBase) -> Self {
        Self {
            enter: b.surface_in,
            exit: b.surface_in * b.surface_out,
            detail_in: b.detail_in,
            detail_out: b.detail_out,
            delay: b.detail_delay,
            stagger: b.stagger,
        }
    }

    /// A sheet (dialog, drawer): the sheet times, details 60 ms apart (the owner's dialog children).
    pub const fn sheet(b: &OverlayBase) -> Self {
        Self {
            enter: b.sheet_in,
            exit: b.sheet_in * b.sheet_out,
            detail_in: b.detail_in,
            detail_out: b.detail_out,
            delay: 0.,
            stagger: 2. * b.stagger,
        }
    }
}

impl Presence {
    /// At rest, open or closed.
    pub const fn new(open: bool) -> Self {
        let v = if open { 1. } else { 0. };
        Self {
            open,
            body: Tween::rest(v),
            rows: [Tween::rest(v); MAX_ROWS],
        }
    }

    /// Opens or closes from wherever it is: enters ease-out, leaves on the same curve and faster, so it answers at once.
    /// Details leave first and together, and arrive one stagger apart.
    pub fn set(&mut self, now: f64, open: bool, t: &PresenceTuning) {
        self.open = open;
        let (to, dur, curve) = if open {
            (1., t.enter, Curve::Ease)
        } else {
            (0., t.exit, Curve::Ease)
        };
        self.body.go(now, to, 0., dur, curve);
        for (i, row) in self.rows.iter_mut().enumerate() {
            if open {
                row.go(
                    now,
                    1.,
                    t.delay + i as f32 * t.stagger,
                    t.detail_in,
                    Curve::Ease,
                );
            } else {
                row.go(now, 0., 0., t.detail_out, Curve::Ease);
            }
        }
    }

    /// The body's progress at `now`, 0..=1.
    pub fn e(&self, now: f64) -> f32 {
        self.body.at(now).clamp(0., 1.)
    }

    /// Detail `i`'s progress at `now`, 0..=1.
    pub fn row(&self, i: usize, now: f64) -> f32 {
        self.rows[i.min(MAX_ROWS - 1)].at(now).clamp(0., 1.)
    }

    /// Whether anything is still on its way.
    pub fn moving(&self, now: f64) -> bool {
        !self.body.done(now) || self.rows.iter().any(|r| !r.done(now))
    }
}

/// An indicator's two edges along one axis. It travels to its next place leading edge first and trailing edge a
/// beat later, so it stretches on the way and shrinks on arrival (the owner's tab indicator; Encouraged #20).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Travel {
    /// The low edge (left or top).
    pub a: Tween,
    /// The high edge (right or bottom).
    pub b: Tween,
}

impl Travel {
    /// At rest between `a` and `b`.
    pub const fn at(a: f32, b: f32) -> Self {
        Self {
            a: Tween::rest(a),
            b: Tween::rest(b),
        }
    }

    /// Heads for `a..b`: the edge in the direction of travel leads.
    pub fn go(&mut self, now: f64, a: f32, b: f32, base: &OverlayBase) {
        let forward = b > self.b.to || a > self.a.to;
        let (lead, trail) = ((0., base.lead), (base.trail_gap, base.trail));
        let (da, db) = if forward {
            (trail, lead)
        } else {
            (lead, trail)
        };
        self.a.go(now, a, da.0, da.1, Curve::Io);
        self.b.go(now, b, db.0, db.1, Curve::Io);
    }

    /// Jumps to `a..b` (only while it is not visible).
    pub fn set(&mut self, a: f32, b: f32) {
        *self = Self::at(a, b);
    }

    /// Puts it at `to` when that is not where it rests or goes: its item's size or place changed under it.
    pub(crate) fn settle(&mut self, to: (f32, f32)) {
        if (self.a.to, self.b.to) != to {
            self.set(to.0, to.1);
        }
    }

    /// The edges at `now`.
    pub fn edges(&self, now: f64) -> (f32, f32) {
        (self.a.at(now), self.b.at(now))
    }

    /// Whether either edge is still on its way.
    pub fn moving(&self, now: f64) -> bool {
        !self.a.done(now) || !self.b.done(now)
    }
}

/// How much of `a..b` lies inside `c..d`, as a fraction of `b − a` (0..=1): the share of an indicator over a tab.
pub fn overlap(a: f32, b: f32, c: f32, d: f32) -> f32 {
    ((b.min(d) - a.max(c)).max(0.) / (b - a).max(1e-3)).clamp(0., 1.)
}

// ───────────────────────────── icons ─────────────────────────────

/// An icon of parallax-icons: one by name, or a morph between a pair of [`parallax_icons::MORPHS`] at `t`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IconSpec {
    /// The icon called this in the theme's set.
    Name(&'static str),
    /// Between two icons of a morph pair, 0 the first, 1 the second.
    Morph(&'static str, &'static str, f32),
}

// ───────────────────────────── drawn pieces ─────────────────────────────

/// What a piece answers a pointer with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// The control that opens the surface.
    Trigger,
    /// Item `i`.
    Item(usize),
    /// The scrim behind a modal.
    Scrim,
    /// The surface itself (a press on it does nothing).
    Panel,
    /// The screen edge a drawer is dragged from.
    Edge,
}

/// A theme colour role. Add a variant and its row in [`Palette::tone`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// A raised surface.
    Surface,
    /// The page behind.
    Page,
    /// The modal scrim.
    Scrim,
    /// The main action's fill, and the selected indicator.
    Primary,
    /// Text and icons on `Primary`.
    OnPrimary,
    /// A quieter control's fill.
    Secondary,
    /// Text and icons on `Secondary`.
    OnSecondary,
    /// Text on a surface.
    Text,
    /// Quiet text on a surface (contrast-checked).
    Muted,
    /// A quiet track (a segmented control's bed).
    Track,
    /// Text on `Track` (contrast-checked).
    OnTrack,
    /// A hover or keyboard highlight.
    Accent,
    /// Text on `Accent`.
    OnAccent,
    /// The focus ring.
    Ring,
    /// Text on the page behind (contrast-checked).
    PageText,
    /// Menu swatch `i`.
    Swatch(u8),
}

/// How a piece is drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    /// A filled rounded rectangle, corner radius in device px, its colour blended `.1`-wards toward a second tone.
    Fill(f32, Tone, Option<(Tone, f32)>),
    /// Text in the box's origin, font size in logical px.
    Text(SharedString, f32, Tone, Option<(Tone, f32)>),
    /// An icon of parallax-icons in the box.
    Icon(IconSpec, Tone, Option<(Tone, f32)>),
    /// Nothing is drawn: a hit area only (a press target never paints over what is under it).
    Area,
    /// A focus ring: corner radius in device px.
    Ring(f32),
}

/// How far a surface floats: the theme's shadow elevation (depth from shadow, never a border; owner's Avoid #8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lift {
    /// Flat on its ground.
    Flat,
    /// `theme.shadow.sm`: slightly raised.
    Sm,
    /// `theme.shadow.md`: floating (menus, popovers, bars' action buttons).
    Md,
    /// `theme.shadow.lg`: above everything (dialogs, drawers).
    Lg,
}

/// A drawn part: its measured bounds (device px), how it looks and what a press on it means.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// Name, bounds and opacity, for the harness's rules.
    pub part: Part,
    /// How it is drawn.
    pub look: Look,
    /// What a press on it means.
    pub hit: Option<Hit>,
    /// The shadow it casts.
    pub lift: Lift,
}

impl Piece {
    fn new(name: &'static str, bounds: Bounds<f32>, opacity: f32, look: Look) -> Self {
        Self {
            part: Part {
                name,
                bounds,
                opacity,
            },
            look,
            hit: None,
            lift: Lift::Flat,
        }
    }

    /// A filled rounded rectangle.
    pub fn fill(name: &'static str, b: Bounds<f32>, radius: f32, tone: Tone, opacity: f32) -> Self {
        Self::new(name, b, opacity, Look::Fill(radius, tone, None))
    }

    /// A line of text.
    pub fn text(
        name: &'static str,
        b: Bounds<f32>,
        text: &SharedString,
        size: f32,
        tone: Tone,
        opacity: f32,
    ) -> Self {
        Self::new(name, b, opacity, Look::Text(text.clone(), size, tone, None))
    }

    /// An icon in a square box.
    pub fn icon(
        name: &'static str,
        b: Bounds<f32>,
        spec: IconSpec,
        tone: Tone,
        opacity: f32,
    ) -> Self {
        Self::new(name, b, opacity, Look::Icon(spec, tone, None))
    }

    /// A press target that paints nothing.
    pub fn area(name: &'static str, b: Bounds<f32>, opacity: f32) -> Self {
        Self::new(name, b, opacity, Look::Area)
    }

    /// A focus ring around `b`.
    pub fn ring(b: Bounds<f32>, radius: f32, on: bool) -> Self {
        Self::new("ring", b, f32::from(u8::from(on)), Look::Ring(radius))
    }

    /// The hover fill on the item at `b` that the keyboard is on, over `ground`: what marks it in a theme without a
    /// focus ring.
    pub(crate) fn key(b: Bounds<f32>, radius: f32, ground: Tone, on: bool) -> Self {
        Self::fill("key", b, radius, ground, f32::from(u8::from(on)))
            .blend(Tone::Primary, HOVER_MIX)
    }

    /// Answers a press with `hit`.
    pub fn hit(mut self, hit: Hit) -> Self {
        self.hit = Some(hit);
        self
    }

    /// Casts the shadow of elevation `lift`.
    pub fn lift(mut self, lift: Lift) -> Self {
        self.lift = lift;
        self
    }

    /// Blends the colour toward `to` by `t`.
    pub fn blend(mut self, to: Tone, t: f32) -> Self {
        match &mut self.look {
            Look::Fill(_, _, m) | Look::Text(_, _, _, m) | Look::Icon(_, _, m) => {
                *m = Some((to, t));
            }
            Look::Ring(_) | Look::Area => {}
        }
        self
    }
}

/// How far a hover box mixes its ground toward primary (solid colour).
pub(crate) const HOVER_MIX: f32 = 0.14;

/// Height of the band under a widget that holds its hint line, logical px: 8 gap, a 16 line, 8.
pub const HINT_BAND: f32 = 32.;

/// What a widget shows: its text. Defaults per widget (`Content::demo`); counts must match the metrics' items.
#[derive(Clone, Debug, PartialEq)]
pub struct Content {
    /// A title.
    pub title: SharedString,
    /// Body lines.
    pub lines: Vec<SharedString>,
    /// Item labels (menu rows, tabs, drawer rows, ...).
    pub items: Vec<SharedString>,
    /// The trigger's or action's label.
    pub action: SharedString,
}

/// Everything [`Motion::parts`] needs besides the model: where the widget is and how text measures.
pub struct Frame<'a> {
    /// The widget's top-left, logical px.
    pub origin: Point<Pixels>,
    /// Device pixels per logical px.
    pub scale: f32,
    /// What it shows.
    pub content: &'a Content,
    /// Whether the widget has keyboard focus: its mark shows (`Piece::ring`, or `Piece::key` in a theme without a ring).
    pub ring: bool,
    /// Text width in logical px by (text, font size).
    pub measure: &'a dyn Fn(&str, f32) -> f32,
}

impl Frame<'_> {
    fn ox(&self) -> f32 {
        dev(f32::from(self.origin.x) * self.scale)
    }

    fn oy(&self) -> f32 {
        dev(f32::from(self.origin.y) * self.scale)
    }

    /// A box from logical `left, top, width, height` (relative to the widget), every edge on a whole device pixel.
    pub fn rect(&self, l: f32, t: f32, w: f32, h: f32) -> Bounds<f32> {
        let s = self.scale;
        let (x0, y0) = (self.ox() + dev(l * s), self.oy() + dev(t * s));
        rect(
            x0,
            y0,
            self.ox() + dev((l + w) * s) - x0,
            self.oy() + dev((t + h) * s) - y0,
        )
    }

    /// A box of even device size about the logical centre `cx, cy`: its centre is a whole pixel, so it stays
    /// centred on shapes sharing that centre line.
    pub fn about(&self, cx: f32, cy: f32, w: f32, h: f32) -> Bounds<f32> {
        let s = self.scale;
        let (w, h) = (even(w * s), even(h * s));
        rect(
            self.ox() + dev(cx * s) - w / 2.,
            self.oy() + dev(cy * s) - h / 2.,
            w,
            h,
        )
    }

    /// A text box: left edge at logical `l`, its row of height `h` centred on `cy`, as wide as the text is.
    pub fn line(&self, l: f32, cy: f32, text: &str, size: f32, h: f32) -> Bounds<f32> {
        let s = self.scale;
        let w = dev((self.measure)(text, size) * s);
        let hh = even(h * s);
        rect(
            self.ox() + dev(l * s),
            self.oy() + dev(cy * s) - hh / 2.,
            w,
            hh,
        )
    }

    /// A text box centred on logical `cx`.
    pub fn centred(&self, cx: f32, cy: f32, text: &str, size: f32, h: f32) -> Bounds<f32> {
        let w = (self.measure)(text, size);
        self.line(cx - w / 2., cy, text, size, h)
    }

    /// `v` logical px as whole device px.
    pub fn len(&self, v: f32) -> f32 {
        dev(v * self.scale)
    }
}

/// `b` grown by `by` device px on every side.
pub fn grown(b: &Bounds<f32>, by: f32) -> Bounds<f32> {
    rect(
        b.origin.x - by,
        b.origin.y - by,
        b.size.width + 2. * by,
        b.size.height + 2. * by,
    )
}

/// A surface growing out of its anchor `from` into `to` at progress `e`: every edge travels (device px).
pub fn grow(from: &Bounds<f32>, to: &Bounds<f32>, e: f32) -> Bounds<f32> {
    let edge = |a: f32, b: f32| dev(lerp(a, b, e));
    let (l, t) = (
        edge(from.origin.x, to.origin.x),
        edge(from.origin.y, to.origin.y),
    );
    let (r, bt) = (
        edge(from.origin.x + from.size.width, to.origin.x + to.size.width),
        edge(
            from.origin.y + from.size.height,
            to.origin.y + to.size.height,
        ),
    );
    rect(l, t, r - l, bt - t)
}

/// Moves `b` by `(dx, dy)` device px.
pub fn moved(b: &Bounds<f32>, dx: f32, dy: f32) -> Bounds<f32> {
    rect(
        b.origin.x + dx,
        b.origin.y + dy,
        b.size.width,
        b.size.height,
    )
}

// ───────────────────────────── inputs ─────────────────────────────

/// A key, after the widget's axis has turned arrows into next and previous.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Escape.
    Escape,
    /// Enter or Space.
    Activate,
    /// Down or right.
    Next,
    /// Up or left.
    Prev,
    /// Home.
    First,
    /// End.
    Last,
    /// Tab.
    TabNext,
    /// Shift-Tab.
    TabPrev,
}

/// One input to any overlay's model. A widget ignores what it has no use for, in an explicit arm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    /// Open or close (a tab bar ignores it; an app bar reads it as menu or back).
    Open(bool),
    /// The pointer is over item `i`, or over none.
    Hover(Option<usize>),
    /// Item `i` is chosen.
    Pick(usize),
    /// A key.
    Key(Key),
    /// The content scrolled to this offset, px.
    Scroll(f32),
    /// A finger went down at x px along the widget.
    Press(f32),
    /// The finger is at x.
    Move(f32),
    /// The finger let go.
    Release,
}

/// The widgets, in the order of the harness's picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayKind {
    /// Grows from its anchor.
    Popover,
    /// Rows stagger in; one highlight travels.
    Menu,
    /// Scrim and panel; traps focus.
    Dialog,
    /// One indicator travels and stretches between tabs.
    Tabs,
    /// A bottom tab bar with a capsule indicator.
    TabBar,
    /// A collapsing top bar.
    AppBar,
    /// A bottom bar that hides on scroll.
    BottomAppBar,
    /// Follows the finger; rubber band at the open end.
    Drawer,
    /// A floating capsule of tools.
    FloatingToolbar,
}

/// Every kind, in order.
pub const KINDS: [OverlayKind; 9] = [
    OverlayKind::Popover,
    OverlayKind::Menu,
    OverlayKind::Dialog,
    OverlayKind::Tabs,
    OverlayKind::TabBar,
    OverlayKind::AppBar,
    OverlayKind::BottomAppBar,
    OverlayKind::Drawer,
    OverlayKind::FloatingToolbar,
];

/// The arrows' axis: down and up, or right and left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Down is next.
    Vertical,
    /// Right is next.
    Horizontal,
}

/// Per kind: picker name, notes folder, arrow axis, accessible role. Add a row per kind.
const INFO: [(OverlayKind, &str, &str, Axis, Role); 9] = [
    (
        OverlayKind::Popover,
        "Popover",
        "popover",
        Axis::Vertical,
        Role::Dialog,
    ),
    (
        OverlayKind::Menu,
        "Menu",
        "menu",
        Axis::Vertical,
        Role::Menu,
    ),
    (
        OverlayKind::Dialog,
        "Dialog",
        "dialog",
        Axis::Horizontal,
        Role::Dialog,
    ),
    (
        OverlayKind::Tabs,
        "Tabs",
        "tabs",
        Axis::Horizontal,
        Role::TabList,
    ),
    (
        OverlayKind::TabBar,
        "Tab bar",
        "tab-bar",
        Axis::Horizontal,
        Role::TabList,
    ),
    (
        OverlayKind::AppBar,
        "App bar",
        "app-bar",
        Axis::Horizontal,
        Role::Toolbar,
    ),
    (
        OverlayKind::BottomAppBar,
        "Bottom bar",
        "bottom-app-bar",
        Axis::Horizontal,
        Role::Toolbar,
    ),
    (
        OverlayKind::Drawer,
        "Drawer",
        "drawer",
        Axis::Vertical,
        Role::Navigation,
    ),
    (
        OverlayKind::FloatingToolbar,
        "Toolbar",
        "floating-toolbar",
        Axis::Horizontal,
        Role::Toolbar,
    ),
];

impl OverlayKind {
    fn info(self) -> (OverlayKind, &'static str, &'static str, Axis, Role) {
        INFO.iter()
            .copied()
            .find(|row| row.0 == self)
            .unwrap_or(INFO[0])
    }

    /// The picker's name.
    pub fn name(self) -> &'static str {
        self.info().1
    }

    /// The notes folder.
    pub fn folder(self) -> &'static str {
        self.info().2
    }

    /// The widget's design size, logical px (width, height).
    pub fn frame(self) -> (f32, f32) {
        let (w, h) = self.widget_frame();
        // The hint line lives in its own band under the widget, so it can never touch the widget's content.
        match self.hint() {
            Some(_) => (w, h + HINT_BAND),
            None => (w, h),
        }
    }

    /// The hint under the page, if the kind has one (the widgets whose page is not plainly there without it).
    pub fn hint(self) -> Option<&'static str> {
        match self {
            OverlayKind::Popover => Some("Click the button"),
            OverlayKind::Menu => Some("Click the button, hover the rows"),
            OverlayKind::AppBar => Some("Scroll here"),
            OverlayKind::Dialog
            | OverlayKind::Tabs
            | OverlayKind::TabBar
            | OverlayKind::BottomAppBar
            | OverlayKind::Drawer
            | OverlayKind::FloatingToolbar => None,
        }
    }

    /// The widget's own box, without the hint band.
    pub fn widget_frame(self) -> (f32, f32) {
        match self {
            OverlayKind::Popover => PopoverMetrics::DESIGN.frame(),
            OverlayKind::Menu => MenuMetrics::DESIGN.frame(),
            OverlayKind::Dialog => DialogMetrics::DESIGN.frame(),
            OverlayKind::Tabs => TabsMetrics::DESIGN.frame(),
            OverlayKind::TabBar => TabBarMetrics::DESIGN.frame(),
            OverlayKind::AppBar => AppBarMetrics::DESIGN.frame(),
            OverlayKind::BottomAppBar => BottomAppBarMetrics::DESIGN.frame(),
            OverlayKind::Drawer => DrawerMetrics::DESIGN.frame(),
            OverlayKind::FloatingToolbar => ToolbarMetrics::DESIGN.frame(),
        }
    }

    /// The demo text per kind.
    pub fn demo(self) -> Content {
        let s = |t: &str| SharedString::from(t.to_string());
        let list = |v: &[&str]| v.iter().map(|t| s(t)).collect();
        match self {
            OverlayKind::Popover => Content {
                title: s("A little more room"),
                lines: list(&["Small details, given space", "to breathe."]),
                items: Vec::new(),
                action: s("Got it"),
            },
            OverlayKind::Menu => Content {
                title: s("Accent"),
                lines: Vec::new(),
                items: list(&["Primary", "Danger", "Focus", "Quiet"]),
                action: s("Accent"),
            },
            OverlayKind::Dialog => Content {
                title: s("Room to breathe"),
                lines: list(&["A small pause in a very", "reactive world."]),
                items: list(&["Go back", "Feeling good"]),
                action: s("Open a moment"),
            },
            OverlayKind::Tabs => Content {
                title: s("Explore"),
                lines: list(&[
                    "Soft edges, solid presence",
                    "A little give in every gesture",
                    "Made to feel like something",
                ]),
                items: list(&["Shape", "Motion", "Feeling"]),
                action: s(""),
            },
            OverlayKind::TabBar => Content {
                title: s("Tabs"),
                lines: Vec::new(),
                items: list(&["Home", "Search", "Saved", "Profile"]),
                action: s(""),
            },
            OverlayKind::AppBar => Content {
                title: s("Inbox"),
                lines: Vec::new(),
                items: list(&["Menu", "Search", "More"]),
                action: s(""),
            },
            OverlayKind::BottomAppBar => Content {
                title: s("Compose"),
                lines: Vec::new(),
                items: list(&["Home", "Search", "Saved", "Profile"]),
                action: s("New"),
            },
            OverlayKind::Drawer => Content {
                title: s("Mail"),
                lines: Vec::new(),
                items: list(&["Inbox", "Sent", "Drafts", "Trash"]),
                action: s("Menu"),
            },
            OverlayKind::FloatingToolbar => Content {
                title: s("Format"),
                lines: Vec::new(),
                items: list(&["Bold", "Italic", "Link", "More"]),
                action: s("Show toolbar"),
            },
        }
    }
}

/// Whether a key does anything for `kind` (the element stops it from travelling on only then).
pub fn handles(kind: OverlayKind, key: Key, open: bool) -> bool {
    match key {
        Key::TabNext | Key::TabPrev => kind == OverlayKind::Dialog && open,
        Key::Escape => open,
        Key::Activate | Key::Next | Key::Prev | Key::First | Key::Last => true,
    }
}

/// Keystroke name → key (arrows by axis). Add a row for another key.
fn key_of(kind: OverlayKind, name: &str, shift: bool) -> Option<Key> {
    let axis = kind.info().3;
    let (next, prev) = match axis {
        Axis::Vertical => ("down", "up"),
        Axis::Horizontal => ("right", "left"),
    };
    Some(match name {
        "escape" => Key::Escape,
        "enter" | "space" => Key::Activate,
        "home" => Key::First,
        "end" => Key::Last,
        "tab" if shift => Key::TabPrev,
        "tab" => Key::TabNext,
        n if n == next => Key::Next,
        n if n == prev => Key::Prev,
        _ => return None,
    })
}

/// A press on `hit` of an `open` or closed widget: what it means. A press on nothing closes a floating surface.
pub fn pointer(kind: OverlayKind, hit: Option<Hit>, open: bool) -> Option<Input> {
    match (hit, kind) {
        (Some(Hit::Trigger), _) => Some(Input::Open(!open)),
        (Some(Hit::Item(i)), _) => Some(Input::Pick(i)),
        (Some(Hit::Scrim), _) => Some(Input::Open(false)),
        (Some(Hit::Panel | Hit::Edge), _) => None,
        (None, OverlayKind::Popover | OverlayKind::Menu) if open => Some(Input::Open(false)),
        (None, _) => None,
    }
}

// ───────────────────────────── the model ─────────────────────────────

/// One widget's motion and geometry. Implemented by each widget's model; [`OverlayModel`] dispatches to them.
pub trait Motion {
    /// Applies an input at `now`.
    fn apply(&mut self, now: f64, input: Input);
    /// One fixed physics step ending at `now` (only springs need it; tweens read the clock).
    fn step(&mut self, _now: f64, _dt: f32) {}
    /// Puts what rests on an item's px (an indicator) where the metrics now have the item. Called once the frame's
    /// metrics are final, so a theme, a text size or a window of another size moves it at once, and a journey between
    /// items of one size goes on.
    fn settle(&mut self) {}
    /// Whether anything is still moving.
    fn moving(&self, now: f64) -> bool;
    /// Whether it is open (or, for a bar, shown).
    fn open(&self) -> bool;
    /// The chosen item, for widgets that have one.
    fn chosen(&self) -> usize {
        0
    }
    /// What is drawn, in drawing order.
    fn parts(&self, now: f64, frame: &Frame) -> Vec<Piece>;
    /// The geometry table as set (metrics and tuning in the model).
    fn rules(&self) -> Vec<Rule>;
    /// Whether `rule` holds now.
    fn applies(&self, rule: &Rule, now: f64) -> bool {
        let rest = !self.moving(now);
        match rule.when {
            When::Always => true,
            When::Rest => rest,
            When::RestAtMin => rest && !self.open(),
            When::RestAtMax => rest && self.open(),
            When::Shown | When::Spec => false,
        }
    }
}

/// Dispatches a method to the widget a body holds.
macro_rules! each {
    ($body:expr, $m:ident => $e:expr) => {
        match $body {
            Body::Popover($m) => $e,
            Body::Menu($m) => $e,
            Body::Dialog($m) => $e,
            Body::Tabs($m) => $e,
            Body::TabBar($m) => $e,
            Body::AppBar($m) => $e,
            Body::BottomAppBar($m) => $e,
            Body::Drawer($m) => $e,
            Body::FloatingToolbar($m) => $e,
        }
    };
}

/// A widget's model.
#[derive(Clone, Debug, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "one model per overlay, held in place and replayed, never moved in bulk"
)]
pub enum Body {
    /// See [`PopoverModel`].
    Popover(PopoverModel),
    /// See [`MenuModel`].
    Menu(MenuModel),
    /// See [`DialogModel`].
    Dialog(DialogModel),
    /// See [`TabsModel`].
    Tabs(TabsModel),
    /// See [`TabBarModel`].
    TabBar(TabBarModel),
    /// See [`AppBarModel`].
    AppBar(AppBarModel),
    /// See [`BottomAppBarModel`].
    BottomAppBar(BottomAppBarModel),
    /// See [`DrawerModel`].
    Drawer(DrawerModel),
    /// See [`ToolbarModel`].
    FloatingToolbar(ToolbarModel),
}

/// Any overlay's model on the fixed-step clock: replayable at any time.
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayModel {
    /// The clock the model has been advanced to, s.
    pub time: f64,
    /// The widget.
    pub body: Body,
}

impl OverlayModel {
    /// A widget of `kind` at rest, open or closed (a bar: shown or not), with the theme's numbers.
    pub fn new(kind: OverlayKind, open: bool, time: f64) -> Self {
        let body = match kind {
            OverlayKind::Popover => Body::Popover(PopoverModel::new(open)),
            OverlayKind::Menu => Body::Menu(MenuModel::new(open)),
            OverlayKind::Dialog => Body::Dialog(DialogModel::new(open)),
            OverlayKind::Tabs => Body::Tabs(TabsModel::new(if open { 2 } else { 0 })),
            OverlayKind::TabBar => Body::TabBar(TabBarModel::new(if open { 3 } else { 0 })),
            OverlayKind::AppBar => Body::AppBar(AppBarModel::new(open)),
            OverlayKind::BottomAppBar => Body::BottomAppBar(BottomAppBarModel::new(open)),
            OverlayKind::Drawer => Body::Drawer(DrawerModel::new(open)),
            OverlayKind::FloatingToolbar => Body::FloatingToolbar(ToolbarModel::new(open)),
        };
        Self { time, body }
    }

    /// Which widget it is.
    pub fn kind(&self) -> OverlayKind {
        match self.body {
            Body::Popover(_) => OverlayKind::Popover,
            Body::Menu(_) => OverlayKind::Menu,
            Body::Dialog(_) => OverlayKind::Dialog,
            Body::Tabs(_) => OverlayKind::Tabs,
            Body::TabBar(_) => OverlayKind::TabBar,
            Body::AppBar(_) => OverlayKind::AppBar,
            Body::BottomAppBar(_) => OverlayKind::BottomAppBar,
            Body::Drawer(_) => OverlayKind::Drawer,
            Body::FloatingToolbar(_) => OverlayKind::FloatingToolbar,
        }
    }

    /// Steps the physics to `t`.
    pub fn advance_to(&mut self, t: f64) {
        while self.time + STEP <= t + 1e-9 {
            self.time += STEP;
            let now = self.time;
            each!(&mut self.body, m => m.step(now, STEP as f32));
        }
    }

    /// Applies `timed` after advancing to it.
    pub fn apply(&mut self, timed: Timed<Input>) {
        self.advance_to(timed.t);
        let now = self.time;
        each!(&mut self.body, m => m.apply(now, timed.input));
    }

    /// Puts what rests on an item's px where the metrics now have it: after the metrics were changed.
    pub fn settle(&mut self) {
        each!(&mut self.body, m => m.settle());
    }

    /// Widens the boxes that hold `content`'s words to hold them. `icons`: a tab bar has icons over its words;
    /// `most`: the widest a menu may be.
    fn fit(&mut self, content: &Content, icons: bool, most: f32, words: Words) {
        match &mut self.body {
            Body::Popover(m) => m.metrics = m.metrics.fitted(content, words),
            Body::Menu(m) => m.metrics = m.metrics.fitted(content, most, words),
            Body::Dialog(m) => m.metrics = m.metrics.fitted(content, words),
            Body::Tabs(m) => m.metrics = m.metrics.fitted(content, words),
            Body::TabBar(m) => m.metrics = m.metrics.fitted(content, icons, words),
            Body::FloatingToolbar(m) => m.metrics = m.metrics.fitted(content, words),
            Body::AppBar(_) | Body::BottomAppBar(_) | Body::Drawer(_) => {}
        }
    }

    /// The room each item's words have, and their font size; longer ones end in an ellipsis.
    fn word_room(&self, icons: bool) -> Option<(f32, f32)> {
        match &self.body {
            Body::Menu(m) => Some((m.metrics.label_room(), m.metrics.base.font)),
            Body::Tabs(m) => Some((m.metrics.label_room(), m.metrics.base.font)),
            Body::TabBar(m) => Some((m.metrics.label_room(icons), m.metrics.label_font)),
            Body::Drawer(m) => Some((m.metrics.label_room(), m.metrics.base.font)),
            Body::Popover(_)
            | Body::Dialog(_)
            | Body::AppBar(_)
            | Body::BottomAppBar(_)
            | Body::FloatingToolbar(_) => None,
        }
    }

    /// An app's widget at rest, without the harness's page: its box, logical px. A menu's is its trigger, tabs' the
    /// tabs.
    fn bare_frame(&mut self) -> (f32, f32) {
        match &mut self.body {
            Body::Menu(m) => m.metrics.frame_w = m.metrics.anchor_w,
            Body::Tabs(m) => m.metrics.frame_w = m.metrics.bed_w(),
            _ => {}
        }
        let (w, h) = self.frame(false);
        match &self.body {
            Body::Menu(m) => (w, m.metrics.base.target),
            Body::Tabs(m) => (w, m.metrics.base.target),
            _ => (w, h),
        }
    }

    /// Fits an app's widget into the `width` its layout gave it: tabs and a tab bar share it out, a menu's trigger
    /// gives way.
    fn share(&mut self, width: f32) {
        match &mut self.body {
            Body::Tabs(m) => m.metrics = m.metrics.sharing(width),
            Body::TabBar(m) => m.metrics = m.metrics.sharing(width),
            Body::Menu(m) => {
                (m.metrics.anchor_w, m.metrics.frame_w) = (width, width);
            }
            _ => {}
        }
    }

    /// An app's menu while its surface shows: the surface's size and its gap to the trigger, logical px.
    fn hanging(&self) -> Option<(gpui::Size<Pixels>, f32)> {
        match &self.body {
            Body::Menu(m) if m.presence.open || m.presence.moving(self.time) => {
                let m = &m.metrics;
                Some((size(px(m.panel_w), px(m.panel_h())), m.gap))
            }
            _ => None,
        }
    }

    /// What an app's widget draws: no page, no hint and no demo content; a tab bar's `icons`; a menu's surface moved
    /// `by` px from its place.
    fn bare_parts(&self, frame: &Frame, icons: &[IconSpec], by: Point<f32>) -> Vec<Piece> {
        let now = self.time;
        match &self.body {
            Body::Menu(m) => m.hung(now, frame, by),
            Body::TabBar(m) => m.drawn(now, frame, icons),
            body => {
                let mut out = each!(body, m => m.parts(now, frame));
                out.retain(|p| !DEMO.contains(&p.part.name));
                out
            }
        }
    }

    /// Whether anything is still moving.
    pub fn moving(&self) -> bool {
        let now = self.time;
        each!(&self.body, m => m.moving(now))
    }

    /// How far a bar's content scrolls until the bar has done all it does, px; `None` for what follows no scroll.
    pub fn scroll_range(&self) -> Option<f32> {
        match &self.body {
            Body::AppBar(m) => Some(m.metrics.range()),
            // Room to pass the slop and to turn back past it.
            Body::BottomAppBar(m) => Some(2. * m.metrics.slop),
            Body::Popover(_)
            | Body::Menu(_)
            | Body::Dialog(_)
            | Body::Tabs(_)
            | Body::TabBar(_)
            | Body::Drawer(_)
            | Body::FloatingToolbar(_) => None,
        }
    }

    /// Whether it is open.
    pub fn open(&self) -> bool {
        each!(&self.body, m => m.open())
    }

    /// The widget's box on its own numbers, logical px (width, height), with the hint's band when `hint`: the
    /// kind's design frame ([`OverlayKind::frame`]) until an instance changes its metrics (a menu's or tabs' count).
    pub fn frame(&self, hint: bool) -> (f32, f32) {
        let (w, h) = each!(&self.body, m => m.metrics.frame());
        match (hint, self.kind().hint()) {
            (true, Some(_)) => (w, h + HINT_BAND),
            (true, None) | (false, _) => (w, h),
        }
    }

    /// The chosen item.
    pub fn chosen(&self) -> usize {
        each!(&self.body, m => m.chosen())
    }

    /// What is drawn now.
    pub fn parts(&self, frame: &Frame) -> Vec<Piece> {
        let now = self.time;
        let hint = self.kind().hint();
        // The instance's own frame (its metrics may differ from the kind's design), with the hint's band when it has
        // one.
        let (w, h) = self.frame(hint.is_some());
        // The screen the widget sits on: panels and bars read against it, not against the harness stage.
        let screen = match self.kind() {
            OverlayKind::Drawer | OverlayKind::FloatingToolbar => Tone::Surface,
            OverlayKind::Popover
            | OverlayKind::Menu
            | OverlayKind::Dialog
            | OverlayKind::Tabs
            | OverlayKind::TabBar
            | OverlayKind::AppBar
            | OverlayKind::BottomAppBar => Tone::Page,
        };
        let mut out = vec![Piece::fill(
            "screen",
            frame.rect(0., 0., w, h),
            0.,
            screen,
            1.,
        )];
        out.extend(each!(&self.body, m => m.parts(now, frame)));
        if let Some(text) = hint {
            let size = 12.;
            out.push(Piece::text(
                "hint",
                frame.centred(w / 2., h - HINT_BAND / 2., text, size, 16.),
                &SharedString::from(text),
                size,
                Tone::PageText,
                1.,
            ));
        }
        out
    }

    /// The geometry table as set.
    pub fn rules(&self) -> Vec<Rule> {
        let mut rules = each!(&self.body, m => m.rules());
        if matches!(self.kind(), OverlayKind::Popover | OverlayKind::Menu) {
            rules.push(row(
                "hint",
                "hint never overlaps the widget",
                2. * 4.,
                "8 = 4u below the open panel",
                "The hint sits in its own band under the widget: measured from the open panel's bottom edge to the hint's top.",
                When::RestAtMax,
                Measure::Distance(("panel", Side::Bottom), ("hint", Side::Top)),
            ));
        }
        rules
    }

    /// Whether `rule` holds now.
    pub fn applies(&self, rule: &Rule) -> bool {
        let now = self.time;
        each!(&self.body, m => m.applies(rule, now))
    }

    /// Takes the theme's numbers for this widget.
    pub fn adopt(&mut self, tokens: &crate::part_tokens::PartTokens) {
        match &mut self.body {
            Body::Popover(m) => {
                (m.metrics, m.tuning) = (tokens.popover.metrics, tokens.popover.tuning)
            }
            Body::Menu(m) => (m.metrics, m.tuning) = (tokens.menu.metrics, tokens.menu.tuning),
            Body::Dialog(m) => {
                (m.metrics, m.tuning) = (tokens.dialog.metrics, tokens.dialog.tuning)
            }
            Body::Tabs(m) => (m.metrics, m.tuning) = (tokens.tabs.metrics, tokens.tabs.tuning),
            Body::TabBar(m) => {
                (m.metrics, m.tuning) = (tokens.tab_bar.metrics, tokens.tab_bar.tuning)
            }
            Body::AppBar(m) => {
                (m.metrics, m.tuning) = (tokens.app_bar.metrics, tokens.app_bar.tuning)
            }
            Body::BottomAppBar(m) => {
                (m.metrics, m.tuning) =
                    (tokens.bottom_app_bar.metrics, tokens.bottom_app_bar.tuning);
            }
            Body::Drawer(m) => {
                (m.metrics, m.tuning) = (tokens.drawer.metrics, tokens.drawer.tuning)
            }
            Body::FloatingToolbar(m) => {
                (m.metrics, m.tuning) = (
                    tokens.floating_toolbar.metrics,
                    tokens.floating_toolbar.tuning,
                );
            }
        }
    }

    /// A model of the same widget and numbers at rest (open, or a bar's start flag), at `time`.
    pub fn fresh(&self, open: bool, time: f64) -> Self {
        let mut n = Self::new(self.kind(), open, time);
        match (&mut n.body, &self.body) {
            (Body::Popover(a), Body::Popover(b)) => (a.metrics, a.tuning) = (b.metrics, b.tuning),
            (Body::Menu(a), Body::Menu(b)) => (a.metrics, a.tuning) = (b.metrics, b.tuning),
            (Body::Dialog(a), Body::Dialog(b)) => (a.metrics, a.tuning) = (b.metrics, b.tuning),
            (Body::Tabs(a), Body::Tabs(b)) => (a.metrics, a.tuning) = (b.metrics, b.tuning),
            (Body::TabBar(a), Body::TabBar(b)) => (a.metrics, a.tuning) = (b.metrics, b.tuning),
            (Body::AppBar(a), Body::AppBar(b)) => (a.metrics, a.tuning) = (b.metrics, b.tuning),
            (Body::BottomAppBar(a), Body::BottomAppBar(b)) => {
                (a.metrics, a.tuning) = (b.metrics, b.tuning)
            }
            (Body::Drawer(a), Body::Drawer(b)) => (a.metrics, a.tuning) = (b.metrics, b.tuning),
            (Body::FloatingToolbar(a), Body::FloatingToolbar(b)) => {
                (a.metrics, a.tuning) = (b.metrics, b.tuning)
            }
            // `new` made the same kind as `self`, so the pairs above are the only ones.
            (_, _) => {}
        }
        n.settle();
        n
    }

    /// The same model with every number derived from its base (what the geometry table is compared with).
    pub fn derived(&self) -> Self {
        let mut n = self.clone();
        match &mut n.body {
            Body::Popover(m) => {
                m.metrics = PopoverMetrics::derive(m.metrics.base);
                m.tuning = PopoverTuning::derive(&m.metrics);
            }
            Body::Menu(m) => {
                m.metrics = MenuMetrics::derive(m.metrics.base);
                m.tuning = MenuTuning::derive(&m.metrics);
            }
            Body::Dialog(m) => {
                m.metrics = DialogMetrics::derive(m.metrics.base);
                m.tuning = DialogTuning::derive(&m.metrics);
            }
            Body::Tabs(m) => {
                m.metrics = TabsMetrics::derive(m.metrics.base);
                m.tuning = TabsTuning::derive(&m.metrics);
            }
            Body::TabBar(m) => {
                m.metrics = TabBarMetrics::derive(m.metrics.base);
                m.tuning = TabBarTuning::derive(&m.metrics);
            }
            Body::AppBar(m) => {
                m.metrics = AppBarMetrics::derive(m.metrics.base);
                m.tuning = AppBarTuning::derive(&m.metrics);
            }
            Body::BottomAppBar(m) => {
                m.metrics = BottomAppBarMetrics::derive(m.metrics.base);
                m.tuning = BottomAppBarTuning::derive(&m.metrics);
            }
            Body::Drawer(m) => {
                m.metrics = DrawerMetrics::derive(m.metrics.base);
                m.tuning = DrawerTuning::derive(&m.metrics);
            }
            Body::FloatingToolbar(m) => {
                m.metrics = ToolbarMetrics::derive(m.metrics.base);
                m.tuning = ToolbarTuning::derive(&m.metrics);
            }
        }
        n
    }

    /// The model let go: nothing holds it (a replay's live model).
    pub fn released(mut self) -> Self {
        let t = self.time;
        self.apply(Timed {
            t,
            input: Input::Release,
        });
        self
    }
}

// ───────────────────────────── colour ─────────────────────────────

/// The theme's roles, with the contrast the widgets promise (WCAG 1.4.3 text, 1.4.11 UI) checked once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    roles: [(Tone, Hsla); 15],
    swatches: [Hsla; 4],
}

impl Palette {
    /// The roles for the current theme; `disabled` mutes everything.
    pub fn of(cx: &App, disabled: bool, base: &OverlayBase) -> Self {
        let c = cx.theme().colors;
        let best = |on: Hsla, min: f32, from: &[Hsla]| {
            from.iter()
                .copied()
                .find(|f| contrast(*f, on) >= min)
                .unwrap_or(c.foreground)
        };
        let t = base.contrast_text;
        let ring = best(
            c.surface,
            base.contrast_ui,
            &[c.ring, c.primary, c.foreground],
        );
        let live = [
            (Tone::Surface, c.surface),
            (Tone::Page, c.background),
            (Tone::Scrim, c.overlay),
            (Tone::Primary, c.primary),
            (
                Tone::OnPrimary,
                best(
                    c.primary,
                    t,
                    &[c.primary_foreground, c.background, c.foreground],
                ),
            ),
            (Tone::Secondary, c.secondary),
            (
                Tone::OnSecondary,
                best(
                    c.secondary,
                    t,
                    &[c.secondary_foreground, c.foreground, c.background],
                ),
            ),
            (
                Tone::Text,
                best(c.surface, t, &[c.surface_foreground, c.foreground]),
            ),
            (
                Tone::Muted,
                best(
                    c.surface,
                    t,
                    &[c.muted_foreground, c.surface_foreground, c.foreground],
                ),
            ),
            (Tone::Track, c.muted),
            (
                Tone::OnTrack,
                best(
                    c.muted,
                    t,
                    &[c.muted_foreground, c.surface_foreground, c.foreground],
                ),
            ),
            (Tone::Accent, c.accent),
            (
                Tone::OnAccent,
                best(
                    c.accent,
                    t,
                    &[c.accent_foreground, c.surface_foreground, c.foreground],
                ),
            ),
            (Tone::Ring, ring),
            (
                Tone::PageText,
                best(c.background, t, &[c.foreground, c.muted_foreground]),
            ),
        ];
        let swatches = [c.primary, c.danger, ring, c.muted_foreground];
        match disabled {
            false => Self {
                roles: live,
                swatches,
            },
            true => {
                let off = c.muted_foreground;
                let mut roles = live;
                for (tone, color) in &mut roles {
                    if matches!(
                        tone,
                        Tone::Text
                            | Tone::Muted
                            | Tone::OnPrimary
                            | Tone::OnSecondary
                            | Tone::OnTrack
                            | Tone::OnAccent
                    ) {
                        *color = off;
                    }
                    if matches!(tone, Tone::Primary | Tone::Secondary) {
                        *color = c.muted;
                    }
                }
                Self {
                    roles,
                    swatches: [off; 4],
                }
            }
        }
    }

    /// The colour of `tone`.
    pub fn tone(&self, tone: Tone) -> Hsla {
        match tone {
            Tone::Swatch(i) => self.swatches[usize::from(i) % self.swatches.len()],
            _ => self
                .roles
                .iter()
                .find(|(t, _)| *t == tone)
                .map_or(self.roles[0].1, |(_, c)| *c),
        }
    }

    fn color(&self, tone: Tone, to: Option<(Tone, f32)>, opacity: f32) -> Hsla {
        let c = match to {
            Some((other, t)) => mix(self.tone(tone), self.tone(other), t.clamp(0., 1.)),
            None => self.tone(tone),
        };
        c.opacity(opacity)
    }
}

// ───────────────────────────── painting ─────────────────────────────

/// Paints `pieces` into the window: logical = device / scale. Everything is clipped to `clip`, the widget's frame.
pub fn paint_pieces(
    pieces: &[Piece],
    palette: &Palette,
    clip: Bounds<Pixels>,
    stroke: f32,
    window: &mut Window,
    cx: &mut App,
) {
    let s = window.scale_factor();
    let logical = |b: &Bounds<f32>| {
        Bounds::new(
            point(px(b.origin.x / s), px(b.origin.y / s)),
            size(px(b.size.width / s), px(b.size.height / s)),
        )
    };
    let font = elastic_font(window, cx);
    window.with_content_mask(Some(gpui::ContentMask::rect(clip)), |window| {
        for piece in pieces.iter().filter(|p| p.part.opacity > 0.) {
            let b = logical(&piece.part.bounds);
            let o = piece.part.opacity.min(1.);
            if let (Look::Fill(radius, ..), true) = (&piece.look, piece.lift != Lift::Flat) {
                let shadows = &cx.theme().shadow;
                let set = match piece.lift {
                    Lift::Sm => &shadows.sm,
                    Lift::Md => &shadows.md,
                    Lift::Lg | Lift::Flat => &shadows.lg,
                };
                let faded: Vec<gpui::BoxShadow> = set
                    .iter()
                    .map(|b| gpui::BoxShadow {
                        color: b.color.opacity(o),
                        ..*b
                    })
                    .collect();
                window.paint_drop_shadows(
                    b,
                    gpui::Corners::all(px(radius / s)),
                    gpui::CornerShape::default(),
                    &faded,
                );
            }
            match &piece.look {
                Look::Fill(radius, tone, to) => {
                    let quad = gpui::fill(b, palette.color(*tone, *to, o))
                        .corner_radii(gpui::Corners::all(px(radius / s)));
                    window.paint_quad(quad);
                }
                Look::Ring(radius) => window.paint_quad(gpui::quad(
                    b,
                    gpui::Corners::all(px(radius / s)),
                    gpui::transparent_black(),
                    gpui::Edges::all(px(dev(stroke * s) / s)),
                    palette.color(Tone::Ring, None, o),
                    gpui::BorderStyle::Solid,
                )),
                Look::Text(text, size_px, tone, to) => {
                    let run = TextRun {
                        len: text.len(),
                        font: font.clone(),
                        color: palette.color(*tone, *to, o),
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let line =
                        window
                            .text_system()
                            .shape_line(text.clone(), px(*size_px), &[run], None);
                    if let Err(error) =
                        line.paint(b.origin, b.size.height, TextAlign::Left, None, window, cx)
                    {
                        log::warn!("overlay text: {error}");
                    }
                }
                Look::Icon(spec, tone, to) => {
                    let theme = cx
                        .try_global::<parallax_icons::IconTheme>()
                        .cloned()
                        .unwrap_or_default();
                    let paths = match spec {
                        IconSpec::Name(name) => theme.set.get(name).cloned(),
                        IconSpec::Morph(a, b2, t) => parallax_icons::MORPHS
                            .iter()
                            .find_map(|p| p.at_named(a, b2, *t))
                            .and_then(Result::ok),
                    };
                    let style = parallax_icons::IconStyle {
                        size: b.size.width,
                        ..theme.style
                    };
                    if let Some(paths) = paths {
                        parallax_icons::paint_paths(
                            &paths,
                            b,
                            &style,
                            palette.color(*tone, *to, o),
                            window,
                        );
                    }
                }
                Look::Area => {}
            }
        }
    });
}

// ───────────────────────────── the element ─────────────────────────────

/// A widget's state for the element: its model, its clock and its focus.
pub struct OverlayState {
    /// The motion model.
    pub model: OverlayModel,
    /// Its clock.
    pub clock: Clock,
    /// Inputs since recording began.
    pub journal: Option<Vec<Timed<Input>>>,
    /// Whether it ignores input and draws muted.
    pub disabled: bool,
    /// What it shows.
    pub content: Content,
    focus: FocusHandle,
    held: bool,
    scroll_at: f32,
    /// Where an opening menu shows (its element's `presentation`, from the last frame).
    presentation: OverlayPresentation,
    /// A menu's trigger in window coordinates, from the last paint: a native menu hangs from it.
    trigger: Rc<Cell<Bounds<Pixels>>>,
    /// The bottom sheet a menu shows in, while it is up: a pick closes this one, never a dialog opened over it.
    sheet: Option<DialogId>,
}

/// What an [`OverlayState`] reports.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OverlayEvent {
    /// It opened or closed.
    Opened(bool),
    /// Item `i` was chosen.
    Chosen(usize),
}

impl EventEmitter<OverlayEvent> for OverlayState {}

impl OverlayState {
    /// A widget of `kind` at rest, closed (a bar: shown), on the live clock.
    pub fn new(kind: OverlayKind, cx: &mut Context<Self>) -> Self {
        let clock = Clock::live(cx);
        let shown = kind == OverlayKind::BottomAppBar;
        let mut model = OverlayModel::new(kind, shown, clock.now(cx));
        // Popover and menu open once on page load, so the widget is plainly there (owner: no proper visible widget).
        if matches!(kind, OverlayKind::Popover | OverlayKind::Menu) {
            model.apply(Timed {
                t: clock.now(cx),
                input: Input::Open(true),
            });
        }
        Self {
            model,
            clock,
            journal: None,
            disabled: false,
            content: kind.demo(),
            focus: cx.focus_handle(),
            held: false,
            scroll_at: 0.,
            presentation: OverlayPresentation::Auto,
            trigger: Rc::default(),
            sheet: None,
        }
    }

    /// Whether a pointer holds it (a drawer's drag).
    pub(crate) fn held(&self) -> bool {
        self.held
    }

    /// Feeds an input from the pointer or the keys in `window`. One that opens a menu goes where `OVERLAYS` (or
    /// the element's `presentation`) says: in place, or to a sheet or the native menu while the menu stays closed in
    /// place; a choice there picks it here.
    fn input_in(&mut self, input: Input, window: &mut Window, cx: &mut Context<Self>) {
        let opens =
            !self.disabled && self.model.kind() == OverlayKind::Menu && !self.model.open() && {
                let mut next = self.model.clone();
                next.apply(Timed {
                    t: self.clock.now(cx),
                    input,
                });
                next.open()
            };
        let surface = match opens {
            true => self.presentation.resolve(window, cx),
            false => OverlaySurface::Popover,
        };
        match surface {
            OverlaySurface::Popover => self.input(input, cx),
            OverlaySurface::Sheet => self.open_sheet(window, cx),
            OverlaySurface::Native => self.present_native(window, cx),
        }
    }

    /// Opens the menu's rows in a bottom sheet (the shared [`open_sheet`]), as a generic list with its own motion; a
    /// row picks and closes it. Without a `Root` there is no sheet, and the menu opens in place.
    fn open_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows: Vec<Row> = self
            .content
            .items
            .iter()
            .map(|label| Row {
                label: label.clone(),
                disabled: false,
            })
            .collect();
        let n = rows.len();
        let target = ListTarget {
            open: true,
            active: Some(self.model.chosen()),
            selected: Some(self.model.chosen()),
            shown: Shown::from_fn(n, |_| true),
        };
        let list = cx.new(|cx| SheetList::new(target, cx));
        let state = cx.entity();
        let closed = state.clone();
        let focus = cx.focus_handle();
        let list_focus = focus.clone();
        let opened = open_sheet(
            Some(self.content.title.clone()),
            None,
            move |_, cx| {
                let chosen = state.read(cx).model.chosen();
                list.update(cx, |list, cx| {
                    let target = ListTarget {
                        selected: Some(chosen),
                        ..list.target()
                    };
                    list.show(target, cx)
                });
                let (pick, lit) = (state.clone(), list.clone());
                let act = move |input, window: &mut Window, cx: &mut App| {
                    let ListTarget {
                        active, selected, ..
                    } = lit.read(cx).target();
                    let input = match input {
                        ListInput::Highlight(to) => {
                            resolve(to, active, selected, &vec![true; n]).map(ListInput::Hover)
                        }
                        ListInput::Commit => active.map(ListInput::Pick),
                        other => Some(other),
                    };
                    match input {
                        Some(ListInput::Pick(i)) => {
                            let sheet = pick.update(cx, |s, cx| {
                                s.input(Input::Pick(i), cx);
                                s.sheet.take()
                            });
                            if let Some(id) = sheet {
                                let _ = crate::Modals::close_id(id, window, cx);
                            }
                        }
                        Some(ListInput::Hover(i)) => lit.update(cx, |list, cx| {
                            let target = ListTarget {
                                active: Some(i),
                                ..list.target()
                            };
                            list.show(target, cx);
                            cx.notify();
                        }),
                        _ => {}
                    }
                };
                // The sheet draws outside this widget, so the list has its own focus and keys.
                let act = Rc::new(act);
                let (rows_act, keys) = (act.clone(), act.clone());
                vec![
                    SheetList::element(
                        &list,
                        rows.clone(),
                        move |input, window, cx| rows_act(input, window, cx),
                        cx,
                    )
                    .track_focus(&list_focus)
                    .on_action(move |_: &Confirm, window, cx| act(ListInput::Commit, window, cx))
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        if let Some(input) = key_input(true, &event.keystroke.key) {
                            keys(input, window, cx);
                            cx.stop_propagation();
                        }
                    })
                    .into_any_element(),
                ]
            },
            move |_, cx| closed.update(cx, |s, _| s.sheet = None),
            window,
            cx,
        );
        match opened {
            Some(id) => {
                self.sheet = Some(id);
                focus.focus(window, cx);
            }
            None => self.input(Input::Open(true), cx),
        }
    }

    /// Hands the menu's rows to the installed native presenter (a checked row per item); its answer picks here.
    fn present_native(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self
            .content
            .items
            .iter()
            .map(|label| (label.clone(), false))
            .collect();
        let state = cx.entity();
        // The menu stays closed in place while the native one is up, so a dismissal leaves nothing to cancel.
        present_native_choice(
            self.trigger.get(),
            Some(self.content.title.clone()),
            rows,
            Some(self.model.chosen()),
            move |picked, _, cx| {
                if let Some(row) = picked {
                    state.update(cx, |s, cx| s.input(Input::Pick(row), cx));
                }
            },
            window,
            cx,
        );
    }

    /// Feeds an input at the clock's time.
    pub fn input(&mut self, input: Input, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let timed = Timed {
            t: self.clock.now(cx),
            input,
        };
        if let Some(journal) = &mut self.journal {
            journal.push(timed);
        }
        let (open, chosen) = (self.model.open(), self.model.chosen());
        self.model.apply(timed);
        if self.model.open() != open {
            cx.emit(OverlayEvent::Opened(self.model.open()));
        }
        if self.model.chosen() != chosen {
            cx.emit(OverlayEvent::Chosen(self.model.chosen()));
        }
        cx.notify();
    }
}

type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The overlay element: draws the state's model and turns pointer and keys into inputs.
#[derive(IntoElement)]
pub struct ElasticOverlay {
    state: Entity<OverlayState>,
    metrics: Option<OverlayMetrics>,
    tuning: Option<OverlayTuning>,
    on_parts: Option<PartsHook>,
    label: SharedString,
    presentation: OverlayPresentation,
    icons: Vec<IconSpec>,
    /// The width an app's tabs share, over their words' own.
    width: Option<f32>,
    /// The harness's page: a fixed frame, demo content and a hint. An app's widget (the builders') has none of it.
    demo: bool,
}

impl ElasticOverlay {
    /// The element for `state`.
    pub fn new(state: &Entity<OverlayState>) -> Self {
        Self {
            state: state.clone(),
            metrics: None,
            tuning: None,
            on_parts: None,
            label: SharedString::default(),
            presentation: OverlayPresentation::Auto,
            icons: Vec::new(),
            width: None,
            demo: true,
        }
    }

    /// Where a menu's rows show as it opens: by the size class and the opening device
    /// ([`OverlayPresentation::Auto`], the default: in place for a precise pointer or a wide window, a sheet holding
    /// the same rows for touch on a compact one, the OS menu where `parallax-system` installs one), or the one the
    /// app forces. Other kinds ignore it.
    pub fn presentation(mut self, presentation: OverlayPresentation) -> Self {
        self.presentation = presentation;
        self
    }

    /// An app's widget: it takes its own room and no more, and a menu's surface floats over the page.
    pub(crate) fn bare(mut self) -> Self {
        self.demo = false;
        self
    }

    /// The width an app's tabs share.
    pub(crate) fn width(mut self, width: Option<f32>) -> Self {
        self.width = width;
        self
    }

    /// A tab bar's icons, in order; none by default.
    pub(crate) fn icons(mut self, icons: Vec<IconSpec>) -> Self {
        self.icons = icons;
        self
    }

    /// This instance's sizes (they win over the theme's).
    pub fn metrics(mut self, metrics: impl Into<OverlayMetrics>) -> Self {
        self.metrics = Some(metrics.into());
        self
    }

    /// This instance's feel (it wins over the theme's).
    pub fn tuning(mut self, tuning: impl Into<OverlayTuning>) -> Self {
        self.tuning = Some(tuning.into());
        self
    }

    /// The accessible label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Called each paint with the drawn parts (the harness).
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticOverlay {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.clone();
        let state = self.state.clone();
        let (metrics, tuning, presentation) = (self.metrics, self.tuning, self.presentation);
        let (icons, demo) = (self.icons, self.demo);
        let has_icons = demo || !icons.is_empty();
        let ruler = Ruler::new(elastic_font(window, cx));
        let laid = ruler.clone();
        let margin = cx.theme().size.overlay_margin;
        let most = f32::from(window.viewport_size().width - 2. * margin);
        let own = self.width;
        let (w, h) = state.update(cx, |s, cx| {
            s.presentation = presentation;
            crate::slider::elastic::advance(
                &mut s.clock,
                &mut s.model,
                cx,
                |m, t| m.advance_to(t),
                |m| m.moving(),
            );
            s.model.adopt(&tokens);
            if let Some(m) = metrics {
                s.model.set_metrics(m);
            }
            // `adopt` put the sizes at 1 back, so this never scales twice.
            s.model.follow_text_scale(cx);
            if let Some(t) = tuning {
                s.model.set_tuning(t);
            }
            let words = |text: &str, size: f32| ruler.width(window, text, size);
            s.model.fit(&s.content, has_icons, most, &words);
            match demo {
                true => s.model.frame(true),
                false => s.model.bare_frame(),
            }
        });
        let (kind, disabled, focus, lifted) = {
            let s = state.read(cx);
            let lifted = !demo && s.model.hanging().is_some();
            (s.model.kind(), s.disabled, s.focus.clone(), lifted)
        };
        let palette = Palette::of(cx, disabled, &OverlayBase::DEFAULT);
        let label = if self.label.is_empty() {
            SharedString::from(kind.name())
        } else {
            self.label
        };
        let on_parts = self.on_parts;
        let lay_state = state.clone();
        let paint_state = state.clone();
        let key_state = state.clone();
        let ring_focus = focus.clone();
        div()
            .id(("elastic-overlay", state.entity_id()))
            .track_focus(&focus.clone().tab_stop(!disabled))
            .role(kind.info().4)
            .aria_label(label)
            .aria_disabled(disabled)
            .relative()
            // An app's tab bar fills its column; everything else is as wide as its words, and gives way in a narrower
            // column.
            .map(|this| match (demo, kind) {
                (true, _) => this.w(px(w)).h(px(h)),
                (false, OverlayKind::TabBar) => this.w_full().h(px(h)).flex_none(),
                (false, _) => this
                    .w(px(own.unwrap_or(w)))
                    .max_w_full()
                    .h(px(h))
                    .min_h(px(h)),
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let name = event.keystroke.key.as_str();
                let key = key_of(kind, name, event.keystroke.modifiers.shift);
                let handled = key.is_some_and(|key| {
                    key_state.update(cx, |s, cx| {
                        let handled = handles(kind, key, s.model.open());
                        if handled {
                            s.input_in(Input::Key(key), window, cx);
                        }
                        handled
                    })
                });
                if handled {
                    cx.stop_propagation();
                }
            })
            .child({
                let canvas = canvas(
                    move |bounds, window, cx| {
                        let mut content = lay_state.read(cx).content.clone();
                        let (room, hanging) = lay_state.update(cx, |s, _| {
                            if !demo {
                                s.model.share(f32::from(bounds.size.width));
                            }
                            // The sizes are final here, before anything is drawn on them.
                            s.model.settle();
                            let hanging = s.model.hanging().filter(|_| !demo);
                            (s.model.word_room(has_icons), hanging)
                        });
                        if let Some((room, font_size)) = room {
                            for item in &mut content.items {
                                *item = laid.cut(window, item, font_size, room);
                            }
                        }
                        // The surface blocks the pointer from what it covers.
                        let hung = hanging.map(|(size, gap)| {
                            let at = below(bounds, size, px(gap), margin, window, cx);
                            let home = point(
                                bounds.center().x - size.width / 2.,
                                bounds.bottom() + px(gap),
                            );
                            let by = (at.origin - home).map(f32::from);
                            (
                                by,
                                window.insert_hitbox(at, gpui::HitboxBehavior::BlockMouse),
                            )
                        });
                        let own = window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal);
                        (content, own, hung)
                    },
                    move |bounds, (content, hitbox, hung), window, cx| {
                        let s = window.scale_factor();
                        let model = paint_state.read(cx).model.clone();
                        let measure = |text: &str, size: f32| ruler.width(window, text, size);
                        let frame = Frame {
                            origin: bounds.origin,
                            scale: s,
                            content: &content,
                            ring: crate::part_draw::focus_visible(&ring_focus, window),
                            measure: &measure,
                        };
                        let by = hung.as_ref().map_or(point(0., 0.), |(by, _)| *by);
                        let mut pieces = match demo {
                            true => model.parts(&frame),
                            false => model.bare_parts(&frame, &icons, by),
                        };
                        // The theme picks the keyboard's mark: the ring round it or the fill under it.
                        let other = match cx.theme().parts.ring.visible {
                            true => "key",
                            false => "ring",
                        };
                        pieces.retain(|p| p.part.name != other);
                        let surface = hung.map(|(_, hitbox)| hitbox);
                        let own = hitbox.clone();
                        let over = move |window: &Window| {
                            own.is_hovered(window)
                                || surface.as_ref().is_some_and(|b| b.is_hovered(window))
                        };
                        // A native menu hangs from the trigger.
                        if let Some(trigger) = pieces.iter().find(|p| p.hit == Some(Hit::Trigger)) {
                            let b = trigger.part.bounds;
                            paint_state.read(cx).trigger.set(Bounds::new(
                                point(px(b.origin.x / s), px(b.origin.y / s)),
                                size(px(b.size.width / s), px(b.size.height / s)),
                            ));
                        }
                        // Only what slides out of its own frame is cut at it: anything else has a shadow or a ring there.
                        let clip = match kind {
                            OverlayKind::Drawer
                            | OverlayKind::AppBar
                            | OverlayKind::BottomAppBar => bounds,
                            OverlayKind::Popover
                            | OverlayKind::Menu
                            | OverlayKind::Dialog
                            | OverlayKind::Tabs
                            | OverlayKind::TabBar
                            | OverlayKind::FloatingToolbar => window.content_mask().bounds,
                        };
                        // A growing or shrinking surface cuts its content at its own edge.
                        let surface = pieces.iter().find(|p| {
                            matches!(kind, OverlayKind::Popover | OverlayKind::Menu)
                                && p.part.name == "panel"
                        });
                        let (inside, around): (Vec<Piece>, Vec<Piece>) = pieces
                            .iter()
                            .cloned()
                            .partition(|p| surface.is_some() && !AROUND.contains(&p.part.name));
                        paint_pieces(&around, &palette, clip, 2., window, cx);
                        if let Some(surface) = surface {
                            let b = surface.part.bounds;
                            let clip = Bounds::new(
                                point(px(b.origin.x / s), px(b.origin.y / s)),
                                size(px(b.size.width / s), px(b.size.height / s)),
                            );
                            paint_pieces(&inside, &palette, clip, 2., window, cx);
                        }
                        if let Some(hook) = &on_parts {
                            let parts: Vec<Part> = pieces.iter().map(|p| p.part.clone()).collect();
                            hook(&parts, window, cx);
                        }
                        if model.moving() && matches!(paint_state.read(cx).clock, Clock::Live(_)) {
                            window.request_animation_frame();
                        }
                        let along = move |p: Point<Pixels>| f32::from(p.x - bounds.origin.x);
                        let hit_of = move |p: Point<Pixels>| {
                            let (x, y) = (f32::from(p.x) * s, f32::from(p.y) * s);
                            pieces
                                .iter()
                                .rev()
                                .filter(|q| q.part.opacity > 0.5)
                                .find(|q| {
                                    let b = q.part.bounds;
                                    q.hit.is_some()
                                        && x >= b.origin.x
                                        && x < b.origin.x + b.size.width
                                        && y >= b.origin.y
                                        && y < b.origin.y + b.size.height
                                })
                                .and_then(|q| q.hit)
                        };
                        let drags = kind == OverlayKind::Drawer;
                        let down = paint_state.clone();
                        let outside = paint_state.clone();
                        let (over_down, over_move) = (over.clone(), over);
                        let hit_down = hit_of.clone();
                        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                            if phase.bubble()
                                && event.button == MouseButton::Left
                                && over_down(window)
                            {
                                let hit = hit_down(event.position);
                                down.update(cx, |s, cx| {
                                    window.focus(&s.focus, cx);
                                    let open = s.model.open();
                                    let input = if drags
                                        && matches!(hit, Some(Hit::Edge | Hit::Scrim | Hit::Panel))
                                    {
                                        s.held = true;
                                        Some(Input::Press(along(event.position)))
                                    } else {
                                        pointer(kind, hit, open)
                                    };
                                    if let Some(input) = input {
                                        s.input_in(input, window, cx);
                                    }
                                });
                            } else if phase.bubble()
                                && event.button == MouseButton::Left
                                && matches!(kind, OverlayKind::Popover | OverlayKind::Menu)
                            {
                                // A press outside the widget closes a floating surface.
                                outside.update(cx, |s, cx| {
                                    if s.model.open() {
                                        s.input(Input::Open(false), cx);
                                    }
                                });
                            }
                        });
                        let moves = paint_state.clone();
                        let hit_move = hit_of;
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                            if !phase.bubble() {
                                return;
                            }
                            moves.update(cx, |s, cx| {
                                if s.held {
                                    s.input(Input::Move(along(event.position)), cx);
                                } else if s.model.open()
                                    && matches!(kind, OverlayKind::Menu | OverlayKind::Drawer)
                                {
                                    let over = over_move(window);
                                    let item = match hit_move(event.position) {
                                        Some(Hit::Item(i)) if over => Some(i),
                                        Some(_) | None => None,
                                    };
                                    s.input(Input::Hover(item), cx);
                                }
                            });
                        });
                        let up = paint_state.clone();
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                            if phase.bubble() && event.button == MouseButton::Left {
                                up.update(cx, |s, cx| {
                                    if s.held {
                                        s.held = false;
                                        s.input(Input::Release, cx);
                                    }
                                });
                            }
                        });
                        let Some(range) = model.scroll_range() else {
                            return;
                        };
                        let at = paint_state.read(cx).scroll_at;
                        note_vertical_scroll_room(&hitbox, move || (px(-at), px(range)), window);
                        let scroll = paint_state.clone();
                        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                            if phase.bubble() && hitbox.is_hovered(window) {
                                let dy = f32::from(
                                    event.delta.pixel_delta(px(16.), hitbox.bounds.size).y,
                                );
                                scroll.update(cx, |s, cx| {
                                    let to = (s.scroll_at - dy).clamp(0., range);
                                    // At its end the scroll is for what holds the bar.
                                    if to != s.scroll_at {
                                        s.scroll_at = to;
                                        s.input(Input::Scroll(to), cx);
                                        cx.stop_propagation();
                                    }
                                });
                            }
                        });
                    },
                )
                .size_full();
                // An app's menu floats while its surface shows, trigger and surface together: one grows out of the other.
                match lifted {
                    true => deferred(div().absolute().inset_0().child(canvas))
                        .with_priority(crate::popup::POPUP_PRIORITY)
                        .into_any_element(),
                    false => canvas.into_any_element(),
                }
            })
    }
}

// Re-exports the widgets' models so the dispatch above and the harness name them from one place.
pub use crate::app_bar::elastic::{AppBarMetrics, AppBarModel, AppBarTokens, AppBarTuning};
pub use crate::bottom_app_bar::elastic::{
    BottomAppBarMetrics, BottomAppBarModel, BottomAppBarTokens, BottomAppBarTuning,
};
pub use crate::dialog::elastic::{DialogMetrics, DialogModel, DialogTokens, DialogTuning};
pub use crate::floating_toolbar::elastic::{
    ToolbarMetrics, ToolbarModel, ToolbarTokens, ToolbarTuning,
};
pub use crate::menu::elastic::{MenuMetrics, MenuModel, MenuTokens, MenuTuning};
pub use crate::navigation_drawer::elastic::{
    DrawerMetrics, DrawerModel, DrawerTokens, DrawerTuning,
};
pub use crate::popover::elastic::{PopoverMetrics, PopoverModel, PopoverTokens, PopoverTuning};
pub use crate::tab_bar::elastic::{TabBarMetrics, TabBarModel, TabBarTokens, TabBarTuning};
pub use crate::tabs::elastic::{TabsMetrics, TabsModel, TabsTokens, TabsTuning};

/// A spring's rest test, shared by the widgets that follow a finger.
pub fn at_rest(s: &SpringState, at: f32) -> bool {
    s.v == 0. && s.x == at
}

/// One step of a critically damped follower toward `to` (the widgets' detail springs).
pub fn follow(s: &mut SpringState, to: f32, spring: (f32, f32), dt: f32) {
    spring_step(s, to, spring.0, spring.1, dt);
}

/// The rubber band past an end (the owner's `band`): overshoot `d` asymptotes to `k`.
pub fn banded(d: f32, k: f32) -> f32 {
    band(d, k)
}

/// A geometry row (shared constructor for the widgets' tables).
#[allow(clippy::too_many_arguments)]
pub(crate) const fn row(
    part: &'static str,
    name: &'static str,
    value: f32,
    formula: &'static str,
    reason: &'static str,
    when: When,
    measure: Measure,
) -> Rule {
    rule(part, name, value, formula, reason, when, measure).tol(0.5)
}

// ───────────────────────────── instance overrides and live feel ─────────────────────────────

/// One widget's sizes, for an instance override (`.metrics(..)` on the element). Precedence: instance > theme >
/// derived default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OverlayMetrics {
    /// See [`PopoverMetrics`].
    Popover(PopoverMetrics),
    /// See [`MenuMetrics`].
    Menu(MenuMetrics),
    /// See [`DialogMetrics`].
    Dialog(DialogMetrics),
    /// See [`TabsMetrics`].
    Tabs(TabsMetrics),
    /// See [`TabBarMetrics`].
    TabBar(TabBarMetrics),
    /// See [`AppBarMetrics`].
    AppBar(AppBarMetrics),
    /// See [`BottomAppBarMetrics`].
    BottomAppBar(BottomAppBarMetrics),
    /// See [`DrawerMetrics`].
    Drawer(DrawerMetrics),
    /// See [`ToolbarMetrics`].
    FloatingToolbar(ToolbarMetrics),
}

/// One widget's feel, for an instance override (`.tuning(..)` on the element).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OverlayTuning {
    /// See [`PopoverTuning`].
    Popover(PopoverTuning),
    /// See [`MenuTuning`].
    Menu(MenuTuning),
    /// See [`DialogTuning`].
    Dialog(DialogTuning),
    /// See [`TabsTuning`].
    Tabs(TabsTuning),
    /// See [`TabBarTuning`].
    TabBar(TabBarTuning),
    /// See [`AppBarTuning`].
    AppBar(AppBarTuning),
    /// See [`BottomAppBarTuning`].
    BottomAppBar(BottomAppBarTuning),
    /// See [`DrawerTuning`].
    Drawer(DrawerTuning),
    /// See [`ToolbarTuning`].
    FloatingToolbar(ToolbarTuning),
}

macro_rules! convert {
    ($($variant:ident: $m:ty, $t:ty;)*) => {$(
        impl From<$m> for OverlayMetrics { fn from(v: $m) -> Self { Self::$variant(v) } }
        impl From<$t> for OverlayTuning { fn from(v: $t) -> Self { Self::$variant(v) } }
    )*};
}
convert! {
    Popover: PopoverMetrics, PopoverTuning;
    Menu: MenuMetrics, MenuTuning;
    Dialog: DialogMetrics, DialogTuning;
    Tabs: TabsMetrics, TabsTuning;
    TabBar: TabBarMetrics, TabBarTuning;
    AppBar: AppBarMetrics, AppBarTuning;
    BottomAppBar: BottomAppBarMetrics, BottomAppBarTuning;
    Drawer: DrawerMetrics, DrawerTuning;
    FloatingToolbar: ToolbarMetrics, ToolbarTuning;
}

impl OverlayModel {
    /// Takes an instance's sizes (a value for another widget is ignored: `new` made the matching body).
    pub fn set_metrics(&mut self, metrics: OverlayMetrics) {
        match (&mut self.body, metrics) {
            (Body::Popover(m), OverlayMetrics::Popover(v)) => m.metrics = v,
            (Body::Menu(m), OverlayMetrics::Menu(v)) => m.metrics = v,
            (Body::Dialog(m), OverlayMetrics::Dialog(v)) => m.metrics = v,
            (Body::Tabs(m), OverlayMetrics::Tabs(v)) => m.metrics = v,
            (Body::TabBar(m), OverlayMetrics::TabBar(v)) => m.metrics = v,
            (Body::AppBar(m), OverlayMetrics::AppBar(v)) => m.metrics = v,
            (Body::BottomAppBar(m), OverlayMetrics::BottomAppBar(v)) => m.metrics = v,
            (Body::Drawer(m), OverlayMetrics::Drawer(v)) => m.metrics = v,
            (Body::FloatingToolbar(m), OverlayMetrics::FloatingToolbar(v)) => m.metrics = v,
            (_, _) => {}
        }
    }

    /// Brings this widget's sizes to the system's text size.
    fn follow_text_scale(&mut self, cx: &App) {
        match &mut self.body {
            Body::Popover(m) => m.metrics = m.metrics.at_text_scale(cx),
            Body::Menu(m) => m.metrics = m.metrics.at_text_scale(cx),
            Body::Dialog(m) => m.metrics = m.metrics.at_text_scale(cx),
            Body::Tabs(m) => m.metrics = m.metrics.at_text_scale(cx),
            Body::TabBar(m) => m.metrics = m.metrics.at_text_scale(cx),
            Body::AppBar(m) => m.metrics = m.metrics.at_text_scale(cx),
            Body::BottomAppBar(_) => {}
            Body::Drawer(m) => m.metrics = m.metrics.at_text_scale(cx),
            Body::FloatingToolbar(m) => m.metrics = m.metrics.at_text_scale(cx),
        }
    }

    /// Takes an instance's feel (a value for another widget is ignored).
    pub fn set_tuning(&mut self, tuning: OverlayTuning) {
        match (&mut self.body, tuning) {
            (Body::Popover(m), OverlayTuning::Popover(v)) => m.tuning = v,
            (Body::Menu(m), OverlayTuning::Menu(v)) => m.tuning = v,
            (Body::Dialog(m), OverlayTuning::Dialog(v)) => m.tuning = v,
            (Body::Tabs(m), OverlayTuning::Tabs(v)) => m.tuning = v,
            (Body::TabBar(m), OverlayTuning::TabBar(v)) => m.tuning = v,
            (Body::AppBar(m), OverlayTuning::AppBar(v)) => m.tuning = v,
            (Body::BottomAppBar(m), OverlayTuning::BottomAppBar(v)) => m.tuning = v,
            (Body::Drawer(m), OverlayTuning::Drawer(v)) => m.tuning = v,
            (Body::FloatingToolbar(m), OverlayTuning::FloatingToolbar(v)) => m.tuning = v,
            (_, _) => {}
        }
    }

    /// The feel as set.
    pub fn tuning_of(&self) -> OverlayTuning {
        match &self.body {
            Body::Popover(m) => m.tuning.into(),
            Body::Menu(m) => m.tuning.into(),
            Body::Dialog(m) => m.tuning.into(),
            Body::Tabs(m) => m.tuning.into(),
            Body::TabBar(m) => m.tuning.into(),
            Body::AppBar(m) => m.tuning.into(),
            Body::BottomAppBar(m) => m.tuning.into(),
            Body::Drawer(m) => m.tuning.into(),
            Body::FloatingToolbar(m) => m.tuning.into(),
        }
    }

    /// Every number of the feel, named, for the harness's live rows (the order is stable per widget).
    pub fn feel(&mut self) -> Vec<(&'static str, &mut f32)> {
        fn presence(p: &mut PresenceTuning) -> Vec<(&'static str, &mut f32)> {
            vec![
                ("enter s", &mut p.enter),
                ("exit s", &mut p.exit),
                ("detail in s", &mut p.detail_in),
                ("detail out s", &mut p.detail_out),
                ("detail delay s", &mut p.delay),
                ("stagger s", &mut p.stagger),
            ]
        }
        match &mut self.body {
            Body::Popover(m) => presence(&mut m.tuning.presence),
            Body::Menu(m) => presence(&mut m.tuning.presence),
            Body::BottomAppBar(m) => {
                let mut v = presence(&mut m.tuning.presence);
                v.push(("morph s", &mut m.tuning.morph));
                v
            }
            Body::FloatingToolbar(m) => presence(&mut m.tuning.presence),
            Body::Dialog(m) => {
                let mut v = presence(&mut m.tuning.presence);
                v.push(("scrim in s", &mut m.tuning.scrim_in));
                v.push(("scrim out s", &mut m.tuning.scrim_out));
                v
            }
            Body::Tabs(m) => vec![
                ("lead s", &mut m.tuning.lead),
                ("trail s", &mut m.tuning.trail),
                ("swap s", &mut m.tuning.swap),
            ],
            Body::TabBar(m) => vec![
                ("lead s", &mut m.tuning.lead),
                ("trail s", &mut m.tuning.trail),
            ],
            Body::AppBar(m) => vec![
                ("title k", &mut m.tuning.detail.0),
                ("title c", &mut m.tuning.detail.1),
                ("morph s", &mut m.tuning.morph),
            ],
            Body::Drawer(m) => vec![
                ("open k", &mut m.tuning.open.0),
                ("open c", &mut m.tuning.open.1),
                ("close k", &mut m.tuning.close.0),
                ("close c", &mut m.tuning.close.1),
                ("fling px/s", &mut m.tuning.fling),
                ("slop px", &mut m.tuning.slop),
            ],
        }
    }
}
