// Count cap ("99+") from longbridge/gpui-kit crates/component/src/badge.rs @ 57db94a and Flutter's `Badge.count`
// `maxCount` (badge.dart @ 3.50.1), as badge.rs. Written for Parallax to the owner's baseline. Changed from badge.rs:
// the number rolls like an odometer instead of fading, the capsule's width follows the digits with a spring (a circle
// at one digit), digits are tabular so every column is one width.
// Dropped: the dot variant and corner anchoring (badge.rs keeps them; this is the badge itself), hiding at 0 (shows 0).

//! The generic count badge: a capsule showing a number; when the number changes its digits roll and the capsule
//! grows or shrinks about its centre ([`BadgeModel`]).

use gpui::{
    App, Bounds, ContentMask, Entity, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, canvas, div, point, px, size,
};
use parallax_motion::touch_physics::{SpringState, spring_step};

use crate::ActiveTheme as _;
use crate::feedback::{
    Grid, Live, Measure, Motion, Part, Rule, Side, Timed, When, contrast, dev, even, even_const,
    fill_part, frame_of, keep_moving, paint_line, rule, shape, spring_for, steps,
};
use crate::icons::feedback::{PLUS, paint as paint_icon};

/// The largest count shown as digits: two columns; more shows "99+" (Flutter's `maxCount` as gpui-kit's `max`).
pub const MAX: u32 = 99;

/// The base numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BadgeBase {
    /// The shared grid.
    pub grid: Grid,
    /// Label size, px (a caption: Material's badge label is 11–12).
    pub font: f32,
    /// The roll's damping ratio.
    pub roll_zeta: f32,
}

impl BadgeBase {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        grid: Grid::DEFAULT,
        font: 12.,
        roll_zeta: 1.,
    };
}

impl Default for BadgeBase {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Sizes, logical px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BadgeMetrics {
    /// The base numbers.
    pub base: BadgeBase,
    /// Label size: 12.
    pub font: f32,
    /// Height: even(font · √2) = 16 (Material's `largeSize`).
    pub height: f32,
    /// Side padding of the digits: 2u = 4.
    pub pad: f32,
    /// The "+" mark's stroke: font / 8 = 1.5.
    pub plus_stroke: f32,
    /// One digit's cell, px: even(font · 0.6) = 8 (a tabular digit is about 0.6 em wide); every digit is centred in it.
    pub digit: f32,
    /// Cells the box holds: 3, the widest phase ("99+").
    pub cells: f32,
}

impl BadgeMetrics {
    /// Every size from `b`.
    pub const fn derive(b: BadgeBase) -> Self {
        Self {
            base: b,
            font: b.font,
            height: even_const(b.font * b.grid.line),
            pad: 2. * b.grid.u,
            plus_stroke: b.font / 8.,
            digit: even_const(b.font * 0.6),
            cells: 3.,
        }
    }

    /// The owner's design.
    pub const DESIGN: Self = Self::derive(BadgeBase::DEFAULT);
}

impl Default for BadgeMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BadgeTuning {
    /// The number's roll and the capsule's growth: (ω², 2ζω).
    pub roll: (f32, f32),
    /// The part of a digit's travel the carry into a higher column takes (the last tenth).
    pub carry: f32,
}

impl BadgeTuning {
    /// The feel from `m`.
    pub fn derive(m: &BadgeMetrics) -> Self {
        Self {
            roll: spring_for(m.base.roll_zeta, m.base.grid.medium),
            carry: 0.1,
        }
    }

    /// The calmer feel.
    pub fn calm() -> Self {
        Self::derive(&BadgeMetrics::DESIGN)
    }
}

impl Default for BadgeTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The theme's defaults (`theme.parts.elastic_badge`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticBadgeTokens {
    /// Sizes.
    pub metrics: BadgeMetrics,
    /// The feel.
    pub tuning: BadgeTuning,
}

