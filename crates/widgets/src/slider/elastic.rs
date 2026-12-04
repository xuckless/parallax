// The volume slider's feel is ported from the owner's design (widgets.tsx `ElasticSlider`, ultra.css `.ur-slider*`):
// the knob follows the finger while held, rubber-bands past both ends, stretches with speed and springs home on
// release; the value bubble shows while held and the value text hides. Same names and constants where kept.
// Changed ("calmer", owner, 2026-12-04): stretch up to 12% instead of 55%, damping raised so the settle is short,
// a small squash on release, a press that jumps the knob does not count as speed, and the stretch is symmetric about
// the fill's end (the original's 70%/30% transform origin would move the thumb off it). Added: the bubble follows a
// beat later (Overlap), a fixed-step clock so any time can be replayed, and every part snapped to device pixels.

//! The elastic slider: one value, horizontal, the owner's design made calmer. Its motion is a pure model
//! ([`ElasticModel`]) advanced by an explicit clock, so a harness can replay recorded input at any time, and its
//! geometry is a pure function ([`elastic_parts`]) of that model, in the device pixels it is drawn on.

use gpui::{
    App, Bounds, Context, Entity, EventEmitter, FocusHandle, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TextAlign, TextRun, Window, canvas, div, point,
    px, size,
};
use parallax_motion::touch_physics::{SpringState, band_clamp, spring_step};

use super::{SliderEvent, SliderValue};
use crate::ActiveTheme as _;

/// The fixed physics step: 0.25 ms, so a quarter of a 240 Hz frame is still a whole number of steps.
pub const STEP: f64 = 1. / 4000.;

/// The feel's numbers. Defaults are the calmer feel; the harness tunes them live.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElasticTuning {
    /// Most the knob stretches with speed (the original's 0.55).
    pub stretch_max: f32,
    /// Speed (px/s) per unit of stretch (the original's 1500).
    pub stretch_speed: f32,
    /// Rubber band asymptote past either end, px (the original's 26).
    pub band: f32,
    /// The knob's spring home after release: stiffness, damping (the original's 300, 15).
    pub settle: (f32, f32),
    /// The stretch spring (the original's 700, 24).
    pub stretch_spring: (f32, f32),
    /// Velocity kicked into the stretch on release, per second: the small squash.
    pub release_squash: f32,
    /// The bubble's follow spring: it settles a beat after the knob (Overlap).
    pub detail: (f32, f32),
    /// Most the bubble trails the knob, px: a beat behind, never detached.
    pub detail_lag: f32,
    /// The bubble's show spring.
    pub fade: (f32, f32),
    /// The bubble's hide spring: about 20% faster than the show (owner's Encouraged #1).
    pub fade_out: (f32, f32),
}

impl ElasticTuning {
    /// The calmer feel the owner chose, every spring derived from its damping ratio ζ and settling time (rows in
    /// [`GEOMETRY`]): ω = 4 / (ζ·t) for an underdamped spring (2% band), ω = 5.83 / t critically damped; then
    /// k = ω², c = 2ζω.
    pub fn calm() -> Self {
        let spring = |zeta: f32, omega: f32| (omega * omega, 2. * zeta * omega);
        // Critically damped (ζ = 1): 2% settling at ω·t ≈ 5.83.
        let settle = 5.83 / SETTLE_TIME;
        let stretch = 4. / (STRETCH_ZETA * STRETCH_TIME);
        // Peak of an underdamped spring kicked with v0: v0/ω · exp(−ζ/√(1−ζ²) · atan(√(1−ζ²)/ζ)). Solved for v0.
        let wd = (1. - STRETCH_ZETA * STRETCH_ZETA).sqrt();
        let peak = (-STRETCH_ZETA / wd * (wd / STRETCH_ZETA).atan()).exp() / stretch;
        Self {
            stretch_max: 0.12,
            stretch_speed: 1500.,
            band: THUMB_D + U,
            settle: spring(SETTLE_ZETA, settle),
            stretch_spring: spring(STRETCH_ZETA, stretch),
            release_squash: SQUASH / peak,
            detail: spring(1., 2. / DETAIL_LAG_TIME),
            detail_lag: THUMB_D / 2.,
            fade: spring(1., 5.83 / FADE_TIME),
            fade_out: spring(1., 5.83 / (FADE_TIME * 0.8)),
        }
    }
}

// Base quantities. Every size and timing below is derived from these (rows in `GEOMETRY`).
/// Grid unit: even, so half of any multiple lands on a whole pixel at 1×.
const U: f32 = 2.;
/// Minimum touch target (Apple HIG 44 pt; above WCAG 2.5.8's 24 px).
const TARGET: f32 = 44.;
/// The golden ratio.
const PHI: f32 = 1.618_034;
const TRACK_H: f32 = 3. * U;
const THUMB_D: f32 = 4. * TRACK_H;
const FONT: f32 = 14.;
/// even(font·√2) = 20: rounded to the nearest even pixel.
const LABEL_ROW: f32 = 2. * ((FONT * std::f32::consts::SQRT_2 / 2. + 0.5) as i32) as f32;
const BUBBLE_H: f32 = TARGET / 2.;
/// even(bubble_h·φ) = 36.
const BUBBLE_W: f32 = 2. * ((BUBBLE_H * PHI / 2. + 0.5) as i32) as f32;
/// floor(bubble_h/φ²) = 8 (8.4: floor keeps it under the bubble's half height of 11 with room for the text).
const BUBBLE_R: f32 = (BUBBLE_H / (PHI * PHI)) as i32 as f32;
const SETTLE_ZETA: f32 = 1.;
const SETTLE_TIME: f32 = 0.3;
const STRETCH_ZETA: f32 = 0.7;
const STRETCH_TIME: f32 = 0.2;
const SQUASH: f32 = 0.04;
const DETAIL_LAG_TIME: f32 = 0.1;
const FADE_TIME: f32 = 0.2;

