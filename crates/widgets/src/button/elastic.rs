// Ported from the owner's design: widgets.tsx `Publish` and ultra.css `.ur-publish*` (a filled button whose width
// follows its label, a 0.97 press, the label swapped by Overlap crossfade, an arrow that becomes a spinner, the
// spinner opening into a tick, a pulse once settled), morph.tsx `Morph` (one skeleton of two four-point strokes on a
// 24-unit grid, tweened from what is on screen) and `SpinCheck` (an arc riding a circle that opens along one stroke
// into a tick), touch-swap.tsx `Swap` (crossfade with drift; revived mid-exit, it turns back from where it is). Same
// names and constants where kept. Changed: every number derived for a 44 px target and the pixel grid
// ([`geometry`]); variants (filled, tonal, text) and icon-only; transitions are springs (ζ = 1, an ease-out) on a
// fixed-step clock so any time replays; the SpinCheck and Morph tweens are pure functions of that clock. Dropped: the
// shapes with fills (play, pause, stop), Swap's blur (GPUI has no text blur; the drift and fade remain).

//! The elastic button: filled, tonal or text, with a label, an icon and a label, or an icon only; hover, press,
//! keyboard focus, disabled, and a loading phase whose spinner opens into a tick. Its motion is a pure model
//! ([`ButtonModel`]) advanced by an explicit clock, and its geometry a pure function ([`button_parts`]) in device
//! pixels.

use std::f32::consts::{PI, TAU};

use gpui::{
    App, Bounds, Context, Entity, EventEmitter, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, LineCap, LineJoin, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, PathBuilder, PathStyle,
    Pixels, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StrokeOptions,
    Styled as _, TextAlign, TextRun, Window, canvas, div, point, px, size,
};
use parallax_motion::touch_physics::{SpringState, spring_step};

use crate::ActiveTheme as _;
use crate::fluid::Width;
use crate::slider::elastic::{
    Clock, Measure, Part, Rule, STEP, Side, Timed, When, dev, elastic_font, even, even_const, rect,
    rule, spring_for,
};
use crate::switch::elastic::{contrast, mix};
use crate::text_scale::AtTextScale as _;
use crate::theme_contrast::edged;

/// The button's base numbers. Every default in [`ButtonMetrics`] and [`ButtonTuning`] derives from these: change a
/// base, call [`ButtonMetrics::derive`], and every size hanging off it follows. The structural rules (whole-pixel
/// edges, even sizes about whole-pixel centres, cap-height centring, concentric ring) hold for any values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonBase {
    /// Grid unit, px: even, so half of any multiple lands on a whole pixel at 1x.
    pub u: f32,
    /// Minimum touch target, px (Fitts; Apple HIG 44 pt, WCAG 2.5.8 24 px minimum).
    pub target: f32,
    /// Line-height ratio for the label row (√2, inside the 1.3–1.5 UI band).
    pub line: f32,
    /// Label font size, px (the owner's .ur-publish 15 px).
    pub font: f32,
    /// Label weight (the owner's 580).
    pub weight: f32,
    /// The owner's button height, px (.ur-publish 52): the ratios below are the owner's, taken off it.
    pub design_h: f32,
    /// The owner's corner radius on `design_h` (14).
    pub design_radius: f32,
    /// The owner's side padding on `design_h` (22).
    pub design_pad: f32,
    /// The owner's icon–label gap on `design_h` (10).
    pub design_gap: f32,
    /// The owner's pulse spread on `design_h` (14).
    pub design_pulse: f32,
    /// Icon size over font size (4/3: between Material's 18/14 and the owner's 18/15).
    pub icon_ratio: f32,
    /// Scale while pressed (owner's Encouraged #4: 0.97).
    pub press_scale: f32,
    /// Least contrast of the label on its fill (WCAG 1.4.3: 4.5:1 for text).
    pub contrast: f32,
    /// Hover fade, s (the owner's background .15 s).
    pub hover_time: f32,
    /// Press in, s (the owner's transform .2 s).
    pub press_time: f32,
    /// Exit time over entrance time (owner's Encouraged #1: exits 20% faster).
    pub exit: f32,
    /// Width follow, s (the owner's .45 s).
    pub width_time: f32,
    /// Label fade in, s (the owner's .24 s).
    pub fade_time: f32,
    /// Label drift in, s (the owner's .34 s).
    pub drift_time: f32,
    /// Icon morph, s (the owner's Morph 380 ms).
    pub morph_time: f32,
    /// Spinner speed, degrees per second (the owner's 0.48°/ms).
    pub spin_speed: f32,
    /// Spinner breathing period constant, s (the owner's cos(t/520 ms)).
    pub breathe: f32,
    /// SpinCheck's close-and-open, s (the owner's 820 ms).
    pub open_time: f32,
    /// The confirming pulse, s (the owner's .8 s; owner's Encouraged #8).
    pub pulse_time: f32,
}

impl ButtonBase {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        u: 2.,
        target: 44.,
        line: std::f32::consts::SQRT_2,
        font: 15.,
        weight: 580.,
        design_h: 52.,
        design_radius: 14.,
        design_pad: 22.,
        design_gap: 10.,
        design_pulse: 14.,
        icon_ratio: 4. / 3.,
        press_scale: 0.97,
        contrast: 4.5,
        hover_time: 0.15,
        press_time: 0.2,
        exit: 0.8,
        width_time: 0.45,
        fade_time: 0.24,
        drift_time: 0.34,
        morph_time: 0.38,
        spin_speed: 480.,
        breathe: 0.52,
        open_time: 0.82,
        pulse_time: 0.8,
    };
}

impl Default for ButtonBase {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Sizes, logical px. Every field's default is derived from [`ButtonBase`] ([`ButtonMetrics::derive`]); the formula
/// and reason of each is its row in [`geometry`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonMetrics {
    /// The base numbers these were derived from (the harness compares each field with `derive(base)`).
    pub base: ButtonBase,
    /// Height: T = 44 (also an icon-only button's width).
    pub height: f32,
    /// Corner radius: even(T · 14/52) = 12.
    pub radius: f32,
    /// Side padding: even(T · 22/52) = 18.
    pub pad: f32,
    /// Icon–label gap: even(T · 10/52) = 8.
    pub gap: f32,
    /// Icon box: even(font · 4/3) = 20.
    pub icon: f32,
    /// Icon stroke: u = 2 (whole px; about the label's stem at 15/580).
    pub stroke: f32,
    /// Label font size: 15.
    pub font: f32,
    /// Label line box: even(font · √2) = 22.
    pub label_row: f32,
    /// Drift on a swap: 0, so the baseline and the icon's centre never move (owner, 2026-12-04 review); the
    /// owner's design drifts 7 px on 15, set it here to bring that back.
    pub drift: f32,
    /// Focus ring width: u = 2 (the owner's outline 2 px).
    pub ring_w: f32,
    /// Gap between the button and the focus ring: 2u = 4 (the owner's outline-offset 4 px).
    pub ring_gap: f32,
    /// How far the confirming pulse spreads: even(T · 14/52) = 12.
    pub pulse: f32,
}

impl ButtonMetrics {
    /// Every size from `b`.
    pub const fn derive(b: ButtonBase) -> Self {
        let k = b.target / b.design_h;
        Self {
            base: b,
            height: b.target,
            radius: even_const(b.design_radius * k),
            pad: even_const(b.design_pad * k),
            gap: even_const(b.design_gap * k),
            icon: even_const(b.font * b.icon_ratio),
            stroke: b.u,
            font: b.font,
            label_row: even_const(b.font * b.line),
            drift: 0.,
            ring_w: b.u,
            ring_gap: 2. * b.u,
            pulse: even_const(b.design_pulse * k),
        }
    }

    /// The owner's design, derived from [`ButtonBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(ButtonBase::DEFAULT);