/// The geometry table.
pub fn geometry(m: &BadgeMetrics, t: &BadgeTuning) -> Vec<Rule> {
    let g = &m.base.grid;
    vec![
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
            "badge",
            "height",
            m.height,
            "even(font · √2) = even(16.97)",
            "A line box (1.3–1.5 band) on an even pixel; Material's badge `largeSize` is 16. Not a touch target (WCAG 2.5.8 exempts a non-interactive label).",
            When::Always,
            Measure::Height("badge"),
        ),
        rule(
            "badge",
            "width",
            even_const(m.cells * m.digit + 2. * m.pad),
            "even(3 · digit + 2 · pad) = 32",
            "Owner's rule: a widget never changes size with its state. The box is sized once for the widest phase (\"99+\", three cells) and every count is centred inside it: no phase resizes it.",
            When::Always,
            Measure::Width("badge"),
        ),
        rule(
            "badge",
            "size constant across phases",
            0.,
            "w, h identical in every frame",
            "The count changes inside the fixed box; the rule above is checked in every recorded frame (red at 0.5 px).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "badge",
            "radius",
            m.height / 2.,
            "r = h / 2",
            "A real capsule: a circle at one digit that stretches with the count (owner's Avoid #1 allows what the thing really is). Avoid #8: no border.",
            When::Always,
            Measure::Radius("badge"),
        ),
        rule(
            "badge",
            "label",
            m.font,
            "font = 12",
            "A caption, two below the 14 px body; tabular digits (Avoid #17: numbers only, never a mono face), so no column jitters as digits roll.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "badge",
            "side padding",
            m.pad,
            "2u = 4",
            "Half the height's radius: the digits stay clear of the capsule's curve.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "badge",
            "digit cell",
            m.digit,
            "even(12 · 0.6) = 8",
            "A tabular digit is about 0.6 em; one cell per digit, so no column jitters as digits roll, and the glyph is centred in its cell.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "text",
            "digits centred across",
            0.,
            "text_cx − badge_cx = 0",
            "The digit block (columns × the tabular width) is centred in the capsule every frame, whatever its width.",
            When::Always,
            Measure::Distance(("badge", Side::CentreX), ("text", Side::CentreX)),
        ),
        rule(
            "text",
            "digits centred down",
            0.,
            "text_cy − badge_cy = 0",
            "One centre line: the digit row is the capsule's height, drawn as a line box centred on it. Optical centring of the numerals by cap height is the font's: not adjusted.",
            When::Always,
            Measure::Distance(("badge", Side::CentreY), ("text", Side::CentreY)),
        ),
        rule(
            "motion",
            "roll ζ",
            m.base.roll_zeta,
            "ζ = 1",
            "Owner's Encouraged #13: no bounce.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "roll time",
            g.medium,
            "t = 0.3 s; ω = 5.83/t",
            "Material medium duration. The number is one spring: it rolls the units, and the tens column turns only for the last tenth of the carry (odometer).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "roll spring",
            t.roll.0,
            "k = ω²",
            "From ζ and time.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "carry",
            t.carry,
            "0.1",
            "The tens column turns during the last 10% of the units' travel, so it moves with the carry, not before it.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "no teleport",
            0.,
            "digits crossfade and slide one row; 99+ fades its plus in",
            "A digit leaves up or down by one row while the next arrives; clipped to the capsule.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "colour",
            "contrast",
            g.text_contrast,
            "fill: status danger; text: its foreground, else the higher of background/foreground",
            "WCAG 1.4.3 text contrast 4.5:1, solid roles (Avoid #7). Disabled uses muted roles.",
            When::Spec,
            Measure::None,
        ),
    ]
}

/// Whether `rule` holds now.
pub fn applies(rule: &Rule, _model: &BadgeModel) -> bool {
    matches!(rule.when, When::Always)
}

/// One input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BadgeInput {
    /// The count changed.
    Set(u32),
}

/// The badge's motion: the rolling number, the capsule's width in columns and the plus.
#[derive(Clone, Debug, PartialEq)]
pub struct BadgeModel {
    /// The feel.
    pub tuning: BadgeTuning,
    /// The clock time reached.
    pub time: f64,
    /// The count.
    pub count: u32,
    /// The number shown, rolling toward `min(count, 99)`.
    pub number: SpringState,
    /// The digit columns' width in columns (1 or 2 and a fraction while it grows).
    pub columns: SpringState,
    /// The plus mark's presence, 0..=1.
    pub plus: SpringState,
}

/// The digit columns a count needs: 1 below 10, else 2.
pub fn digits(count: u32) -> f32 {
    if count.min(MAX) >= 10 { 2. } else { 1. }
}

impl BadgeModel {
    /// At rest showing `count` at time `t`.
    pub fn new(count: u32, t: f64) -> Self {
        let rest = |x| SpringState { x, v: 0. };
        Self {
            tuning: BadgeTuning::calm(),
            time: t,
            count,
            number: rest(count.min(MAX) as f32),
            columns: rest(digits(count)),
            plus: rest(f32::from(u8::from(count > MAX))),
        }
    }