/// When a row of [`GEOMETRY`] holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// Every frame.
    Always,
    /// At rest (nothing moving).
    Rest,
    /// At rest at the minimum.
    RestAtMin,
    /// At rest at the maximum.
    RestAtMax,
    /// While the bubble is fully shown.
    Shown,
    /// A number of the feel, not measured on screen.
    Spec,
}

/// A part's edge or centre line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Left edge.
    Left,
    /// Right edge.
    Right,
    /// Top edge.
    Top,
    /// Centre, x.
    CentreX,
    /// Centre, y.
    CentreY,
}

/// How a row is measured on the drawn parts, logical px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Measure {
    /// A part's width.
    Width(&'static str),
    /// A part's height.
    Height(&'static str),
    /// A part's corner radius as drawn (half its shorter side).
    Radius(&'static str),
    /// From one edge to another: `to − from`.
    Distance((&'static str, Side), (&'static str, Side)),
    /// Not on screen (a timing or a ratio).
    None,
}

/// One dimension: its value, its derivation and why.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    /// The part it belongs to (the harness lists a hovered part's rows).
    pub part: &'static str,
    /// What it is.
    pub name: &'static str,
    /// Its value (logical px unless the formula says otherwise).
    pub value: f32,
    /// Allowed difference when measured.
    pub tolerance: f32,
    /// How it is derived from the base quantities.
    pub formula: &'static str,
    /// Why, citing the source.
    pub reason: &'static str,
    /// When it holds.
    pub when: When,
    /// How it is measured.
    pub measure: Measure,
}

const fn rule(
    part: &'static str,
    name: &'static str,
    value: f32,
    formula: &'static str,
    reason: &'static str,
    when: When,
    measure: Measure,
) -> Rule {
    Rule {
        part,
        name,
        value,
        tolerance: 0.001,
        formula,
        reason,
        when,
        measure,
    }
}

/// The slider's geometry table: every size, position, gap, radius and timing, derived. Add a row per new dimension;
/// the harness shows a part's rows (J) and its report checks every measured row in every recorded frame.
pub const GEOMETRY: &[Rule] = &[
    rule(
        "base",
        "u (grid unit)",
        U,
        "u = 2",
        "Pixel grid: an even unit puts half of any multiple on a whole pixel at 1x.",
        When::Spec,
        Measure::None,
    ),
    rule(
        "base",
        "target",
        TARGET,
        "T = 44",
        "Minimum touch target: Apple HIG 44 pt (Material 48 dp, WCAG 2.5.8 24 px minimum).",
        When::Spec,
        Measure::None,
    ),
    rule(
        "rail",
        "track height",
        TRACK_H,
        "track_h = 3u",
        "Pixel grid (even, centred on a whole pixel); owner's design 6 px. Owner's Avoid #8: no border on it.",
        When::Always,
        Measure::Height("rail"),
    ),
    rule(
        "rail",
        "track radius",
        TRACK_H / 2.,
        "track_r = track_h / 2",
        "A capsule: radius is half the height. Owner's Avoid #1 allows it: a slider track is a real groove, a capsule in the world.",
        When::Always,
        Measure::Radius("rail"),
    ),
    rule(
        "fill",
        "fill height",
        TRACK_H,
        "fill_h = track_h",
        "The fill is the track's own band, coloured.",
        When::Always,
        Measure::Height("fill"),
    ),
    rule(
        "fill",
        "fill radius",
        TRACK_H / 2.,
        "fill_r = track_r",
        "Concentric with the track (same inset 0, same radius).",
        When::Always,
        Measure::Radius("fill"),
    ),
    rule(
        "fill",
        "fill start",
        0.,
        "fill_left − track_left = 0",
        "Owner 2026-12-04: no gap between the left side and the knob; the fill starts at the track's edge.",
        When::Always,
        Measure::Distance(("rail", Side::Left), ("fill", Side::Left)),
    ),
    rule(
        "fill",
        "fill end on knob centre",
        0.,
        "knob_cx − fill_right = 0",
        "Owner's design (fill width = knob x): the fill runs under the knob to its centre.",
        When::Always,
        Measure::Distance(("fill", Side::Right), ("thumb", Side::CentreX)),
    ),
    rule(
        "fill",
        "fill centre on track centre",
        0.,
        "fill_cy − track_cy = 0",
        "Shared centre line.",
        When::Always,
        Measure::Distance(("rail", Side::CentreY), ("fill", Side::CentreY)),
    ),
    rule(
        "thumb",
        "knob diameter",
        THUMB_D,
        "thumb_d = 4·track_h",
        "Modular scale x2 twice from the track (owner's 24 px); even, so it centres on a whole pixel. Hit area is the 44 px target (Fitts).",
        When::Rest,
        Measure::Width("thumb"),
    ),
    rule(
        "thumb",
        "knob height",
        THUMB_D,
        "thumb_h = thumb_d at rest; thumb_d/√stretch moving",
        "Owner's Encouraged #5: the knob stretches with speed, area kept (scale(s, 1/√s)).",
        When::Rest,
        Measure::Height("thumb"),
    ),
    rule(
        "thumb",
        "knob radius",
        THUMB_D / 2.,
        "thumb_r = thumb_d / 2",
        "A circle (owner's Avoid #16: no squircle). Owner's Encouraged #4: no 0.97 press scale, physics owns the knob's transform.",
        When::Rest,
        Measure::Radius("thumb"),
    ),
    rule(
        "thumb",
        "knob on track centre",
        0.,
        "knob_cy − track_cy = 0",
        "Shared centre line, every frame.",
        When::Always,
        Measure::Distance(("rail", Side::CentreY), ("thumb", Side::CentreY)),
    ),
    rule(
        "thumb",
        "flush left at 0",
        0.,
        "knob_left − track_left = 0",
        "Owner 2026-12-04: the knob sits flush with the track's left edge; travel = track_w − thumb_d.",
        When::RestAtMin,
        Measure::Distance(("rail", Side::Left), ("thumb", Side::Left)),
    ),
    rule(
        "thumb",
        "flush right at max",
        0.,
        "track_right − knob_right = 0",
        "The same at the other end.",
        When::RestAtMax,
        Measure::Distance(("thumb", Side::Right), ("rail", Side::Right)),
    ),
    rule(
        "area",
        "pointer area height",
        TARGET,
        "area_h = T",
        "Fitts / Apple HIG: the whole 44 px row takes the press, not just the 24 px knob.",
        When::Spec,
        Measure::None,
    ),
    rule(
        "rail",
        "track centre from label top",
        LABEL_ROW + TRACK_H + TARGET / 2.,
        "label_row + gap + T/2",
        "The track runs on the pointer area's centre line (T/2 = 22, whole px).",
        When::Always,
        Measure::Distance(("label", Side::Top), ("rail", Side::CentreY)),
    ),
    rule(
        "label",
        "font size",
        FONT,
        "font = 14",
        "Owner's design (ultra.css 14 px); Material body 14. Owner's Avoid #4: no negative kerning (not display type); Avoid #18: label in sentence case.",
        When::Spec,
        Measure::None,
    ),
    rule(
        "label",
        "label row",
        LABEL_ROW,
        "even(font·√2)",
        "No HCI rule fixes a one-line label's box: √2 ≈ 1.41 is inside the 1.3–1.5 UI line-height band and lands on an even pixel.",
        When::Always,
        Measure::Height("label"),
    ),
    rule(
        "label",
        "label on track left",
        0.,
        "label_left − track_left = 0",
        "Shared left edge (alignment).",
        When::Rest,
        Measure::Distance(("rail", Side::Left), ("label", Side::Left)),
    ),
    rule(
        "value",
        "value on track right",
        0.,
        "track_right − value_right = 0",
        "Shared right edge (alignment). Owner's Avoid #17: tabular digits, so the right edge holds while the number changes.",
        When::Rest,
        Measure::Distance(("value", Side::Right), ("rail", Side::Right)),
    ),
    rule(
        "value",
        "value on label centre",
        0.,
        "value_cy − label_cy = 0",
        "One baseline row.",
        When::Always,
        Measure::Distance(("label", Side::CentreY), ("value", Side::CentreY)),
    ),
    rule(
        "label",
        "gap under label",
        TRACK_H,
        "gap = track_h",
        "One step of the same scale (owner's 6 px).",
        When::Spec,
        Measure::None,
    ),
    rule(
        "bubble",
        "bubble height",
        BUBBLE_H,
        "bubble_h = T/2",
        "Half the touch target: the label belongs to the target's scale.",
        When::Shown,
        Measure::Height("bubble"),
    ),
    rule(
        "bubble",
        "bubble width",
        BUBBLE_W,
        "even(bubble_h·φ)",
        "Golden ratio (22·1.618 = 35.6, even 36); fits \"100\" with padding (owner's min-width 36).",
        When::Shown,
        Measure::Width("bubble"),
    ),
    rule(
        "bubble",
        "bubble radius",
        BUBBLE_R,
        "floor(bubble_h / φ²)",
        "Golden ratio (22 / 2.618 = 8.4, whole px 8); owner's 8 px.",
        When::Spec,
        Measure::None,
    ),
    rule(
        "bubble",
        "bubble over knob",
        0.,
        "|bubble_cx − knob_cx| ≤ thumb_d/2",
        "Overlap: the bubble trails a beat, never more than half a knob (it stays attached).",
        When::Always,
        Measure::Distance(("thumb", Side::CentreX), ("bubble", Side::CentreX)),
    ),
    rule(
        "bubble-text",
        "bubble text centred",
        0.,
        "text_cx − bubble_cx = 0 (±0.5)",
        "Optical centring within the half pixel the text grid allows.",
        When::Shown,
        Measure::Distance(("bubble", Side::CentreX), ("bubble-text", Side::CentreX)),
    ),
    rule(
        "bubble",
        "bubble rise",
        2. * U,
        "2u",
        "Owner's design (translate 4 px); one grid step pair.",
        When::Spec,
        Measure::None,
    ),
    rule(
        "bubble",
        "bubble font",
        12.,
        "12",
        "Owner's 12.5 px rounded to a whole pixel (pixel grid).",
        When::Spec,
        Measure::None,
    ),
    rule(
        "motion",
        "settle ζ",
        SETTLE_ZETA,
        "ζ = 1 (critically damped)",
        "Owner's Encouraged #13: no bounce on everyday UI; the knob lands without overshoot.",
        When::Spec,
        Measure::None,
    ),
    rule(
        "motion",
        "settle time",
        SETTLE_TIME,
        "t = 0.3 s; ω = 5.83/t, k = ω², c = 2ω",
        "Material medium duration 300 ms.",
        When::Spec,
        Measure::None,
    ),
    rule(
        "motion",
        "stretch ζ, time",
        STRETCH_TIME,
        "ζ = 0.7, t = 0.2 s",
        "Material short duration 200 ms. Owner's Encouraged #13: overshoot only where it is the point (the squash), damped (ζ 0.7, 4.6%).",
        When::Spec,
        Measure::None,
    ),
    rule(
        "motion",
        "release squash",
        SQUASH,
        "peak 4%: v0 = 0.04·ω / exp(−ζ/√(1−ζ²)·atan(√(1−ζ²)/ζ))",
        "Owner's Encouraged #13 (overshoot where it is the point, damped) and #5; 4% is just over the ~3% Weber fraction for length: felt, not a wobble.",
        When::Spec,
        Measure::None,
    ),
    rule(
        "motion",
        "stretch max",
        0.12,
        "12%",
        "Owner's Encouraged #5: stretch knobs 12% with speed.",
        When::Spec,
        Measure::None,
    ),
    rule(
        "motion",
        "rubber band",
        THUMB_D + U,
        "band = thumb_d + u",
        "Owner's Encouraged #19: rubber band at edges; the asymptote is one knob and a grid unit (owner's 26 px).",
        When::Spec,
        Measure::None,
    ),
    rule(
        "motion",
        "bubble lag",
        DETAIL_LAG_TIME,
        "2/ω = 0.1 s, ζ = 1",
        "Overlap: details a beat later; the owner's follow-through staggers are 70–120 ms.",
        When::Spec,
        Measure::None,
    ),
    rule(
        "value",
        "value swap",
        0.,
        "none",
        "Owner's Encouraged #18 (crossfade + blur for swaps) is NOT applied: while dragging the number changes every frame and a crossfade would smear it; it applies to discrete swaps, which this slider has none of yet.",
        When::Spec,
        Measure::None,
    ),
    rule(
        "motion",
        "bubble fade",
        FADE_TIME,
        "critically damped, 5.83/ω = 0.2 s",
        "The owner's bubble transition, 0.2 s in; owner's Encouraged #1: the exit is 20% faster (0.16 s), critically damped like an ease-out.",
        When::Spec,
        Measure::None,
    ),
];

/// The value `rule` measures on `parts` (logical px, at `scale`), if its parts are drawn.
pub fn measure(rule: &Rule, parts: &[Part], scale: f32) -> Option<f32> {
    let find = |name: &str| parts.iter().find(|p| p.name == name && p.opacity > 0.);
    let edge = |(name, side): (&str, Side)| {
        let b = find(name)?.bounds;
        Some(match side {
            Side::Left => b.origin.x,
            Side::Right => b.origin.x + b.size.width,
            Side::Top => b.origin.y,
            Side::CentreX => b.origin.x + b.size.width / 2.,
            Side::CentreY => b.origin.y + b.size.height / 2.,
        })
    };
    let px = match rule.measure {
        Measure::Width(name) => find(name)?.bounds.size.width,
        Measure::Height(name) => find(name)?.bounds.size.height,
        Measure::Radius(name) => {
            let b = find(name)?.bounds;
            b.size.width.min(b.size.height) / 2.
        }
        Measure::Distance(from, to) => edge(to)? - edge(from)?,
        Measure::None => return None,
    };
    Some(px / scale)
}

/// Whether `rule` holds for `model` now.
pub fn applies(rule: &Rule, model: &ElasticModel) -> bool {
    let rest = !model.moving();
    match rule.when {
        When::Always => true,
        When::Rest => rest,
        When::RestAtMin => rest && model.fraction() <= 0.,
        When::RestAtMax => rest && model.fraction() >= 1.,
        When::Shown => model.shown.x >= 0.999,
        When::Spec => false,
    }
}

/// The allowed difference: the bubble may trail by half a knob, centred text by half a pixel.
pub fn tolerance(rule: &Rule) -> f32 {
    match rule.name {
        "bubble over knob" => THUMB_D / 2.,
        "bubble text centred" => 0.5,
        _ => rule.tolerance,
    }
}

/// Sizes, logical px, from the owner's design (ultra.css): a 14 px label row, a 44 px pointer area, a 6 px track, a
/// 24 px thumb (no ring: it read as a gap), a 36 × 22 bubble that sits 2 px into the area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElasticMetrics {
    /// Label row height.
    pub label_row: f32,
    /// Gap under the label row.
    pub gap: f32,
    /// Pointer area height; the track runs along its centre line.
    pub area: f32,
    /// Track thickness.
    pub track: f32,
    /// Thumb diameter at rest.
    pub thumb: f32,
    /// Bubble width and height.
    pub bubble: (f32, f32),
    /// How far the bubble rises as it shows.
    pub bubble_rise: f32,
    /// Label and value font size.
    pub font: f32,
    /// Bubble font size.
    pub bubble_font: f32,
}