    /// These metrics (the medium row) at `size`: medium is `self` unchanged; small and large re-derive from `self`'s
    /// base with the target scaled by the theme's control height ratio (`sizes`, size over medium) and the font by
    /// its label ratio (`text`, `text.control(size)` over `text.control(Medium)`), the target on the grid and the font
    /// on a whole px, so the elastic button steps like the themed one.
    pub fn sized(
        self,
        size: crate::ControlSize,
        sizes: &crate::SizeTokens,
        text: &crate::TextTokens,
    ) -> Self {
        let medium = crate::ControlSize::Medium;
        match size {
            crate::ControlSize::Medium => self,
            crate::ControlSize::Small | crate::ControlSize::Large => {
                let height = sizes.control(size).height / sizes.control(medium).height;
                let font = text.control(size).size / text.control(medium).size;
                let b = self.base;
                Self::derive(ButtonBase {
                    target: even(b.target * height),
                    font: (b.font * font).round(),
                    ..b
                })
            }
        }
    }
}

impl Default for ButtonMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel's numbers: (stiffness, damping) springs, ζ = 1 (an ease-out with no overshoot, owner's #1 and #13), and
/// the tween times. Every default is derived from the base ([`ButtonTuning::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonTuning {
    /// Hover in.
    pub hover: (f32, f32),
    /// Hover out: 20% faster.
    pub hover_out: (f32, f32),
    /// Press in.
    pub press: (f32, f32),
    /// Press out: 20% faster.
    pub press_out: (f32, f32),
    /// Width and the icon slot following a new label.
    pub width: (f32, f32),
    /// A label or icon fading in.
    pub fade: (f32, f32),
    /// Fading out: 20% faster.
    pub fade_out: (f32, f32),
    /// A label or icon drifting in.
    pub drift: (f32, f32),
    /// Drifting out: 20% faster.
    pub drift_out: (f32, f32),
    /// The icon morph, s.
    pub morph_time: f32,
    /// Spinner speed, degrees per second.
    pub spin_speed: f32,
    /// Spinner breathing constant, s.
    pub breathe: f32,
    /// SpinCheck's close-and-open, s.
    pub open_time: f32,
    /// The pulse, s.
    pub pulse_time: f32,
    /// How far a swapped label or icon drifts, px: metrics' drift.
    pub drift_px: f32,
}

impl ButtonTuning {
    /// The feel from `m`'s base.
    pub fn derive(m: &ButtonMetrics) -> Self {
        let b = m.base;
        let pair = |t: f32| (spring_for(1., t), spring_for(1., t * b.exit));
        let (hover, hover_out) = pair(b.hover_time);
        let (press, press_out) = pair(b.press_time);
        let (fade, fade_out) = pair(b.fade_time);
        let (drift, drift_out) = pair(b.drift_time);
        Self {
            hover,
            hover_out,
            press,
            press_out,
            width: spring_for(1., b.width_time),
            fade,
            fade_out,
            drift,
            drift_out,
            morph_time: b.morph_time,
            spin_speed: b.spin_speed,
            breathe: b.breathe,
            open_time: b.open_time,
            pulse_time: b.pulse_time,
            drift_px: m.drift,
        }
    }

    /// The calm feel: derived from [`ButtonMetrics::DESIGN`].
    pub fn calm() -> Self {
        Self::derive(&ButtonMetrics::DESIGN)
    }
}

impl Default for ButtonTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The elastic button's defaults in the theme (`theme.parts.elastic_button`): a brand sets them app-wide; an
/// instance's `.metrics(..)` / `.tuning(..)` win over them.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticButtonTokens {
    /// Sizes.
    pub metrics: ButtonMetrics,
    /// The feel.
    pub tuning: ButtonTuning,
}

/// The button's geometry table for `m` and `t`. Add a row per new dimension; the harness shows a part's rows (J),
/// compares each with the derived defaults' row and checks every measured row in every recorded frame.
pub fn geometry(m: &ButtonMetrics, t: &ButtonTuning) -> Vec<Rule> {
    let b = &m.base;
    vec![
        rule("base", "u (grid unit)", b.u, "u = 2", "Pixel grid: an even unit puts half of any multiple on a whole pixel at 1x.", When::Spec, Measure::None),
        rule("base", "target", b.target, "T = 44", "Fitts / Apple HIG 44 pt (WCAG 2.5.8 24 px minimum).", When::Spec, Measure::None),
        rule("bg", "height", m.height, "h = T", "The button is its own 44 px target (the owner's 52 scaled to the target).", When::Rest, Measure::Height("bg")),
        rule("bg", "radius", m.radius, "even(T · 14/52)", "The owner's 14 on 52, scaled to 44 (11.8), on the grid. Owner's Avoid #1: not a pill; Avoid #16: a circular corner, no squircle; Avoid #8: no border.", When::Spec, Measure::None),
        rule("bg", "side padding", m.pad, "even(T · 22/52)", "The owner's 22 on 52, scaled (18.6), on the grid.", When::Spec, Measure::None),
        rule("bg", "width", 0., "2·pad + [icon + gap] + label, even", "Follows its label (the owner's width transition); even, so its centre is a whole pixel.", When::Spec, Measure::None),
        rule("bg", "press scale", b.press_scale, "0.97, about the centre, each side snapped to whole px", "Owner's Encouraged #4. The label and icon are not scaled: 3% of a 15 px label moves glyphs under half a pixel and would re-rasterise them.", When::Spec, Measure::None),
        rule("icon", "icon box", m.icon, "even(font · 4/3)", "Between Material's 18/14 and the owner's 18/15; even, so it centres on a whole pixel and its 24-unit grid's centre lines fall on whole pixels.", When::Always, Measure::Width("icon")),
        rule("icon", "icon stroke", m.stroke, "u = 2", "Whole px, so axis-aligned strokes centred on whole coordinates are crisp; about the label's stem at 15/580.", When::Spec, Measure::None),
        rule("icon", "icon centred on cap line", 0., "icon_cy − bg_cy = 0", "Optical centring: the icon's centre sits on the label's cap-height centre line, the button's centre.", When::Rest, Measure::Distance(("bg", Side::CentreY), ("icon", Side::CentreY))),
        rule("icon", "icon–label gap", m.gap, "even(T · 10/52)", "The owner's 10 on 52, scaled (8.5), on the grid.", When::Spec, Measure::None),
        rule("label", "font", m.font, "15, weight 580", "The owner's .ur-publish label. Owner's Avoid #4: no negative kerning; Avoid #18/#20: sentence case, no period.", When::Spec, Measure::None),
        rule("label", "cap centred", 0., "cap_cy − bg_cy = 0 (±0.5)", "Optical centring on the cap height, not the line box: the baseline lands on a whole pixel, so within half a pixel.", When::Rest, Measure::Distance(("bg", Side::CentreY), ("label", Side::CentreY))).tol(0.5),
        rule("label", "group centred", 0., "group_cx − bg_cx = 0 (±0.5)", "Icon, gap and label centred as one group (the owner's label slot); the text's own width is fractional.", When::Rest, Measure::None),
        rule("label", "contrast", b.contrast, "label role on its fill ≥ 4.5:1, else the higher of background/foreground", "WCAG 1.4.3 text contrast. Owner's Avoid #7: states by colour role, never opacity; disabled uses the muted roles (WCAG exempts it).", When::Spec, Measure::None),
        rule("label", "swap drift", m.drift, "0", "Owner's review (2026-12-04): the box, the label baseline and the icon slot never move between phases; labels and icons crossfade in place (#18 fallback; GPUI has no text blur).", When::Spec, Measure::None),
        rule("ring", "focus ring offset", m.ring_gap + m.ring_w, "bg_left − ring_left = gap + width", "The owner's :focus-visible outline 2 px, offset 4 px; keyboard focus only (WCAG 2.4.7).", When::Rest, Measure::Distance(("ring", Side::Left), ("bg", Side::Left))),
        rule("ring", "focus ring radius", m.radius + m.ring_gap + m.ring_w, "radius + gap + width", "Concentric radii: the ring's corner runs parallel to the button's.", When::Spec, Measure::None),
        rule("pulse", "pulse spread", m.pulse, "even(T · 14/52)", "Owner's Encouraged #8 (pulse to confirm): the owner's 14 px spread on 52, scaled; once the tick has settled.", When::Spec, Measure::None),
        rule("motion", "morph, never teleport", 0., "colours, scale, width, labels and icons are springs or tweens from what is on screen", "Owner's baseline: morph over teleport. The spinner opens into the tick (SpinCheck) and a tick morphs back into the arrow (Morph); an interruption retargets from the current value.", When::Spec, Measure::None),
        rule("motion", "hover", b.hover_time, "ζ = 1, 0.15 s; out 20% faster", "The owner's background .15 s; owner's Encouraged #1 (ease-out, exits faster), #13 (no bounce).", When::Spec, Measure::None),
        rule("motion", "hover spring", t.hover.0, "k = (5.83/t)²", "From hover.", When::Spec, Measure::None),
        rule("motion", "press", b.press_time, "ζ = 1, 0.2 s; out 20% faster", "The owner's transform .2 s; #1, #13.", When::Spec, Measure::None),
        rule("motion", "press spring", t.press.0, "k = (5.83/t)²", "From press.", When::Spec, Measure::None),
        rule("motion", "width", b.width_time, "ζ = 1, 0.45 s", "The owner's width .45 s.", When::Spec, Measure::None),
        rule("motion", "width spring", t.width.0, "k = (5.83/t)²", "From width.", When::Spec, Measure::None),
        rule("motion", "label fade, drift", b.fade_time, "0.24 s fade, 0.34 s drift; out 20% faster", "The owner's Swap (.24 s / .34 s in, .19 / .27 out); revived mid-exit it turns back from where it is.", When::Spec, Measure::None),
        rule("motion", "icon morph", t.morph_time, "0.38 s, cubic in-out", "The owner's Morph.", When::Spec, Measure::None),
        rule("motion", "spinner", t.spin_speed, "480°/s; length 0.26–0.46 of the ring, cos(t/0.52 s)", "The owner's SpinCheck spin.", When::Spec, Measure::None),
        rule("motion", "spinner to tick", t.open_time, "0.82 s: close 0–0.5, open 0.35–1", "The owner's SpinCheck: the ring closes as the spin coasts upright, then opens along one stroke into the tick.", When::Spec, Measure::None),
        rule("motion", "pulse", t.pulse_time, "0.8 s after the tick settles", "Owner's Encouraged #8; the owner's ur-pulse.", When::Spec, Measure::None),
    ]
}