    fn targets(&self) -> (f32, f32, f32) {
        (
            self.count.min(MAX) as f32,
            digits(self.count),
            f32::from(u8::from(self.count > MAX)),
        )
    }
}

impl Motion for BadgeModel {
    type Input = BadgeInput;

    fn time(&self) -> f64 {
        self.time
    }

    fn set_time(&mut self, t: f64) {
        self.time = t;
    }

    fn advance_to(&mut self, t: f64) {
        let ((number_to, columns_to, plus_to), (k, c)) = (self.targets(), self.tuning.roll);
        let (mut time, mut number, mut columns, mut plus) =
            (self.time, self.number, self.columns, self.plus);
        steps(&mut time, t, |dt| {
            spring_step(&mut number, number_to, k, c, dt);
            spring_step(&mut columns, columns_to, k, c, dt);
            spring_step(&mut plus, plus_to, k, c, dt);
        });
        (self.time, self.number, self.columns, self.plus) = (time, number, columns, plus);
    }

    fn apply(&mut self, timed: Timed<BadgeInput>) {
        self.advance_to(timed.t);
        match timed.input {
            BadgeInput::Set(count) => self.count = count,
        }
    }

    fn moving(&self) -> bool {
        let (n, c, p) = self.targets();
        let rest = |s: &SpringState, at: f32| s.v == 0. && s.x == at;
        !(rest(&self.number, n) && rest(&self.columns, c) && rest(&self.plus, p))
    }
}

/// One digit glyph to draw: the character, where (device px, its row's top-left), how visible.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    /// The digit.
    pub ch: char,
    /// Left edge, device px.
    pub x: f32,
    /// Top of its row, device px.
    pub y: f32,
    /// Visibility, 0..=1 (it fades as it leaves its row).
    pub alpha: f32,
}

/// What [`badge_parts`] needs besides the model.
#[derive(Clone, Copy)]
pub struct Frame {
    /// The stage slot's top-left, logical px.
    pub origin: Point<gpui::Pixels>,
    /// The stage slot's width, logical px: the badge is centred in it.
    pub slot: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Sizes.
    pub metrics: BadgeMetrics,
}

/// The geometry of the badge now, device px.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// The capsule.
    pub badge: Bounds<f32>,
    /// The digit block's box.
    pub text: Bounds<f32>,
    /// The digits to draw, rolling.
    pub glyphs: Vec<Glyph>,
    /// The plus mark's box and presence.
    pub plus: (Bounds<f32>, f32),
}

/// The layout of `model`: a pure function of the model and the frame.
pub fn layout(model: &BadgeModel, frame: &Frame) -> Layout {
    let s = frame.scale;
    let m = frame.metrics;
    let (ox, oy) = (
        dev(f32::from(frame.origin.x) * s),
        dev(f32::from(frame.origin.y) * s),
    );
    let (h, cw, pad) = (even(m.height * s), dev(m.digit * s), dev(m.pad * s));
    let cols = model.columns.x.max(1.) + model.plus.x.clamp(0., 1.);
    let w = even(m.cells * cw + 2. * pad);
    let slot = even(frame.slot * s);
    let left = ox + (slot - w) / 2.;
    let centre = left + w / 2.;
    let right = centre + cols * cw / 2.;
    let plus = model.plus.x.clamp(0., 1.);
    let digits_right = right - plus * cw;
    let n = model.number.x.clamp(0., MAX as f32);
    let tens_carry = model.tuning.carry;
    let mut glyphs = Vec::new();
    for k in 0..2u32 {
        let r = n / 10f32.powi(k as i32);
        let (d, f) = (r.floor() as u32, r.fract());
        let roll = if k == 0 {
            f
        } else {
            ((f - (1. - tens_carry)) / tens_carry).clamp(0., 1.)
        };
        // The tens column is blank while its digit is 0 (no leading zero).
        let rows = [
            (d % 10, -roll, 1. - roll, k == 1 && d == 0),
            ((d + 1) % 10, 1. - roll, roll, false),
        ];
        let x = dev(digits_right - (k + 1) as f32 * cw);
        for (digit, offset, alpha, blank) in rows {
            if !blank && alpha > 0. {
                let ch = char::from_digit(digit, 10).unwrap_or('0');
                glyphs.push(Glyph {
                    ch,
                    x,
                    y: oy + offset * h,
                    alpha,
                });
            }
        }
    }
    let side = even(cw);
    Layout {
        badge: Bounds::new(point(left, oy), size(w, h)),
        text: Bounds::new(point(centre - cols * cw / 2., oy), size(cols * cw, h)),
        glyphs,
        plus: (
            Bounds::new(
                point(right - cw + (cw - side) / 2., oy + (h - side) / 2.),
                size(side, side),
            ),
            plus,
        ),
    }
}