impl ElasticMetrics {
    /// The owner's design, derived (rows in [`GEOMETRY`]).
    pub const DESIGN: Self = Self {
        label_row: LABEL_ROW,
        gap: TRACK_H,
        area: TARGET,
        track: TRACK_H,
        thumb: THUMB_D,
        bubble: (BUBBLE_W, BUBBLE_H),
        bubble_rise: 2. * U,
        font: FONT,
        bubble_font: 12.,
    };

    /// The widget's height.
    pub fn height(&self) -> f32 {
        self.label_row + self.gap + self.area
    }
}

/// Who moves the knob: the finger while held, else its spring toward a resting fraction of the track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// A pointer holds the knob at `raw` px along the track (unclamped).
    Held {
        /// Pointer position along the track, px.
        raw: f32,
    },
    /// The knob springs toward `target`, a fraction of the track.
    Free {
        /// Resting fraction, 0..=1.
        target: f32,
    },
}

/// One input to the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    /// A pointer pressed at `raw` px along the track.
    Press(f32),
    /// The held pointer moved to `raw` px along the track.
    Move(f32),
    /// The pointer let go.
    Release,
    /// Keys or the app set the resting fraction.
    Jump(f32),
    /// The track's width became this many px.
    Width(f32),
}

/// An input at a time on the model's clock, seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timed {
    /// When, seconds.
    pub t: f64,
    /// What.
    pub input: Input,
}

