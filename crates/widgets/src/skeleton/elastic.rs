// Written for Parallax to the owner's baseline (the owner's design has no skeleton). The pulse replaces the usual
// shimmer: Avoid #19 forbids gradient backgrounds, and a shimmer is a moving gradient. A hard-edged moving band (a
// "solid-role sweep") would be a second, busy motion on the page, so the whole placeholder breathes between two solid
// roles instead: calm, no direction to follow, and it costs one colour mix per frame.

//! The generic skeleton: placeholder shapes (an avatar and two text lines) in solid theme roles, pulsing between two
//! of them; when the content arrives they melt into the surface ([`SkeletonInput::Loaded`]).

use std::f32::consts::TAU;

use gpui::{
    App, Bounds, Entity, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Point,
    RenderOnce, Role, StatefulInteractiveElement as _, Styled as _, Window, canvas, div, px,
};

use crate::ActiveTheme as _;
use crate::feedback::{
    EXIT_RATIO, Eased, Grid, Live, Measure, Motion, Part, Rule, Side, Timed, When, contrast, dev,
    even, even_const, fill_box, frame_of, keep_moving, mix, rect, rule, tol_half, union,
};
use crate::sizing::step;
use crate::text_scale::AtTextScale as _;

/// The base numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkeletonBase {
    /// The shared grid.
    pub grid: Grid,
    /// Text size the lines stand in for, px (the owner's 14).
    pub font: f32,
    /// The pulse's period, s.
    pub period: f32,
    /// The shorter line's share of the longer: 1/φ.
    pub short: f32,
}

impl SkeletonBase {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        grid: Grid::DEFAULT,
        font: 14.,
        period: 1.5,
        short: 1. / std::f32::consts::GOLDEN_RATIO,
    };
}

impl Default for SkeletonBase {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Sizes, logical px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkeletonMetrics {
    /// The base numbers.
    pub base: SkeletonBase,
    /// The avatar's diameter: the avatar's own, 20u = 40.
    pub avatar: f32,
    /// A text line's height: the font size, 14.
    pub line_h: f32,
    /// The distance from one line's top to the next: even(font·√2) = 20, a real text line's pitch.
    pub pitch: f32,
    /// The gap between the avatar and the lines: 12.
    pub gap: f32,
    /// A line's corner radius: u = 2.
    pub radius: f32,
}

impl SkeletonMetrics {
    /// Every size from `b`.
    pub const fn derive(b: SkeletonBase) -> Self {
        Self {
            base: b,
            avatar: step(20., b.grid.u, b.grid.target),
            line_h: b.font,
            pitch: even_const(b.font * b.grid.line),
            gap: (b.grid.target - even_const(b.font * b.grid.line)) / 2.,
            radius: b.grid.u,
        }
    }

    /// The owner's design.
    pub const DESIGN: Self = Self::derive(SkeletonBase::DEFAULT);

    /// The two lines' block height: pitch + line_h.
    pub fn lines_h(&self) -> f32 {
        self.pitch + self.line_h
    }
}

impl Default for SkeletonMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkeletonTuning {
    /// The pulse's period, s.
    pub period: f32,
    /// The melt into the surface when loaded, s: the exit, 20% under the enter.
    pub melt: f64,
    /// The return, s.
    pub back: f64,
}

impl SkeletonTuning {
    /// The feel from `m`.
    pub fn derive(m: &SkeletonMetrics) -> Self {
        let medium = f64::from(m.base.grid.medium);
        Self {
            period: m.base.period,
            melt: medium * EXIT_RATIO,
            back: medium,
        }
    }

    /// The calmer feel.
    pub fn calm() -> Self {
        Self::derive(&SkeletonMetrics::DESIGN)
    }
}

impl Default for SkeletonTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The theme's defaults (`theme.parts.elastic_skeleton`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticSkeletonTokens {
    /// Sizes.
    pub metrics: SkeletonMetrics,
    /// The feel.
    pub tuning: SkeletonTuning,
}

