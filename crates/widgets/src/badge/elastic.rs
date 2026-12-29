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
    Grid, Live, Measure, Motion, Part, Rule, Side, Timed, When, cap_box, contrast, dev, even,
    even_const, fill_part, frame_of, keep_moving, paint_cap, paint_named, rule, shape, spring_for,
    steps, tol_half,
};
use crate::text_scale::AtTextScale as _;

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
    /// Least cells the box holds: 1, so it is as wide as its count (16, 24, 32 for 1, 2 and 3 cells). 3 keeps one width
    /// up to "99+".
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
            cells: 1.,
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
            "badge",
            "height",
            m.height,
            "even(font · √2) = even(16.97)",
            "A line box (1.3–1.5 band) on an even pixel; Material's badge `largeSize` is 16. Not a touch target (WCAG 2.5.8 exempts a non-interactive label).",
            When::Shown,
            Measure::Height("badge"),
        ),
        rule(
            "badge",
            "width",
            m.height.max(even_const(m.cells * m.digit + 2. * m.pad)),
            "max(h, even(cells · digit + 2 · pad)) = 16, 24, 32",
            "As wide as its count: a circle at one digit, one cell more at each step to \"99+\". It grows with the roll's spring about its centre.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "badge",
            "slot constant across phases",
            0.,
            "the slot's w, h identical in every frame",
            "The capsule grows inside its slot, about the slot's centre: nothing beside the badge moves.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "badge",
            "radius",
            m.height / 2.,
            "r = h / 2",
            "A real capsule: a circle at one digit that stretches with the count (owner's Avoid #1 allows what the thing really is). Avoid #8: no border.",
            When::Shown,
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
            "cap_cy − badge_cy = 0 (±0.5)",
            "Optical centring on the cap height (digits are cap-height), not the line box, as the Button: the baseline lands on a whole pixel half a cap below the centre line.",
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
            "hidden at 0",
            0.,
            "shows nothing at 0 unless show_zero; the capsule shrinks to its centre",
            "The owner's count-badge convention (badge.rs hides at 0). It shrinks out to its centre and grows back with the roll's spring, so it never pops; `show_zero` (default false) keeps it.",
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
    ])
}

/// Whether `rule` holds now.
pub fn applies(rule: &Rule, model: &BadgeModel) -> bool {
    match rule.when {
        When::Always => true,
        // The box is full height whenever the badge is fully shown (it shrinks out only at 0).
        When::Shown => model.vis.x >= 0.999,
        When::Rest | When::RestAtMin | When::RestAtMax | When::Spec => false,
    }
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
    /// Whether 0 is shown (default false: a badge at 0 shrinks out).
    pub show_zero: bool,
    /// The capsule's presence: 1 shown, 0 shrunk out to its centre.
    pub vis: SpringState,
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
            show_zero: false,
            vis: rest(f32::from(u8::from(count > 0))),
        }
    }

    fn targets(&self) -> (f32, f32, f32, f32) {
        (
            self.count.min(MAX) as f32,
            digits(self.count),
            f32::from(u8::from(self.count > MAX)),
            f32::from(u8::from(self.count > 0 || self.show_zero)),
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
        let ((number_to, columns_to, plus_to, vis_to), (k, c)) = (self.targets(), self.tuning.roll);
        let (mut time, mut number, mut columns, mut plus, mut vis) =
            (self.time, self.number, self.columns, self.plus, self.vis);
        steps(&mut time, t, |dt| {
            spring_step(&mut number, number_to, k, c, dt);
            spring_step(&mut columns, columns_to, k, c, dt);
            spring_step(&mut plus, plus_to, k, c, dt);
            spring_step(&mut vis, vis_to, k, c, dt);
        });
        (self.time, self.number, self.columns, self.plus, self.vis) =
            (time, number, columns, plus, vis);
    }

    fn apply(&mut self, timed: Timed<BadgeInput>) {
        self.advance_to(timed.t);
        match timed.input {
            BadgeInput::Set(count) => self.count = count,
        }
    }

    fn moving(&self) -> bool {
        let (n, c, p, v) = self.targets();
        let rest = |s: &SpringState, at: f32| s.v == 0. && s.x == at;
        !(rest(&self.number, n)
            && rest(&self.columns, c)
            && rest(&self.plus, p)
            && rest(&self.vis, v))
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
    /// The font's cap height at the label size, logical px.
    pub cap: f32,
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
    /// The cap height, device px (each digit's box is this tall).
    pub cap: f32,
    /// The capsule's presence, 0..=1.
    pub vis: f32,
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
    let w = even(m.cells.max(cols) * cw + 2. * pad).max(h);
    let slot = even(frame.slot * s);
    let left = ox + (slot - w) / 2.;
    let centre = left + w / 2.;
    let vis = model.vis.x.clamp(0., 1.);
    let (cap_top, cap_h) = cap_box(oy + h / 2., frame.cap, s);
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
                    y: cap_top + offset * h,
                    alpha: alpha * vis,
                });
            }
        }
    }
    let side = even(cw);
    // The capsule shrinks to its centre as `vis` falls: even sizes about the same whole-pixel centre.
    let (sw, sh) = (even(w * vis), even(h * vis));
    Layout {
        badge: Bounds::new(point(centre - sw / 2., oy + (h - sh) / 2.), size(sw, sh)),
        text: Bounds::new(
            point(centre - cols * cw / 2., cap_top),
            size(cols * cw, cap_h),
        ),
        glyphs,
        plus: (
            Bounds::new(
                point(right - cw + (cw - side) / 2., oy + (h - side) / 2.),
                size(side, side),
            ),
            plus * vis,
        ),
        cap: cap_h,
        vis,
    }
}