/// The slider's motion: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct ElasticModel {
    /// The feel.
    pub tuning: ElasticTuning,
    /// Track width, px.
    pub width: f32,
    /// The clock time the model has reached, seconds.
    pub time: f64,
    /// Who moves the knob.
    pub hold: Hold,
    /// The knob along the track, px.
    pub x: SpringState,
    /// The knob's stretch (1 = round).
    pub stretch: SpringState,
    /// The bubble along the track, px.
    pub bubble: SpringState,
    /// The bubble's presence, 0..=1.
    pub shown: SpringState,
    /// Filtered knob speed, px/s.
    pub velocity: f32,
}

impl ElasticModel {
    /// At rest at `fraction`, at time `t`.
    pub fn new(fraction: f32, t: f64) -> Self {
        let at_rest = |x| SpringState { x, v: 0. };
        Self {
            tuning: ElasticTuning::calm(),
            width: 0.,
            time: t,
            hold: Hold::Free { target: fraction },
            x: at_rest(0.),
            stretch: at_rest(1.),
            bubble: at_rest(0.),
            shown: at_rest(0.),
            velocity: 0.,
        }
    }

    /// The fraction the value reads: the knob while held, else where it rests.
    pub fn fraction(&self) -> f32 {
        match self.hold {
            Hold::Held { .. } if self.width > 0. => (self.x.x / self.width).clamp(0., 1.),
            Hold::Held { .. } => 0.,
            Hold::Free { target } => target,
        }
    }