/// Whether `rule` holds for `model` now.
pub fn applies(rule: &Rule, model: &ButtonModel) -> bool {
    let rest = !model.moving();
    match rule.when {
        When::Always => true,
        When::Rest => rest,
        When::RestAtMin | When::RestAtMax | When::Shown | When::Spec => false,
    }
}

/// An icon: two strokes of four points on a 24-unit grid (the owner's Morph skeleton), so any icon morphs into any
/// other. Ported from morph.tsx `SHAPES` (the stroked ones).
pub type Skeleton = [f32; 16];

const fn line(a: [f32; 8], b: [f32; 8]) -> Skeleton {
    [
        a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], b[0], b[1], b[2], b[3], b[4], b[5], b[6],
        b[7],
    ]
}

/// The icons the button draws. Add a row with its skeleton.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    /// →
    ArrowRight,
    /// ↑
    ArrowUp,
    /// ✓
    Check,
    /// +
    Plus,
    /// −
    Minus,
    /// ×
    Close,
    /// A dot (a tick can grow out of it).
    Dot,
}

impl Icon {
    /// Its skeleton (the owner's SHAPES).
    pub const fn skeleton(self) -> Skeleton {
        match self {
            Icon::ArrowRight => line(
                [5., 12., 12., 12., 19., 12., 19., 12.],
                [13., 6., 19., 12., 13., 18., 13., 18.],
            ),
            Icon::ArrowUp => line(
                [12., 19., 12., 12., 12., 5., 12., 5.],
                [6., 11., 12., 5., 18., 11., 18., 11.],
            ),
            Icon::Check => line(
                [5., 12.5, 9.5, 17., 19., 7., 19., 7.],
                [5., 12.5, 9.5, 17., 19., 7., 19., 7.],
            ),
            Icon::Plus => line(
                [12., 5., 12., 12., 12., 19., 12., 19.],
                [5., 12., 12., 12., 19., 12., 19., 12.],
            ),
            Icon::Minus => line(
                [5., 12., 12., 12., 19., 12., 19., 12.],
                [5., 12., 12., 12., 19., 12., 19., 12.],
            ),
            Icon::Close => line(
                [6.5, 6.5, 12., 12., 17.5, 17.5, 17.5, 17.5],
                [17.5, 6.5, 12., 12., 6.5, 17.5, 6.5, 17.5],
            ),
            Icon::Dot => line(
                [12., 12., 12., 12., 12., 12., 12., 12.],
                [12., 12., 12., 12., 12., 12., 12., 12.],
            ),
        }
    }
}

/// The owner's Morph ease: cubic in-out.
fn ease(t: f32) -> f32 {
    if t < 0.5 {
        4. * t * t * t
    } else {
        1. - (-2. * t + 2.).powi(3) / 2.
    }
}

/// The SpinCheck path: a ring of radius 8 about (12, 12) from (4, 12), then the tick (4,12)→(9.5,17.5)→(20,7).
const R: f32 = 8.;
const RING: f32 = TAU * R;
const TICK_A: f32 = 5.5 * std::f32::consts::SQRT_2;
const TICK_B: f32 = 10.5 * std::f32::consts::SQRT_2;

/// The point `d` units along the SpinCheck path (24-unit grid).
fn spin_point(d: f32) -> (f32, f32) {
    if d <= RING {
        let a = PI + d / R;
        (12. + R * a.cos(), 12. + R * a.sin())
    } else if d <= RING + TICK_A {
        let k = (d - RING) / TICK_A;
        (4. + 5.5 * k, 12. + 5.5 * k)
    } else {
        let k = ((d - RING - TICK_A) / TICK_B).min(1.);
        (9.5 + 10.5 * k, 17.5 - 10.5 * k)
    }
}

/// The visible stretch of the SpinCheck path (from `off`, `len` long), rotated `rot` degrees about the centre: the
/// owner's dash array and offset, sampled.
pub fn spin_polyline(rot: f32, off: f32, len: f32) -> Vec<(f32, f32)> {
    let (sin, cos) = rot.to_radians().sin_cos();
    let turn = |(x, y): (f32, f32)| {
        let (dx, dy) = (x - 12., y - 12.);
        (12. + dx * cos - dy * sin, 12. + dx * sin + dy * cos)
    };
    let end = (off + len).min(RING + TICK_A + TICK_B);
    // Every 0.5 units along the ring, plus the tick's corners exactly.
    let mut ds: Vec<f32> = Vec::new();
    let mut d = off;
    while d < end {
        ds.push(d);
        d += 0.5;
    }
    for corner in [RING, RING + TICK_A] {
        if corner > off && corner < end {
            ds.push(corner);
        }
    }
    ds.push(end);
    ds.sort_by(f32::total_cmp);
    ds.into_iter().map(|d| turn(spin_point(d))).collect()
}

/// The button's work phase, set by the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Ready.
    Idle,
    /// Working: the spinner turns.
    Loading,
    /// Done: the spinner opens into a tick, then the button pulses.
    Done,
}

impl Phase {
    fn index(self) -> usize {
        match self {
            Phase::Idle => 0,
            Phase::Loading => 1,
            Phase::Done => 2,
        }
    }
}

/// Where the pointer is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointer {
    /// Elsewhere.
    Away,
    /// Over the button.
    Over,
    /// Pressed on the button (and still over it).
    Pressed,
}

/// The spinner's state: a pure function of the clock from when it started.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spin {
    /// Not started.
    Hidden,
    /// Turning since `since`.
    Spinning {
        /// Start, s.
        since: f64,
    },
    /// Opening into the tick since `since`, from rotation `r0` and arc length `l0`.
    Opening {
        /// Start, s.
        since: f64,
        /// Rotation when it began, degrees.
        r0: f32,
        /// Arc length when it began.
        l0: f32,
    },
}