/// The parts, device px.
pub fn badge_parts(model: &BadgeModel, frame: &Frame) -> Vec<Part> {
    let l = layout(model, frame);
    vec![
        Part {
            name: "badge",
            bounds: l.badge,
            opacity: f32::from(u8::from(l.vis > 0.)),
        },
        Part {
            name: "text",
            bounds: l.text,
            opacity: f32::from(u8::from(l.vis > 0.)),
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
    show_zero: bool,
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
            show_zero: false,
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

    /// Shows the badge at 0 too (default false: at 0 it shrinks out to its centre).
    pub fn show_zero(mut self, show: bool) -> Self {
        self.show_zero = show;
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
        let metrics = self.metrics.unwrap_or(tokens.metrics).at_text_scale(cx);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        let show_zero = self.show_zero;
        state.update(cx, |s, _| {
            s.model.tuning = tuning;
            s.model.show_zero = show_zero;
        });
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
            // It hugs its count: siblings never squeeze its box under what it paints.
            .flex_none()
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
                            cap: crate::feedback::cap_height(window, cx, metrics.font),
                            scale: s,
                            metrics,
                        };
                        let l = layout(&model, &frame);
                        if l.vis > 0. {
                            fill_part(window, &l.badge, s, l.badge.size.height / 2., paints.fill);
                        }
                        let mask = ContentMask::rect(Bounds::new(
                            point(px(l.badge.origin.x / s), px(l.badge.origin.y / s)),
                            size(px(l.badge.size.width / s), px(l.badge.size.height / s)),
                        ));
                        window.with_content_mask(Some(mask), |window| {
                            for g in &l.glyphs {
                                let mut ink = paints.ink;
                                ink.a *= g.alpha;
                                let line = shape(window, cx, &g.ch.to_string(), metrics.font, ink);
                                // Centred in its cell: a tabular digit's ink is not its advance.
                                let cell = dev(metrics.digit * s);
                                let dx = (cell - f32::from(line.width) * s) / 2.;
                                let b = Bounds::new(point(g.x + dx, g.y), size(cell, l.cap));
                                paint_cap(window, cx, &line, &b, s);
                            }
                            let (plus, presence) = l.plus;
                            if presence > 0.001 {
                                let mut ink = paints.ink;
                                ink.a *= presence;
                                paint_named(window, cx, "plus", &plus, s, ink);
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