    /// Whether anything still moves.
    pub fn moving(&self) -> bool {
        let rest = |s: &SpringState, at: f32| s.v == 0. && s.x == at;
        let home = match self.hold {
            Hold::Held { .. } => return true,
            Hold::Free { target } => target * self.width,
        };
        !(rest(&self.x, home)
            && rest(&self.stretch, 1.)
            && rest(&self.bubble, self.x.x)
            && rest(&self.shown, 0.)
            && self.velocity == 0.)
    }

    /// Steps the springs up to `t` (whole steps; the rest waits for the next call).
    pub fn advance_to(&mut self, t: f64) {
        while self.time + STEP <= t + 1e-9 {
            self.step(STEP as f32);
            self.time += STEP;
        }
    }

    /// Advances to `timed.t`, then applies its input.
    pub fn apply(&mut self, timed: Timed) {
        self.advance_to(timed.t);
        match timed.input {
            Input::Press(raw) => {
                self.hold = Hold::Held { raw };
                // A press away from the knob jumps it to the finger: that jump is not speed.
                self.x = SpringState {
                    x: band_clamp(raw, 0., self.width, self.tuning.band),
                    v: 0.,
                };
            }
            Input::Move(raw) => {
                if let Hold::Held { .. } = self.hold {
                    self.hold = Hold::Held { raw };
                }
            }
            Input::Release => {
                if let Hold::Held { .. } = self.hold {
                    self.hold = Hold::Free {
                        target: self.fraction(),
                    };
                    self.stretch.v -= self.tuning.release_squash;
                }
            }
            Input::Jump(fraction) => {
                self.hold = Hold::Free {
                    target: fraction.clamp(0., 1.),
                };
            }
            Input::Width(width) => {
                // As the original's ResizeObserver: the knob lands on its value at the new width, without motion.
                self.width = width;
                self.x = SpringState {
                    x: self.fraction() * width,
                    v: 0.,
                };
                self.bubble = self.x;
            }
        }
    }

    /// The original's frame loop body, frame-rate independent: one fixed step of `dt` seconds.
    fn step(&mut self, dt: f32) {
        let tuning = self.tuning;
        let before = self.x.x;
        let held = match self.hold {
            Hold::Held { raw } => {
                self.x = SpringState {
                    x: band_clamp(raw, 0., self.width, tuning.band),
                    v: 0.,
                };
                true
            }
            Hold::Free { target } => {
                let (k, c) = tuning.settle;
                spring_step(&mut self.x, target * self.width, k, c, dt);
                false
            }
        };
        // The original filters per 60 Hz frame: vel = vel·0.6 + inst·0.4. The same filter for any step length.
        let inst = (self.x.x - before) / dt;
        let keep = 0.6f32.powf(dt * 60.);
        self.velocity = self.velocity * keep + inst * (1. - keep);
        if self.velocity.abs() < 0.5 && !held {
            self.velocity = 0.;
        }
        let stretch = 1. + (self.velocity.abs() / tuning.stretch_speed).min(tuning.stretch_max);
        let (k, c) = tuning.stretch_spring;
        spring_step(&mut self.stretch, stretch, k, c, dt);
        let (k, c) = tuning.detail;
        spring_step(&mut self.bubble, self.x.x, k, c, dt);
        let lag = tuning.detail_lag;
        self.bubble.x = self.bubble.x.clamp(self.x.x - lag, self.x.x + lag);
        let (k, c) = if held { tuning.fade } else { tuning.fade_out };
        spring_step(&mut self.shown, if held { 1. } else { 0. }, k, c, dt);
    }
}