/// The icon morph: from `from` to `to`, starting at `since`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Morph {
    /// The skeleton it started from (what was on screen).
    pub from: Skeleton,
    /// Where it goes.
    pub to: Skeleton,
    /// When it started, s.
    pub since: f64,
}

/// A swapped item's presence: opacity and drift (px, + below, − above).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    /// Opacity, 0..=1.
    pub o: SpringState,
    /// Vertical drift, px.
    pub y: SpringState,
}

/// One input to the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ButtonInput {
    /// The pointer entered (true) or left.
    Hover(bool),
    /// A press began.
    Press,
    /// The press ended.
    Release,
    /// The app set the phase.
    Phase(Phase),
    /// The rest width of each phase (idle, loading, done), logical px, and whether each shows the icon slot. The
    /// first one lands without motion; after it, the width and the slot travel to the current phase's.
    Rest([f32; 3], [bool; 3]),
}

/// The button's motion: springs advanced in fixed steps up to a clock time, tweens read off the same clock.
#[derive(Clone, Debug, PartialEq)]
pub struct ButtonModel {
    /// The feel.
    pub tuning: ButtonTuning,
    /// The clock time reached, s.
    pub time: f64,
    /// The work phase.
    pub phase: Phase,
    /// When the phase began, s.
    pub since: f64,
    /// Where the pointer is.
    pub pointer: Pointer,
    /// Hover amount 0..=1.
    pub hover: SpringState,
    /// Press amount 0..=1.
    pub press: SpringState,
    /// Width, logical px (0 before the first layout).
    pub width: SpringState,
    /// Where the width goes.
    pub width_to: f32,
    /// Each phase's rest width, logical px.
    pub rest: [f32; 3],
    /// Each phase's icon slot (1 shown, 0 not).
    pub slots: [f32; 3],
    /// The icon slot's presence 0..=1 (it opens with the width).
    pub slot: SpringState,
    /// Where the slot goes.
    pub slot_to: f32,
    /// The labels (idle, loading, done).
    pub labels: [Slot; 3],
    /// The icons (the app's icon, the spinner).
    pub icons: [Slot; 2],
    /// The app's icon's morph.
    pub morph: Morph,
    /// The spinner.
    pub spin: Spin,
}

impl ButtonModel {
    /// At rest, idle, showing `icon`, at time `t`.
    pub fn new(icon: Icon, t: f64) -> Self {
        let rest = |x| SpringState { x, v: 0. };
        let slot = |shown: bool| Slot {
            o: rest(f32::from(u8::from(shown))),
            y: rest(0.),
        };
        Self {
            tuning: ButtonTuning::calm(),
            time: t,
            phase: Phase::Idle,
            since: t,
            pointer: Pointer::Away,
            hover: rest(0.),
            press: rest(0.),
            width: rest(0.),
            width_to: 0.,
            rest: [0.; 3],
            slots: [0.; 3],
            slot: rest(0.),
            slot_to: 0.,
            labels: [slot(true), slot(false), slot(false)],
            icons: [slot(true), slot(false)],
            morph: Morph {
                from: icon.skeleton(),
                to: icon.skeleton(),
                since: t,
            },
            spin: Spin::Hidden,
        }
    }

    /// The app's icon's skeleton now.
    pub fn skeleton(&self) -> Skeleton {
        let k = ((self.time - self.morph.since) as f32 / self.tuning.morph_time).clamp(0., 1.);
        let e = ease(k);
        let mut out = self.morph.from;
        for (o, to) in out.iter_mut().zip(self.morph.to) {
            *o += (to - *o) * e;
        }
        out
    }

    /// The spinner now: (rotation degrees, offset, length), the owner's SpinCheck.
    pub fn spinner(&self) -> (f32, f32, f32) {
        let t = self.tuning;
        match self.spin {
            Spin::Hidden => (0., 0., RING * 0.28),
            Spin::Spinning { since } => {
                let s = (self.time - since) as f32;
                let len = RING * (0.26 + 0.2 * (0.5 - 0.5 * (s / t.breathe).cos()));
                ((s * t.spin_speed) % 360., 0., len)
            }
            Spin::Opening { since, r0, l0 } => {
                let k = ((self.time - since) as f32 / t.open_time).clamp(0., 1.);
                // Close (0 → 0.5): the arc grows into a ring as the spin coasts upright. Open (0.35 → 1): the tail
                // unrolls while the head runs on into the tick.
                let a = (k / 0.5).min(1.);
                let b = ease(((k - 0.35) / 0.65).max(0.));
                let r1 = ((r0 + 140.) / 360.).ceil() * 360.;
                let rot = r0 + (r1 - r0) * (1. - (1. - a).powi(3));
                let ring = l0 + (RING - l0) * (1. - (1. - a).powi(2));
                let tick = TICK_A + TICK_B;
                (rot % 360., RING * b, ring + (tick - ring) * b)
            }
        }
    }

    /// The confirming pulse now, 0..=1 of its run (None outside it).
    pub fn pulse(&self) -> Option<f32> {
        let Spin::Opening { since, .. } = self.spin else {
            return None;
        };
        if self.phase != Phase::Done {
            return None;
        }
        let k = ((self.time - since) as f32 - self.tuning.open_time) / self.tuning.pulse_time;
        (0. ..1.).contains(&k).then_some(k)
    }

    /// Whether anything still moves.
    pub fn moving(&self) -> bool {
        let rest = |s: &SpringState, at: f32| s.v == 0. && s.x == at;
        let hovering = matches!(self.pointer, Pointer::Over | Pointer::Pressed);
        let pressed = self.pointer == Pointer::Pressed;
        let current = (self.phase.index(), usize::from(self.phase != Phase::Idle));
        // Every swapped item at rest: the current one shown in place, the others hidden (parked at 0).
        let slot_rest =
            |slot: &Slot, on: bool| rest(&slot.o, f32::from(u8::from(on))) && rest(&slot.y, 0.);
        let slots_rest = self
            .labels
            .iter()
            .enumerate()
            .all(|(i, s)| slot_rest(s, i == current.0))
            && self
                .icons
                .iter()
                .enumerate()
                .all(|(i, s)| slot_rest(s, i == current.1));
        let tweens = (self.time - self.morph.since) as f32 >= self.tuning.morph_time
            && match self.spin {
                Spin::Hidden => true,
                Spin::Spinning { .. } => self.icons[1].o.x == 0. && self.phase == Phase::Idle,
                Spin::Opening { since, .. } => {
                    (self.time - since) as f32 >= self.tuning.open_time + self.tuning.pulse_time
                }
            };
        !(rest(&self.hover, f32::from(u8::from(hovering)))
            && rest(&self.press, f32::from(u8::from(pressed)))
            && rest(&self.width, self.width_to)
            && rest(&self.slot, self.slot_to)
            && slots_rest
            && tweens)
    }

    /// Steps the springs up to `t`.
    pub fn advance_to(&mut self, t: f64) {
        while self.time + STEP <= t + 1e-9 {
            self.step(STEP as f32);
            self.time += STEP;
        }
    }