/// The geometry table.
pub fn geometry(m: &SkeletonMetrics, t: &SkeletonTuning) -> Vec<Rule> {
    let g = &m.base.grid;
    tol_half(vec![
        rule(
            "base",
            "u (grid unit)",
            g.u,
            "u = 2",
            "Pixel grid: an even unit puts half of any multiple on a whole pixel at 1x.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "avatar",
            "avatar",
            m.avatar,
            "d = 20u, the avatar's",
            "The size of a list row's leading image: the touch-target square. A real circle (not a squircle, Avoid #16).",
            When::Always,
            Measure::Width("avatar"),
        ),
        rule(
            "avatar",
            "avatar radius",
            m.avatar / 2.,
            "r = d / 2",
            "A circle.",
            When::Always,
            Measure::Radius("avatar"),
        ),
        rule(
            "line1",
            "line height",
            m.line_h,
            "h = font = 14",
            "The ink of a 14 px text line is about its em; the placeholder stands where the text will.",
            When::Always,
            Measure::Height("line1"),
        ),
        rule(
            "line1",
            "line pitch",
            m.pitch,
            "even(font · √2) = 20",
            "A real line box (1.3–1.5 band), so the text that replaces the lines does not move.",
            When::Always,
            Measure::Distance(("line1", Side::Top), ("line2", Side::Top)),
        ),
        rule(
            "line1",
            "gap to the avatar",
            m.gap,
            "(T − pitch) / 2 = 12",
            "The row inset used by the banner: one spacing rhythm.",
            When::Always,
            Measure::Distance(("avatar", Side::Right), ("line1", Side::Left)),
        ),
        rule(
            "line1",
            "lines centred on avatar",
            0.,
            "lines_cy − avatar_cy = 0",
            "One centre line for the row.",
            When::Always,
            Measure::Distance(("avatar", Side::CentreY), ("lines", Side::CentreY)),
        ),
        rule(
            "line2",
            "second line's length",
            m.base.short,
            "w2 = w1 / φ",
            "The last line of a paragraph is shorter; the golden ratio says how much.",
            When::Always,
            Measure::None,
        ),
        rule(
            "line1",
            "line radius",
            m.radius,
            "r = u",
            "Small and equal: text lines are not pills (Avoid #1).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "pulse period",
            t.period,
            "1.5 s",
            "Slow enough to be calm (0.67 Hz, far from the 3 Hz photosensitivity band, WCAG 2.3.1), fast enough to read as alive; the wave is a cosine, so it has no edges.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "no gradient",
            0.,
            "two solid roles, mixed in sRGB",
            "Owner's Avoid #19 (no gradient backgrounds): a sweep would need a gradient edge. The pulse mixes two solid roles over time instead, the same colour on every shape. Avoid #7: roles, not opacity.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "melt",
            t.melt as f32,
            "0.8 · 0.3 s",
            "Exit 20% faster than the enter (Encouraged #1); the colour melts into the surface, nothing is removed abruptly.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "return",
            t.back as f32,
            "0.3 s",
            "Material medium duration, ease-out.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "colour",
            "contrast",
            1.,
            "pulse: muted ↔ the first of secondary, border that differs",
            "Placeholders are decorative (WCAG 1.4.11 exempts them), kept legible against the surface by two solid roles.",
            When::Spec,
            Measure::None,
        ),
    ])
}

/// Whether `rule` holds now.
pub fn applies(rule: &Rule, model: &SkeletonModel) -> bool {
    match rule.when {
        When::Always => model.shown(model.time) > 0.,
        When::Rest | When::RestAtMin | When::RestAtMax | When::Shown | When::Spec => false,
    }
}

/// One input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SkeletonInput {
    /// The content arrived (the placeholders melt) or is loading again (they return).
    Loaded(bool),
}

/// The skeleton's motion: how much is shown; the pulse is a function of the clock.
#[derive(Clone, Debug, PartialEq)]
pub struct SkeletonModel {
    /// The feel.
    pub tuning: SkeletonTuning,
    /// The clock time reached.
    pub time: f64,
    /// 1 shown, 0 melted into the surface.
    pub presence: Eased,
    /// Whether the content has arrived.
    pub loaded: bool,
}

impl SkeletonModel {
    /// Loading, at time `t`.
    pub fn new(t: f64) -> Self {
        Self::at(false, t)
    }

    /// At rest loaded or loading.
    pub fn at(loaded: bool, t: f64) -> Self {
        Self {
            tuning: SkeletonTuning::calm(),
            time: t,
            presence: Eased::rest(f32::from(u8::from(!loaded))),
            loaded,
        }
    }

    /// How much of the placeholder is shown at `t`.
    pub fn shown(&self, t: f64) -> f32 {
        self.presence.frac(t)
    }

    /// The pulse's place at `t`, 0..=1: (1 − cos) / 2 over the period.
    pub fn pulse(&self, t: f64) -> f32 {
        let phase = (t % f64::from(self.tuning.period)) as f32 / self.tuning.period;
        (1. - (TAU * phase).cos()) / 2.
    }
}

impl Motion for SkeletonModel {
    type Input = SkeletonInput;

    fn time(&self) -> f64 {
        self.time
    }

    fn set_time(&mut self, t: f64) {
        self.time = t;
    }

    fn advance_to(&mut self, t: f64) {
        self.time = t.max(self.time);
    }

    fn apply(&mut self, timed: Timed<SkeletonInput>) {
        self.advance_to(timed.t);
        match timed.input {
            SkeletonInput::Loaded(loaded) if loaded != self.loaded => {
                self.loaded = loaded;
                let (to, dur) = if loaded {
                    (0., self.tuning.melt)
                } else {
                    (1., self.tuning.back)
                };
                self.presence.retarget(self.time, to, dur);
            }
            SkeletonInput::Loaded(_) => {}
        }
    }