/// A drawn part, in device pixels, exactly as GPUI rasterizes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// Its name: `rail`, `fill`, `ring`, `thumb`, `bubble`, `bubble-text`, `label`, `value`.
    pub name: &'static str,
    /// Bounds, device px.
    pub bounds: Bounds<f32>,
    /// Opacity it is drawn with (0 = not drawn).
    pub opacity: f32,
}

/// What [`elastic_parts`] needs besides the model.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    /// The widget's top-left, logical px.
    pub origin: Point<Pixels>,
    /// The widget's width, logical px.
    pub width: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Sizes.
    pub metrics: ElasticMetrics,
    /// The label (empty for none).
    pub label: &'a str,
    /// The value as shown (value text and bubble).
    pub value: &'a str,
    /// A text's width in logical px at a font size: the window's text system.
    pub measure: &'a dyn Fn(&str, f32) -> f32,
}

/// Rounds to whole device pixels as the slider places its parts.
fn dev(v: f32) -> f32 {
    v.round()
}

/// Rounds to an even number of device pixels, so a part centred on a whole pixel keeps both edges whole.
fn even(v: f32) -> f32 {
    (v / 2.).round() * 2.
}

fn rect(left: f32, top: f32, w: f32, h: f32) -> Bounds<f32> {
    Bounds::new(point(left, top), size(w, h))
}

/// The slider's parts for `model`, in drawing order. Every edge is a whole device pixel and every centred part has
/// an even size about a whole-pixel centre, so GPUI's edge snapping draws exactly these rectangles.
pub fn elastic_parts(model: &ElasticModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let m = frame.metrics;
    let (ox, oy) = (
        dev(f32::from(frame.origin.x) * s),
        dev(f32::from(frame.origin.y) * s),
    );
    let w = dev(frame.width * s);
    let row = dev(m.label_row * s);
    let area_top = oy + row + dev(m.gap * s);
    let cy = area_top + dev(m.area * s / 2.);
    let track = even(m.track * s);
    // The knob travels inside the track: at 0 its left edge is flush with the track's, at the end its right edge.
    // The model's x is the travel (0 to track minus knob); the fill always starts at the track's edge and ends at the
    // knob's centre, so it runs under the knob and never leaves a gap. Banded or stretched past an end, the track
    // follows the knob's edge.
    let d = even(m.thumb * s);
    let x = dev(model.x.x * s);
    let knob = ox + d / 2. + x;
    let sx = model.stretch.x;
    let (tw, th) = (even(m.thumb * s * sx), even(m.thumb * s / sx.sqrt()));
    let rail_left = ox.min(knob - tw / 2.);
    let rail_right = (ox + w).max(knob + tw / 2.);
    let (bw, bh) = (even(m.bubble.0 * s), dev(m.bubble.1 * s));
    // The bubble follows the knob past the ends too (no clamp): it trails, never detaches.
    let bx = ox + d / 2. + dev(model.bubble.x * s);
    let shown = model.shown.x.clamp(0., 1.);
    let b_bottom = area_top + dev(U * s) + dev((1. - shown) * m.bubble_rise * s);
    let measure = |text: &str, font: f32| (frame.measure)(text, font) * s;
    let (label_w, value_w, bubble_text_w) = (
        measure(frame.label, m.font),
        measure(frame.value, m.font),
        measure(frame.value, m.bubble_font),
    );
    let centred = |cx: f32, width: f32| cx - dev(width / 2.);
    let mut parts = vec![
        Part {
            name: "label",
            bounds: rect(ox, oy, dev(label_w), row),
            opacity: if frame.label.is_empty() { 0. } else { 1. },
        },
        // The value stays and updates every frame; the bubble repeats it at the knob while held.
        Part {
            name: "value",
            bounds: rect(ox + w - dev(value_w), oy, dev(value_w), row),
            opacity: 1.,
        },
        Part {
            name: "rail",
            bounds: rect(rail_left, cy - track / 2., rail_right - rail_left, track),
            opacity: 1.,
        },
        Part {
            name: "fill",
            bounds: rect(rail_left, cy - track / 2., knob - rail_left, track),
            opacity: 1.,
        },
        Part {
            name: "thumb",
            bounds: rect(knob - tw / 2., cy - th / 2., tw, th),
            opacity: 1.,
        },
        Part {
            name: "bubble",
            bounds: rect(bx - bw / 2., b_bottom - bh, bw, bh),
            opacity: shown,
        },
        Part {
            name: "bubble-text",
            bounds: rect(
                centred(bx, bubble_text_w),
                b_bottom - bh,
                dev(bubble_text_w),
                bh,
            ),
            opacity: shown,
        },
    ];
    parts.retain(|part| part.bounds.size.width >= 0.);
    parts
}

/// The elastic slider's state: value range and step, the motion model and its clock.
pub struct ElasticSliderState {
    min: f32,
    max: f32,
    step: f32,
    /// The motion.
    pub model: ElasticModel,
    /// Where time comes from.
    pub clock: Clock,
    /// Every input since recording began, when recording.
    pub journal: Option<Vec<Timed>>,
    focus: FocusHandle,
    last: f32,
}