    /// Advances to `timed.t`, then applies its input. Every input retargets from what is on screen.
    pub fn apply(&mut self, timed: Timed<ButtonInput>) {
        self.advance_to(timed.t);
        let now = self.time;
        // (pointer, input) → next pointer; the phase inputs below.
        match (self.pointer, timed.input) {
            (_, ButtonInput::Hover(true)) if self.pointer == Pointer::Away => {
                self.pointer = Pointer::Over
            }
            (Pointer::Over | Pointer::Pressed, ButtonInput::Hover(false)) => {
                self.pointer = Pointer::Away
            }
            (_, ButtonInput::Press) => self.pointer = Pointer::Pressed,
            (Pointer::Pressed, ButtonInput::Release) => self.pointer = Pointer::Over,
            (Pointer::Away | Pointer::Over, ButtonInput::Release) => {}
            (_, ButtonInput::Hover(_)) => {}
            (_, ButtonInput::Rest(widths, slots)) => {
                let first = self.width.x == 0.;
                self.rest = widths;
                self.slots = slots.map(|on| f32::from(u8::from(on)));
                self.retarget();
                if first {
                    self.width = SpringState {
                        x: self.width_to,
                        v: 0.,
                    };
                    self.slot = SpringState {
                        x: self.slot_to,
                        v: 0.,
                    };
                }
            }
            (_, ButtonInput::Phase(phase)) if phase == self.phase => {}
            (_, ButtonInput::Phase(phase)) => {
                let was = self.phase;
                let (rot, _, len) = self.spinner();
                self.spin = match (was, phase) {
                    (_, Phase::Loading) => Spin::Spinning { since: now },
                    (Phase::Loading, Phase::Done) => Spin::Opening {
                        since: now,
                        r0: rot,
                        l0: len,
                    },
                    // Straight to done: the ring still closes and opens from a resting arc.
                    (Phase::Idle, Phase::Done) => Spin::Opening {
                        since: now,
                        r0: 0.,
                        l0: RING * 0.28,
                    },
                    (_, Phase::Idle) => self.spin,
                    (Phase::Done, Phase::Done) => self.spin,
                };
                if phase == Phase::Idle && was == Phase::Done {
                    // The tick morphs back into the app's icon (the owner's Morph from 'check').
                    let to = self.morph.to;
                    self.morph = Morph {
                        from: Icon::Check.skeleton(),
                        to,
                        since: now,
                    };
                }
                self.phase = phase;
                self.since = now;
                // An item that becomes current while fully hidden enters from below (the owner's 'pre').
                let drift = self.tuning.drift_px;
                let enter = |s: &mut Slot| {
                    if s.o.x == 0. && s.o.v == 0. {
                        s.y = SpringState { x: drift, v: 0. };
                    }
                };
                enter(&mut self.labels[phase.index()]);
                enter(&mut self.icons[usize::from(phase != Phase::Idle)]);
                self.retarget();
            }
        }
    }

    /// The width and the icon slot travel to the current phase's (morph, never a jump).
    fn retarget(&mut self) {
        self.width_to = self.rest[self.phase.index()];
        self.slot_to = self.slots[self.phase.index()];
    }

    /// One fixed step of `dt` seconds.
    fn step(&mut self, dt: f32) {
        let t = self.tuning;
        let hovering = matches!(self.pointer, Pointer::Over | Pointer::Pressed);
        let pressed = self.pointer == Pointer::Pressed;
        let to = |on: bool| f32::from(u8::from(on));
        let pick = |on: bool, a: (f32, f32), b: (f32, f32)| if on { a } else { b };
        let (k, c) = pick(hovering, t.hover, t.hover_out);
        spring_step(&mut self.hover, to(hovering), k, c, dt);
        let (k, c) = pick(pressed, t.press, t.press_out);
        spring_step(&mut self.press, to(pressed), k, c, dt);
        let (k, c) = t.width;
        spring_step(&mut self.width, self.width_to, k, c, dt);
        spring_step(&mut self.slot, self.slot_to, k, c, dt);
        let drift = self.tuning.drift_px;
        let current = (self.phase.index(), usize::from(self.phase != Phase::Idle));
        let swap = |slot: &mut Slot, on: bool| {
            let (k, c) = pick(on, t.fade, t.fade_out);
            spring_step(&mut slot.o, to(on), k, c, dt);
            let (k, c) = pick(on, t.drift, t.drift_out);
            // In: to its place; out: up by the drift, then parked at rest once invisible.
            let y = if on { 0. } else { -drift };
            spring_step(&mut slot.y, y, k, c, dt);
            if !on && slot.o.x == 0. {
                slot.y = SpringState { x: 0., v: 0. };
            }
        };
        for (i, slot) in self.labels.iter_mut().enumerate() {
            swap(slot, i == current.0);
        }
        for (i, slot) in self.icons.iter_mut().enumerate() {
            swap(slot, i == current.1);
        }
    }
}

/// What the parts need besides the model.
#[derive(Clone, Copy)]
pub struct Frame {
    /// The button's top-left, logical px.
    pub origin: Point<Pixels>,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Sizes.
    pub metrics: ButtonMetrics,
    /// The labels' widths (idle, loading, done), logical px; all zero for icon-only.
    pub label_widths: [f32; 3],
    /// The font's cap height at the label size, logical px.
    pub cap: f32,
    /// Where the icon sits.
    pub layout: Layout,
    /// Whether the focus ring shows.
    pub ring: bool,
}

/// What the button holds and where its icon sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// A label; an icon (or the spinner) before it.
    Leading,
    /// A label; an icon (or the spinner) after it (the owner's Publish).
    Trailing,
    /// An icon only: a square of the target.
    IconOnly,
}

/// The width of the button at rest for `phase`, logical px: even, so its centre is a whole pixel.
pub fn rest_width(m: &ButtonMetrics, layout: Layout, label: f32, icon: bool) -> f32 {
    match layout {
        Layout::IconOnly => m.height,
        Layout::Leading | Layout::Trailing => {
            let slot = if icon { m.icon + m.gap } else { 0. };
            even_const(2. * m.pad + slot + label)
        }
    }
}

/// The button's parts for `model`, device px, in drawing order: `pulse`, `bg`, `ring`, `icon`, `spinner`, and one
/// `label-*` per visible label. Every edge is whole; the bg is even about a whole-pixel centre; the label's baseline is
/// whole and its box is its cap height.
pub fn button_parts(model: &ButtonModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let m = frame.metrics;
    let (ox, oy) = (
        dev(f32::from(frame.origin.x) * s),
        dev(f32::from(frame.origin.y) * s),
    );
    let w = even(model.width.x * s);
    let h = even(m.height * s);
    let (cx, cy) = (ox + w / 2., oy + h / 2.);
    // The press: 0.97 about the centre, each side on a whole pixel (even sizes).
    let k = 1. - model.press.x * (1. - m.base.press_scale);
    let (bw, bh) = (even(w * k), even(h * k));
    let bg = rect(cx - bw / 2., cy - bh / 2., bw, bh);
    let ring = dev((m.ring_gap + m.ring_w) * s);
    let icon = even(m.icon * s);
    let pad = dev(m.pad * s);
    // The icon slot is reserved in every phase, so nothing moves when the spinner or tick arrives.
    let slot = dev((m.icon + m.gap) * s);
    // Wider than its content (filling its column, or a label narrower than the spinner): the content centred, the
    // spare split on each side. Read off the target width, so a hugging button's label change never shifts it.
    let widest = frame.label_widths.iter().fold(0f32, |a, b| a.max(*b));
    let spare =
        dev(((model.width_to - rest_width(&m, frame.layout, widest, true)) * s / 2.).max(0.));
    let (icon_left, label_left) = match frame.layout {
        Layout::IconOnly => (cx - icon / 2., cx),
        Layout::Leading => (ox + spare + pad, ox + spare + pad + slot),
        Layout::Trailing => (ox + w - spare - pad - icon, ox + spare + pad),
    };
    let icon_box = rect(icon_left, cy - icon / 2., icon, icon);
    let mut parts = Vec::new();
    if let Some(p) = model.pulse() {
        let spread = dev(p * m.pulse * s);
        parts.push(Part {
            name: "pulse",
            bounds: rect(
                bg.origin.x - spread,
                bg.origin.y - spread,
                bw + 2. * spread,
                bh + 2. * spread,
            ),
            opacity: 1. - p,
        });
    }
    // The layout box, unscaled and never drawn: the report checks it keeps one size in every phase.
    parts.push(Part {
        name: "box",
        bounds: rect(ox, oy, w, h),
        opacity: 0.,
    });
    parts.push(Part {
        name: "bg",
        bounds: bg,
        opacity: 1.,
    });
    parts.push(Part {
        name: "ring",
        bounds: rect(
            bg.origin.x - ring,
            bg.origin.y - ring,
            bw + 2. * ring,
            bh + 2. * ring,
        ),
        opacity: if frame.ring { 1. } else { 0. },
    });
    for (name, slot) in [("icon", model.icons[0]), ("spinner", model.icons[1])] {
        let dy = dev(slot.y.x * s);
        parts.push(Part {
            name,
            bounds: rect(icon_box.origin.x, icon_box.origin.y + dy, icon, icon),
            opacity: slot.o.x.clamp(0., 1.),
        });
    }
    // Cap-height centring: the baseline on a whole pixel half a cap below the centre line.
    let cap = (frame.cap * s).round();
    let baseline = (cy + frame.cap * s / 2.).round();
    for ((name, slot), lw) in [
        ("label-idle", model.labels[0]),
        ("label-loading", model.labels[1]),
        ("label-done", model.labels[2]),
    ]
    .into_iter()
    .zip(frame.label_widths)
    {
        if frame.layout == Layout::IconOnly {
            continue;
        }
        let lw = dev(lw * s);
        // Left-aligned at one x in every phase: the label box is fixed, only its text changes.
        let left = label_left;
        let dy = dev(slot.y.x * s);
        parts.push(Part {
            name,
            bounds: rect(left, baseline - cap + dy, lw, cap),
            opacity: slot.o.x.clamp(0., 1.),
        });
    }
    parts
}