    fn moving(&self) -> bool {
        !(self.loaded && self.presence.done(self.time))
    }
}

/// What [`skeleton_parts`] needs.
#[derive(Clone, Copy)]
pub struct Frame {
    /// The top-left, logical px.
    pub origin: Point<gpui::Pixels>,
    /// The row's width, logical px.
    pub width: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Sizes.
    pub metrics: SkeletonMetrics,
}

/// The parts, device px: the avatar, the two lines and their union.
pub fn skeleton_parts(_model: &SkeletonModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let m = frame.metrics;
    let (ox, oy) = (
        dev(f32::from(frame.origin.x) * s),
        dev(f32::from(frame.origin.y) * s),
    );
    let d = even(m.avatar * s);
    let (gap, lh, pitch) = (dev(m.gap * s), dev(m.line_h * s), even(m.pitch * s));
    let block = pitch + lh;
    let top = oy + ((d - block) / 2.).floor();
    let left = ox + d + gap;
    let w1 = dev(frame.width * s) - d - gap;
    let w2 = dev(w1 * m.base.short);
    let parts = vec![
        Part {
            name: "avatar",
            bounds: rect(ox, oy, d, d),
            opacity: 1.,
        },
        Part {
            name: "line1",
            bounds: rect(left, top, w1, lh),
            opacity: 1.,
        },
        Part {
            name: "line2",
            bounds: rect(left, top + pitch, w2, lh),
            opacity: 1.,
        },
    ];
    let lines = union(&parts, &["line1", "line2"]).map(|b| Part {
        name: "lines",
        bounds: b,
        opacity: 0.,
    });
    // "lines" is measured, not drawn (opacity 0 hides it from the painter but not from rules via `union`).
    let mut parts = parts;
    parts.extend(lines.map(|mut p| {
        p.opacity = 1.;
        p
    }));
    parts
}

/// The pulse's two roles and the surface they melt into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paints {
    /// The low end of the pulse.
    pub low: Hsla,
    /// The high end.
    pub high: Hsla,
    /// What the placeholders melt into.
    pub surface: Hsla,
}

impl Paints {
    /// From the theme.
    pub fn of(cx: &App) -> Self {
        let c = cx.theme().colors;
        let high = [c.secondary, c.border]
            .into_iter()
            .find(|h| contrast(*h, c.muted) >= 1.05)
            .unwrap_or(c.border);
        Self {
            low: c.muted,
            high,
            surface: c.surface,
        }
    }

    /// The colour at pulse place `p` with `shown` of the placeholder present.
    pub fn at(&self, p: f32, shown: f32) -> Hsla {
        mix(self.surface, mix(self.low, self.high, p), shown)
    }
}

type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The generic skeleton element: an avatar and two lines.
#[derive(IntoElement)]
pub struct ElasticSkeleton {
    state: Entity<Live<SkeletonModel>>,
    width: f32,
    metrics: Option<SkeletonMetrics>,
    tuning: Option<SkeletonTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticSkeleton {
    /// A skeleton row `width` px wide over `state`.
    pub fn new(state: &Entity<Live<SkeletonModel>>, width: f32) -> Self {
        Self {
            state: state.clone(),
            width,
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: SkeletonMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: SkeletonTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// Debug hook: every drawn part each paint.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticSkeleton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.elastic_skeleton;
        let metrics = self.metrics.unwrap_or(tokens.metrics).at_text_scale(cx);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, _| s.model.tuning = tuning);
        let (width, on_parts) = (self.width, self.on_parts);
        div()
            .id(("elastic-skeleton", state.entity_id()))
            // A busy, unlabelled placeholder: screen readers hear that content is loading.
            .role(Role::Group)
            .aria_busy(!state.read(cx).model.loaded)
            .w(px(width))
            .h(px(metrics.avatar))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds: Bounds<gpui::Pixels>, _, window, cx| {
                        let s = window.scale_factor();
                        let (model, disabled) = frame_of(&state, cx);
                        let paints = Paints::of(cx);
                        let colour = if disabled {
                            paints.low
                        } else {
                            paints.at(model.pulse(model.time), model.shown(model.time))
                        };
                        let frame = Frame {
                            origin: bounds.origin,
                            width,
                            scale: s,
                            metrics,
                        };
                        let parts = skeleton_parts(&model, &frame);
                        for part in &parts {
                            let r = match part.name {
                                "avatar" => part.bounds.size.height / 2.,
                                "line1" | "line2" => dev(metrics.radius * s),
                                _ => continue,
                            };
                            fill_box(window, &cx.theme().radius, &part.bounds, s, r, colour);
                        }
                        if let Some(hook) = &on_parts {
                            hook(&parts, window, cx);
                        }
                        keep_moving(&model, state.read(cx).clock, window);
                    },
                )
                .size_full(),
            )
    }
}