/// The model's clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Clock {
    /// Seconds since the app's epoch, read from the system clock every frame.
    Live(web_time::Instant),
    /// A time a harness sets; nothing advances on its own.
    Virtual(f64),
}

impl Clock {
    /// The time now, seconds.
    pub fn now(&self) -> f64 {
        match self {
            Clock::Live(epoch) => epoch.elapsed().as_secs_f64(),
            Clock::Virtual(t) => *t,
        }
    }
}

impl EventEmitter<SliderEvent> for ElasticSliderState {}

impl ElasticSliderState {
    /// 0..=100 in steps of 1, at `value`, on the live clock.
    pub fn new(value: f32, cx: &mut Context<Self>) -> Self {
        let clock = Clock::Live(web_time::Instant::now());
        Self {
            min: 0.,
            max: 100.,
            step: 1.,
            model: ElasticModel::new(value / 100., clock.now()),
            clock,
            journal: None,
            focus: cx.focus_handle(),
            last: value,
        }
    }

    /// The value: the knob's while held, else where it rests, on the step grid.
    pub fn value(&self) -> f32 {
        self.value_of(&self.model)
    }

    /// The value `model` shows (a replayed model, for a harness).
    pub fn value_of(&self, model: &ElasticModel) -> f32 {
        let raw = self.min + model.fraction() * (self.max - self.min);
        super::snap_to_step(raw, self.min, self.max, self.step)
    }

    /// Applies `input` now: records it, advances the model, emits the value events.
    pub fn input(&mut self, input: Input, cx: &mut Context<Self>) {
        let timed = Timed {
            t: self.clock.now(),
            input,
        };
        if let Some(journal) = &mut self.journal {
            journal.push(timed);
        }
        self.model.apply(timed);
        if let Input::Release = input {
            // The knob rests on the step grid, as the original rounds to whole percent on release.
            let fraction = (self.value() - self.min) / (self.max - self.min);
            self.model.hold = Hold::Free { target: fraction };
        }
        let value = self.value();
        let event = match input {
            Input::Press(_) => Some(SliderEvent::Start(SliderValue::Single(value))),
            Input::Release | Input::Jump(_) => {
                Some(SliderEvent::Release(SliderValue::Single(value)))
            }
            Input::Move(_) | Input::Width(_) => None,
        };
        if let Some(event) = event {
            cx.emit(event);
        }
        if value != self.last {
            self.last = value;
            cx.emit(SliderEvent::Change(SliderValue::Single(value)));
        }
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let step = if event.keystroke.modifiers.shift {
            10.
        } else {
            self.step
        };
        let value = self.value();
        // The original's key map: arrows step, shift ×10, page ±10, home and end.
        let target = match event.keystroke.key.as_str() {
            "left" | "down" => value - step,
            "right" | "up" => value + step,
            "pagedown" => value - 10.,
            "pageup" => value + 10.,
            "home" => self.min,
            "end" => self.max,
            _ => return,
        };
        let target = target.clamp(self.min, self.max);
        self.input(Input::Jump((target - self.min) / (self.max - self.min)), cx);
    }
}

/// The font the slider's text is drawn in: the window's text style in the theme's family.
pub fn elastic_font(window: &Window, cx: &App) -> gpui::Font {
    let mut font = window.text_style().font();
    if let Some(family) = cx.theme().text.font_family.clone() {
        font.family = family;
    }
    // Owner's Avoid #17: numbers in tabular digits, so the value does not jitter as it changes.
    font.features = gpui::FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]));
    font
}

/// The parts hook: called each paint with the drawn parts (debug harnesses).
type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The elastic slider element.
#[derive(IntoElement)]
pub struct ElasticSlider {
    state: Entity<ElasticSliderState>,
    label: SharedString,
    width: f32,
    on_parts: Option<PartsHook>,
}

impl ElasticSlider {
    /// A slider over `state`, 300 px wide, labelled "Volume" as the owner's design.
    pub fn new(state: &Entity<ElasticSliderState>) -> Self {
        Self {
            state: state.clone(),
            label: "Volume".into(),
            width: 300.,
            on_parts: None,
        }
    }