/// The variants: the fill's look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// Filled: the primary role.
    Primary,
    /// Tonal: the secondary role.
    Secondary,
    /// Text: no fill until hovered.
    Ghost,
}

/// The button's colours: fill at rest and hovered, label, ring, pulse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paints {
    /// Fill at rest, hovered.
    pub fill: (Hsla, Hsla),
    /// Label and icon.
    pub label: Hsla,
    /// Focus ring.
    pub ring: Hsla,
    /// The confirming pulse: the fill, or the hover fill under a clear one.
    pub pulse: Hsla,
}

impl Paints {
    /// From the theme for `variant`, enabled or disabled, the label held to `min_contrast` on the fill.
    pub fn of(cx: &App, variant: Variant, disabled: bool, min_contrast: f32) -> Self {
        let c = cx.theme().colors;
        Self::from_colors(&c, c.surface, variant, disabled, min_contrast)
    }

    /// From colour roles (`theme.colors_on(tier)` for a button on a raised surface) and the colour it sits on
    /// (`theme.ground(tier)`: a clear fill's label is read on it) for `variant`.
    pub fn from_colors(
        c: &crate::theme_tokens::ColorTokens,
        ground: Hsla,
        variant: Variant,
        disabled: bool,
        min_contrast: f32,
    ) -> Self {
        let c = *c;
        let clear = |h: Hsla| Hsla { a: 0., ..h };
        // Variant → (rest, hover, label role). Add a variant with a row.
        let (rest, hover, label) = match (variant, disabled) {
            (Variant::Primary, false) => (c.primary, c.primary_hover, c.primary_foreground),
            (Variant::Secondary, false) => (c.secondary, c.secondary_hover, c.secondary_foreground),
            (Variant::Ghost, false) => (clear(c.secondary), c.secondary, c.foreground),
            (Variant::Primary | Variant::Secondary, true) => (c.muted, c.muted, c.muted_foreground),
            (Variant::Ghost, true) => (clear(c.muted), clear(c.muted), c.muted_foreground),
        };
        // The fill the label is read on: the rest fill, or what the button sits on under a clear one.
        let under = if rest.a == 0. { ground } else { rest };
        let label = if disabled || contrast(label, under) >= min_contrast {
            label
        } else {
            crate::surface::ink_on(&c, under)
        };
        Self {
            fill: (rest, hover),
            label,
            ring: c.ring,
            pulse: if rest.a == 0. { hover } else { rest },
        }
    }
}

/// The elastic button's state: the motion model, its clock, focus, disabled.
pub struct ElasticButtonState {
    /// The motion.
    pub model: ButtonModel,
    /// Where time comes from.
    pub clock: Clock,
    /// Every input since recording began, when recording.
    pub journal: Option<Vec<Timed<ButtonInput>>>,
    /// Disabled: no pointer or keys, muted colours.
    pub disabled: bool,
    focus: FocusHandle,
}

/// The button was activated (click, tap, Space or Enter).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonClicked;

impl EventEmitter<ButtonClicked> for ElasticButtonState {}

impl ElasticButtonState {
    /// Idle, showing `icon` when the button has one (the arrow otherwise), on the live clock.
    pub fn new(icon: Icon, cx: &mut Context<Self>) -> Self {
        let clock = Clock::live(cx);
        Self {
            model: ButtonModel::new(icon, clock.now(cx)),
            clock,
            journal: None,
            disabled: false,
            focus: cx.focus_handle(),
        }
    }

    /// The work phase.
    pub fn phase(&self) -> Phase {
        self.model.phase
    }

    /// Sets the work phase (the app's loading and done).
    pub fn set_phase(&mut self, phase: Phase, cx: &mut Context<Self>) {
        self.input(ButtonInput::Phase(phase), cx);
    }

    /// Applies `input` now: records it, advances the model; a release over the button activates it.
    pub fn input(&mut self, input: ButtonInput, cx: &mut Context<Self>) {
        let pointer = matches!(
            input,
            ButtonInput::Hover(_) | ButtonInput::Press | ButtonInput::Release
        );
        if self.disabled && pointer {
            return;
        }
        let timed = Timed {
            t: self.clock.now(cx),
            input,
        };
        if let Some(journal) = &mut self.journal {
            journal.push(timed);
        }
        let was = self.model.pointer;
        self.model.apply(timed);
        if was == Pointer::Pressed
            && input == ButtonInput::Release
            && self.model.pointer == Pointer::Over
        {
            cx.emit(ButtonClicked);
        }
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        // Key → action, as a native button: Space and Enter activate (with the press, so it is seen).
        let activates = !self.disabled
            && !crate::slider::chorded(&event.keystroke.modifiers)
            && matches!(event.keystroke.key.as_str(), "space" | "enter");
        if activates {
            // Press and release at once (the release emits the click); the pointer goes back where it was.
            let was = self.model.pointer;
            self.input(ButtonInput::Press, cx);
            self.input(ButtonInput::Release, cx);
            if was == Pointer::Away {
                self.input(ButtonInput::Hover(false), cx);
            }
        }
        activates
    }
}

/// The parts hook: called each paint with the drawn parts (debug harnesses).
type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// What the element holds: an icon in one of its layouts, or only its label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holds {
    /// An icon (or the spinner and tick in its slot) where the layout puts it.
    Icon(Layout),
    /// The label alone, centred; the spinner and tick take the centre while it fades.
    Label,
}

/// The elastic button element.
#[derive(IntoElement)]
pub struct ElasticButton {
    state: Entity<ElasticButtonState>,
    labels: [SharedString; 3],
    icon: Option<Icon>,
    glyph: Option<&'static str>,
    holds: Holds,
    variant: Variant,
    metrics: Option<ButtonMetrics>,
    size: crate::ControlSize,
    tuning: Option<ButtonTuning>,
    on_parts: Option<PartsHook>,
    tier: crate::surface::SurfaceTier,
    width: Width,
    max_w: Option<f32>,
}

impl ElasticButton {
    /// A filled button over `state`, labelled `label`.
    pub fn new(state: &Entity<ElasticButtonState>, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        Self {
            state: state.clone(),
            labels: [label.clone(), label.clone(), label],
            icon: None,
            glyph: None,
            holds: Holds::Icon(Layout::Leading),
            variant: Variant::Primary,
            metrics: None,
            size: crate::ControlSize::Medium,
            tuning: None,
            on_parts: None,
            tier: crate::surface::SurfaceTier::Ground,
            width: Width::Hug,
            max_w: None,
        }
    }

    /// How it takes its width, over hugging its label: [`Width::Fill`] is a full-width button, its content centred
    /// (docs/widgets-fluid.md).
    pub fn sizing(mut self, width: Width) -> Self {
        self.width = width;
        self
    }

    /// The most it grows to while filling, logical px.
    pub fn max_w(mut self, max: f32) -> Self {
        self.max_w = Some(max);
        self
    }