/// The parts, device px.
pub fn badge_parts(model: &BadgeModel, frame: &Frame) -> Vec<Part> {
    let l = layout(model, frame);
    vec![
        Part {
            name: "badge",
            bounds: l.badge,
            opacity: 1.,
        },
        Part {
            name: "text",
            bounds: l.text,
            opacity: 1.,
        },
    ]
}

/// The colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paints {
    /// The capsule.
    pub fill: Hsla,
    /// The digits.
    pub ink: Hsla,
}

impl Paints {
    /// From the theme's danger status row, enabled or disabled.
    pub fn of(cx: &App, disabled: bool, min_text: f32) -> Self {
        let c = cx.theme().colors;
        let row = cx.theme().feedback.status.danger;
        match disabled {
            false => Self {
                fill: row.fill,
                ink: if contrast(row.foreground, row.fill) >= min_text {
                    row.foreground
                } else {
                    crate::feedback::ink_on(cx, row.fill)
                },
            },
            true => Self {
                fill: c.muted,
                ink: c.muted_foreground,
            },
        }
    }
}

type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The generic count badge element.
#[derive(IntoElement)]
pub struct ElasticBadge {
    state: Entity<Live<BadgeModel>>,
    slot: f32,
    label: SharedString,
    metrics: Option<BadgeMetrics>,
    tuning: Option<BadgeTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticBadge {
    /// A badge over `state`, centred in a slot `slot` px wide.
    pub fn new(state: &Entity<Live<BadgeModel>>, slot: f32) -> Self {
        Self {
            state: state.clone(),
            slot,
            label: "Unread".into(),
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: BadgeMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: BadgeTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// What the count counts, for screen readers ("Unread" reads "Unread: 3").
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Debug hook: every drawn part each paint.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticBadge {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.elastic_badge;
        let metrics = self.metrics.unwrap_or(tokens.metrics);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, _| s.model.tuning = tuning);
        let (slot, on_parts) = (self.slot, self.on_parts);
        let count = state.read(cx).model.count;
        let text = if count > MAX {
            format!("{MAX}+")
        } else {
            count.to_string()
        };
        div()
            .id(("elastic-badge", state.entity_id()))
            .role(Role::Status)
            .aria_label(format!("{}: {text}", self.label))
            .w(px(slot))
            .h(px(metrics.height))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds: Bounds<gpui::Pixels>, _, window, cx| {
                        let s = window.scale_factor();
                        let (model, disabled) = frame_of(&state, cx);
                        let paints = Paints::of(cx, disabled, metrics.base.grid.text_contrast);
                        let frame = Frame {
                            origin: bounds.origin,
                            slot,
                            scale: s,
                            metrics,
                        };
                        let l = layout(&model, &frame);
                        fill_part(window, &l.badge, s, l.badge.size.height / 2., paints.fill);
                        let mask = ContentMask {
                            bounds: Bounds::new(
                                point(px(l.badge.origin.x / s), px(l.badge.origin.y / s)),
                                size(px(l.badge.size.width / s), px(l.badge.size.height / s)),
                            ),
                        };
                        let row = l.badge.size.height;
                        window.with_content_mask(Some(mask), |window| {
                            for g in &l.glyphs {
                                let mut ink = paints.ink;
                                ink.a *= g.alpha;
                                let line = shape(window, cx, &g.ch.to_string(), metrics.font, ink);
                                // Centred in its cell: a tabular digit's ink is not its advance.
                                let cell = dev(metrics.digit * s);
                                let dx = (cell - f32::from(line.width) * s) / 2.;
                                paint_line(window, cx, &line, point(g.x + dx, g.y), row, s);
                            }
                            let (plus, presence) = l.plus;
                            if presence > 0.001 {
                                let mut ink = paints.ink;
                                ink.a *= presence;
                                paint_icon(
                                    window,
                                    PLUS,
                                    plus.origin,
                                    plus.size.width,
                                    dev(metrics.plus_stroke * s).max(1.),
                                    s,
                                    ink,
                                );
                            }
                        });
                        if let Some(hook) = &on_parts {
                            hook(&badge_parts(&model, &frame), window, cx);
                        }
                        keep_moving(&model, state.read(cx).clock, window);
                    },
                )
                .size_full(),
            )
    }
}