    /// The label above the track; empty for none.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// The width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Debug hook: `hook` gets every drawn part each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

/// Colours per part, from the neutral theme's roles.
struct Paints {
    rail: Hsla,
    fill: Hsla,
    bubble: Hsla,
    bubble_text: Hsla,
    label: Hsla,
    value: Hsla,
}

impl RenderOnce for ElasticSlider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let metrics = ElasticMetrics::DESIGN;
        let colors = cx.theme().colors;
        let paints = Paints {
            rail: colors.secondary,
            fill: colors.primary,
            bubble: colors.foreground,
            bubble_text: colors.background,
            label: colors.muted_foreground,
            value: colors.foreground,
        };
        let state = self.state.clone();
        // The clock advances the model before anything is measured, so every part reads the same instant.
        state.update(cx, |s, _| {
            let now = s.clock.now();
            s.model.advance_to(now);
        });
        let (model, value, focus) = {
            let s = state.read(cx);
            (s.model.clone(), s.value(), s.focus.clone())
        };
        let font = elastic_font(window, cx);
        let label = self.label.clone();
        let width = self.width;
        let on_parts = self.on_parts;
        let held = matches!(model.hold, Hold::Held { .. });
        let paint_state = state.clone();
        let key_state = state.clone();
        div()
            .id(("elastic-slider", state.entity_id()))
            .track_focus(&focus)
            .role(Role::Slider)
            .aria_label(label.clone())
            .w(px(width))
            .h(px(metrics.height()))
            .on_key_down(move |event, _, cx| key_state.update(cx, |s, cx| s.key(event, cx)))
            .child(
                canvas(
                    move |bounds, window, _| {
                        let area = Bounds::new(
                            point(
                                bounds.origin.x,
                                bounds.origin.y + px(metrics.label_row + metrics.gap),
                            ),
                            size(bounds.size.width, px(metrics.area)),
                        );
                        window.insert_hitbox(area, gpui::HitboxBehavior::Normal)
                    },
                    move |bounds, hitbox, window, cx| {
                        let s = window.scale_factor();
                        let shape =
                            |text: SharedString, size: f32, color: Hsla, window: &mut Window| {
                                let run = TextRun {
                                    len: text.len(),
                                    font: font.clone(),
                                    color,
                                    background_color: None,
                                    underline: None,
                                    strikethrough: None,
                                };
                                window
                                    .text_system()
                                    .shape_line(text, px(size), &[run], None)
                            };
                        let value_text: SharedString = format!("{value}").into();
                        let label_line = shape(label.clone(), metrics.font, paints.label, window);
                        let value_line =
                            shape(value_text.clone(), metrics.font, paints.value, window);
                        let bubble_line =
                            shape(value_text, metrics.bubble_font, paints.bubble_text, window);
                        let track_px = f32::from(bounds.size.width);
                        // The knob's travel: the track less the knob, so the knob stays inside it.
                        let travel = (track_px - metrics.thumb).max(0.);
                        if model.width != travel {
                            paint_state.update(cx, |s, cx| s.input(Input::Width(travel), cx));
                        }
                        let widths = [
                            (label.to_string(), metrics.font, f32::from(label_line.width)),
                            (value.to_string(), metrics.font, f32::from(value_line.width)),
                            (
                                value.to_string(),
                                metrics.bubble_font,
                                f32::from(bubble_line.width),
                            ),
                        ];
                        let measure = |text: &str, font: f32| {
                            widths
                                .iter()
                                .find(|(t, f, _)| t == text && *f == font)
                                .map_or(0., |(_, _, w)| *w)
                        };
                        let value_string = value.to_string();
                        let frame = Frame {
                            origin: bounds.origin,
                            width: track_px,
                            scale: s,
                            metrics,
                            label: &label,
                            value: &value_string,
                            measure: &measure,
                        };
                        let model = paint_state.read(cx).model.clone();
                        let parts = elastic_parts(&model, &frame);
                        let logical = |b: &Bounds<f32>| {
                            Bounds::new(
                                point(px(b.origin.x / s), px(b.origin.y / s)),
                                size(px(b.size.width / s), px(b.size.height / s)),
                            )
                        };
                        for part in &parts {
                            if part.opacity <= 0. {
                                continue;
                            }
                            let b = logical(&part.bounds);
                            let radius =
                                px(part.bounds.size.height.min(part.bounds.size.width) / 2. / s);
                            let quad = |color: Hsla, radius: Pixels| {
                                gpui::fill(b, color.opacity(part.opacity))
                                    .corner_radii(gpui::Corners::all(radius))
                            };
                            let line_h = b.size.height;
                            let text = |line: &gpui::ShapedLine,
                                        window: &mut Window,
                                        cx: &mut App| {
                                window.with_element_opacity(Some(part.opacity), |window| {
                                    line.paint(b.origin, line_h, TextAlign::Left, None, window, cx)
                                })
                            };
                            // Part → how it is drawn. A new part adds a row.
                            let painted = match part.name {
                                "rail" => Ok(window.paint_quad(quad(paints.rail, radius))),
                                "fill" => Ok(window.paint_quad(quad(paints.fill, radius))),
                                "thumb" => Ok(window.paint_quad(quad(paints.fill, radius))),
                                "bubble" => {
                                    Ok(window.paint_quad(quad(paints.bubble, px(BUBBLE_R))))
                                }
                                "bubble-text" => text(&bubble_line, window, cx),
                                "label" => text(&label_line, window, cx),
                                "value" => text(&value_line, window, cx),
                                _ => Ok(()),
                            };
                            if let Err(error) = painted {
                                log::warn!("elastic slider: {error}");
                            }
                        }
                        if let Some(hook) = &on_parts {
                            hook(&parts, window, cx);
                        }
                        if model.moving() && matches!(paint_state.read(cx).clock, Clock::Live(_)) {
                            window.request_animation_frame();
                        }
                        // Pointer: a press in the pointer area holds the knob; moves and the release go anywhere.
                        let along = move |position: Point<Pixels>| {
                            f32::from(position.x - bounds.origin.x) - metrics.thumb / 2.
                        };
                        let press_state = paint_state.clone();
                        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                            if phase.bubble()
                                && event.button == MouseButton::Left
                                && hitbox.is_hovered(window)
                            {
                                press_state.update(cx, |s, cx| {
                                    window.focus(&s.focus, cx);
                                    s.input(Input::Press(along(event.position)), cx)
                                });
                            }
                        });
                        if held {
                            let move_state = paint_state.clone();
                            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                                if phase.bubble() {
                                    move_state.update(cx, |s, cx| {
                                        s.input(Input::Move(along(event.position)), cx)
                                    });
                                }
                            });
                            let up_state = paint_state.clone();
                            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                                if phase.bubble() && event.button == MouseButton::Left {
                                    up_state.update(cx, |s, cx| s.input(Input::Release, cx));
                                }
                            });
                        }
                    },
                )
                .size_full(),
            )
    }
}