    /// The tier the button sits on: inside a card, sheet or popover, that container's inner tier (`tier.up()`); its
    /// fill, track and text resolve against it (docs/widgets-surface.md).
    pub fn tier(mut self, tier: crate::surface::SurfaceTier) -> Self {
        self.tier = tier;
        self
    }

    /// The labels while loading and when done (the owner's "Publishing", "Published").
    pub fn phase_labels(
        mut self,
        loading: impl Into<SharedString>,
        done: impl Into<SharedString>,
    ) -> Self {
        self.labels[1] = loading.into();
        self.labels[2] = done.into();
        self
    }

    /// An icon before the label.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self.holds = Holds::Icon(Layout::Leading);
        self
    }

    /// An icon after the label (the owner's Publish arrow).
    pub fn trailing_icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self.holds = Holds::Icon(Layout::Trailing);
        self
    }

    /// Only an icon; the label names it for assistive tech.
    pub fn icon_only(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self.holds = Holds::Icon(Layout::IconOnly);
        self
    }

    /// Only the `parallax-icons` icon `name` (such as `info`), drawn in the icon slot in place of the morphing icon
    /// skeleton; the label names it for assistive tech.
    pub fn icon_only_named(mut self, name: &'static str) -> Self {
        self.icon = Some(Icon::Dot);
        self.glyph = Some(name);
        self.holds = Holds::Icon(Layout::IconOnly);
        self
    }

    /// Only the label: no icon and no icon slot, so the label is centred and the button hugs it. While loading or
    /// done, the label fades out and the spinner and tick take the centre (MUI's `LoadingButton`,
    /// `loadingPosition="center"`). An icon setter after this one brings the icon back.
    pub fn label_only(mut self) -> Self {
        self.holds = Holds::Label;
        self
    }

    /// The fill's look.
    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    /// Sizes for this instance, over the theme's (`theme.parts.elastic_button.metrics`) and over `.size(..)`.
    pub fn metrics(mut self, metrics: ButtonMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The size row (medium by default): the theme's metrics at that size ([`ButtonMetrics::sized`]).
    pub fn size(mut self, size: crate::ControlSize) -> Self {
        self.size = size;
        self
    }

    /// The feel for this instance, over the theme's (`theme.parts.elastic_button.tuning`).
    pub fn tuning(mut self, tuning: ButtonTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// Debug hook: `hook` gets every drawn part each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

/// Strokes `points` (24-unit grid) into `bounds` (logical px) with round caps and joins.
fn stroke(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    points: &[(f32, f32)],
    width: f32,
    color: Hsla,
) {
    if points.len() < 2 {
        return;
    }
    let k = f32::from(bounds.size.width) / 24.;
    let at = |(x, y): (f32, f32)| point(bounds.origin.x + px(x * k), bounds.origin.y + px(y * k));
    let mut path = PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        miter_limit: 4.,
    }));
    path.move_to(at(points[0]));
    for p in &points[1..] {
        path.line_to(at(*p));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

impl RenderOnce for ElasticButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Instance over theme at the instance's size over the derived default (the theme's tokens default to it).
        let theme = cx.theme();
        let target = theme.size.min_touch_target;
        let tokens = theme.parts.elastic_button;
        let metrics = self
            .metrics
            .unwrap_or_else(|| tokens.metrics.sized(self.size, &theme.size, &theme.text))
            .at_text_scale(cx);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, cx| {
            crate::slider::elastic::advance(
                &mut s.clock,
                &mut s.model,
                cx,
                |m, t| m.advance_to(t),
                |m| m.moving(),
            );
            s.model.tuning = tuning;
        });
        let (disabled, focus, phase, icon_now) = {
            let s = state.read(cx);
            (s.disabled, s.focus.clone(), s.model.phase, s.model.morph.to)
        };
        // The app's icon: a change morphs from what is on screen.
        if let Some(icon) = self.icon
            && icon.skeleton() != icon_now
        {
            state.update(cx, |s, _| {
                let from = s.model.skeleton();
                s.model.morph = Morph {
                    from,
                    to: icon.skeleton(),
                    since: s.model.time,
                };
            });
        }
        let (colors, ground) = (
            cx.theme().colors_on(self.tier),
            cx.theme().ground(self.tier),
        );
        let paints = Paints::from_colors(
            &colors,
            ground,
            self.variant,
            disabled,
            metrics.base.contrast,
        );
        let mut font = elastic_font(window, cx);
        font.weight = FontWeight(metrics.base.weight);
        let font_id = window.text_system().resolve_font(&font);
        let cap = f32::from(window.text_system().cap_height(font_id, px(metrics.font)));
        let shape = |text: &SharedString, window: &mut Window| {
            let run = TextRun {
                len: text.len(),
                font: font.clone(),
                color: paints.label,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(text.clone(), px(metrics.font), &[run], None)
        };
        let lines = [
            shape(&self.labels[0], window),
            shape(&self.labels[1], window),
            shape(&self.labels[2], window),
        ];
        let glyph = self.glyph;
        // Holds → (layout, the slot's metrics, the rest width): a label-only button lays out as a leading one with
        // a zero slot, its box the idle label (or the spinner, if wider) and the padding.
        let (layout, slot_metrics) = match self.holds {
            Holds::Icon(layout) => (layout, metrics),
            Holds::Label => (
                Layout::Leading,
                ButtonMetrics {
                    icon: 0.,
                    gap: 0.,
                    ..metrics
                },
            ),
        };
        let icon_only = layout == Layout::IconOnly;
        let label_widths = lines
            .each_ref()
            .map(|l| if icon_only { 0. } else { f32::from(l.width) });
        // Each phase's slot (its icon, or the spinner and tick) and rest width.
        // One size for every phase: the widest label with the icon slot (owner's review, 2026-12-04).
        let slots = [true; 3];
        let widest = match self.holds {
            Holds::Icon(_) => label_widths.iter().fold(0f32, |a, b| a.max(*b)),
            Holds::Label => label_widths[0].max(metrics.icon),
        };
        let widths = [rest_width(&slot_metrics, layout, widest, true); 3];
        let holds = self.holds;
        // Width → where the rest width comes from: a hugging button's from its labels (here), a filling or fixed
        // one's from its laid-out box (prepaint, below).
        let rest = move |s: &mut ElasticButtonState,
                         widths: [f32; 3],
                         cx: &mut Context<ElasticButtonState>| {
            if s.model.rest != widths || s.model.slots != slots.map(|on| f32::from(u8::from(on))) {
                s.input(ButtonInput::Rest(widths, slots), cx);
            }
        };
        let (sizing, max_w) = (self.width, self.max_w);
        let from_box = sizing != Width::Hug;
        if !from_box {
            state.update(cx, |s, cx| rest(s, widths, cx));
        }
        let box_state = state.clone();
        let shown_w = state.read(cx).model.width.x;
        let on_parts = self.on_parts;
        let paint_state = state.clone();
        let key_state = state.clone();
        let hover_state = state.clone();
        let ring_focus = focus.clone();
        let label = self.labels[phase.index()].clone();
        // The tap area: at least the theme's `min_touch_target` on each axis, the drawn button centred in it, taking
        // layout room as the themed Button's (Flutter's `MaterialTapTargetSize.padded`), so areas never overlap.
        let button = div()
            .id(("elastic-button", state.entity_id()))
            .track_focus(&focus.clone().tab_stop(!disabled))
            .role(Role::Button)
            .aria_label(label)
            .aria_disabled(disabled);
        // Hugging, the springing width (siblings never squeeze its box under what it paints); filling, never under
        // its label's width.
        let button = sizing
            .apply(button, shown_w.max(metrics.height), widths[0], max_w)
            .h(px(metrics.height))
            .on_hover(move |on, _, cx| {
                hover_state.update(cx, |s, cx| s.input(ButtonInput::Hover(*on), cx))
            })
            .on_key_down(move |event, _, cx| {
                if key_state.update(cx, |s, cx| s.key(event, cx)) {
                    cx.stop_propagation();
                }
            })
            .child(
                canvas(
                    move |bounds, window, cx| {
                        if from_box {
                            let w = f32::from(bounds.size.width);
                            box_state.update(cx, |s, cx| rest(s, [w; 3], cx));
                        }
                        // The hitbox fills the tap area around the drawn button (the outer box gives it the room).
                        let grow = |drawn: Pixels| ((target - drawn) / 2.).max(Pixels::ZERO);
                        let (x, y) = (grow(bounds.size.width), grow(bounds.size.height));
                        let hit = bounds.extend(gpui::Edges {
                            top: y,
                            right: x,
                            bottom: y,
                            left: x,
                        });
                        window.insert_hitbox(hit, gpui::HitboxBehavior::Normal)
                    },
                    move |bounds, hitbox, window, cx| {
                        let s = window.scale_factor();
                        let model = paint_state.read(cx).model.clone();
                        let frame = Frame {
                            origin: bounds.origin,
                            scale: s,
                            metrics: slot_metrics,
                            label_widths,
                            cap,
                            layout,
                            ring: crate::part_draw::ring_visible(&ring_focus, window, cx),
                        };
                        let parts = button_parts(&model, &frame);
                        let logical = |b: &Bounds<f32>| {
                            Bounds::new(
                                point(px(b.origin.x / s), px(b.origin.y / s)),
                                size(px(b.size.width / s), px(b.size.height / s)),
                            )
                        };
                        let fill = mix(paints.fill.0, paints.fill.1, model.hover.x.clamp(0., 1.));
                        let bg = parts.iter().find(|p| p.name == "bg").map(|p| p.bounds);
                        let corner = match layout {
                            Layout::IconOnly => {
                                (cx.theme().radius).sign_on(metrics.height, metrics.radius)
                            }
                            _ => metrics.radius,
                        };
                        let radius = |grow: f32| {
                            let shrink = bg.map_or(0., |b| {
                                (even(metrics.height * s) - b.size.height) / 2. / s
                            });
                            px((corner - shrink + grow).max(0.))
                        };
                        // A label-only button: the spinner and tick on the button's centre, in the icon's size.
                        let centre = bg.map(|g| {
                            let d = even(metrics.icon * s);
                            Bounds::new(
                                point(
                                    g.origin.x + (g.size.width - d) / 2.,
                                    g.origin.y + (g.size.height - d) / 2.,
                                ),
                                size(d, d),
                            )
                        });
                        for part in parts.iter().filter(|p| p.opacity > 0.) {
                            // (holds, part) → drawn where: a label-only button has no icon and shows only its idle
                            // label; its spinner sits on the centre.
                            let at = match (holds, part.name) {
                                (Holds::Label, "icon" | "label-loading" | "label-done") => continue,
                                (Holds::Label, "spinner") => centre.unwrap_or(part.bounds),
                                (Holds::Label | Holds::Icon(_), _) => part.bounds,
                            };
                            let b = logical(&at);
                            // Part → how it is drawn. A new part adds a row.
                            match part.name {
                                "pulse" => {
                                    let spread = (part.bounds.size.height
                                        - bg.map_or(0., |b| b.size.height))
                                        / 2.
                                        / s;
                                    window.paint_quad(cx.theme().radius.shaped(gpui::quad(
                                        b,
                                        gpui::Corners::all(radius(spread)),
                                        gpui::transparent_black(),
                                        gpui::Edges::all(px(spread)),
                                        Hsla {
                                            a: 0.5 * part.opacity,
                                            ..paints.pulse
                                        },
                                        gpui::BorderStyle::Solid,
                                    )));
                                }
                                "bg" => window.paint_quad(
                                    cx.theme().radius.shaped(edged(
                                        gpui::fill(b, fill)
                                            .corner_radii(gpui::Corners::all(radius(0.))),
                                        cx,
                                    )),
                                ),
                                "ring" => {
                                    let grow = metrics.ring_gap + metrics.ring_w;
                                    window.paint_quad(cx.theme().radius.shaped(gpui::quad(
                                        b,
                                        gpui::Corners::all(radius(grow)),
                                        gpui::transparent_black(),
                                        gpui::Edges::all(px(dev(metrics.ring_w * s) / s)),
                                        paints.ring,
                                        gpui::BorderStyle::Solid,
                                    )));
                                }
                                "icon" if glyph.is_some() => {
                                    let color = Hsla {
                                        a: paints.label.a * part.opacity,
                                        ..paints.label
                                    };
                                    crate::feedback::paint_named(
                                        window,
                                        cx,
                                        glyph.unwrap_or_default(),
                                        &part.bounds,
                                        s,
                                        color,
                                    );
                                }
                                "icon" => {
                                    let sk = model.skeleton();
                                    let color = Hsla {
                                        a: paints.label.a * part.opacity,
                                        ..paints.label
                                    };
                                    for half in sk.chunks(8) {
                                        let pts: Vec<(f32, f32)> =
                                            half.chunks(2).map(|p| (p[0], p[1])).collect();
                                        stroke(window, b, &pts, metrics.stroke, color);
                                    }
                                }
                                "spinner" => {
                                    let (rot, off, len) = model.spinner();
                                    let color = Hsla {
                                        a: paints.label.a * part.opacity,
                                        ..paints.label
                                    };
                                    stroke(
                                        window,
                                        b,
                                        &spin_polyline(rot, off, len),
                                        metrics.stroke,
                                        color,
                                    );
                                }
                                "label-idle" | "label-loading" | "label-done" => {
                                    let i = match part.name {
                                        "label-idle" => 0,
                                        "label-loading" => 1,
                                        _ => 2,
                                    };
                                    let line = &lines[i];
                                    let line_h = px(metrics.label_row);
                                    // Origin so the baseline lands on the cap box's bottom (a whole pixel).
                                    let top = f32::from(line_h - line.ascent - line.descent) / 2.
                                        + f32::from(line.ascent);
                                    let origin =
                                        point(b.origin.x, b.origin.y + b.size.height - px(top));
                                    let painted =
                                        window.with_element_opacity(Some(part.opacity), |window| {
                                            line.paint(
                                                origin,
                                                line_h,
                                                TextAlign::Left,
                                                None,
                                                window,
                                                cx,
                                            )
                                        });
                                    if let Err(error) = painted {
                                        log::warn!("elastic button: {error}");
                                    }
                                }
                                _ => {}
                            }
                        }
                        if let Some(hook) = &on_parts {
                            hook(&parts, window, cx);
                        }
                        if model.moving() && matches!(paint_state.read(cx).clock, Clock::Live(_)) {
                            window.request_animation_frame();
                        }
                        let (press_state, hit) = (paint_state.clone(), hitbox.bounds);
                        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                            if phase.bubble()
                                && event.button == MouseButton::Left
                                && hitbox.is_hovered(window)
                            {
                                press_state.update(cx, |s, cx| {
                                    window.focus(&s.focus, cx);
                                    s.input(ButtonInput::Press, cx)
                                });
                            }
                        });
                        if model.pointer == Pointer::Pressed {
                            let move_state = paint_state.clone();
                            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                                if phase.bubble() {
                                    let inside = hit.contains(&event.position);
                                    move_state.update(cx, |s, cx| {
                                        if !inside && s.model.pointer == Pointer::Pressed {
                                            s.input(ButtonInput::Hover(false), cx)
                                        }
                                    });
                                }
                            });
                        }
                        // Every frame: a touch tap's up comes in the same frame as its down.
                        let up_state = paint_state.clone();
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                            if phase.bubble() && event.button == MouseButton::Left {
                                up_state.update(cx, |s, cx| {
                                    if s.model.pointer == Pointer::Pressed {
                                        s.input(ButtonInput::Release, cx)
                                    }
                                });
                            }
                        });
                    },
                )
                .size_full(),
            );
        // The tap area takes the button's width rule, so a filling button's area fills the column too.
        sizing
            .apply(div(), shown_w.max(metrics.height), widths[0], max_w)
            .flex()
            .items_center()
            .justify_center()
            .min_w(target)
            .min_h(target)
            .child(button)
    }
}
