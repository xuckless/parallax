// Written for Parallax from the elastic switch's template ([`crate::switch::elastic`]) and the owner's baseline: the
// tick morphs from the box, indeterminate and checked share one three-point skeleton (the dash and the tick are the
// same stroke at two poses), the box colour follows the state a beat before the mark draws in (Overlap), and a press
// scales the mark 0.97 (Encouraged #4) while an unchecked box previews the tick. Tri-state toggling follows HTML and
// Flutter's `tristate`: mixed becomes checked.

//! The elastic checkbox: off, on or mixed, on one mark skeleton. Its motion is a pure model ([`CheckModel`])
//! advanced by an explicit clock, so a harness can replay recorded input at any time, and its geometry is a pure
//! function ([`checkbox_parts`]) of that model, in the device pixels it is drawn on.

use gpui::{
    App, Context, Entity, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    Pixels, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TextAlign, Toggled, Window, canvas, div, point, px,
};
use parallax_motion::touch_physics::{SpringState, spring_step};

use crate::ActiveTheme as _;
use crate::choice_kit::{
    ChoiceBase, ChoiceState, Motion, hitbox, logical, paint_box_ring, paint_mark_box, paint_text,
    rows, stroke_round, trim, wire,
};
use crate::fluid::{Width, fitted_line};
use crate::icons::choice::tick_dash;
use crate::sizing::step;
use crate::slider::elastic::{
    Clock, Measure as M, Part, Rule, Side, dev, elastic_font, even, even_const, rect, spring_for,
};
use crate::switch::elastic::Paints;
use crate::text_field::elastic::text_width;
use crate::text_scale::AtTextScale as _;

/// What a checkbox holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// Unchecked.
    Off,
    /// Checked.
    On,
    /// Indeterminate (the dash).
    Mixed,
}

impl Check {
    /// What a click makes of it: Off → On, On → Off, Mixed → On (HTML, Flutter `tristate`).
    pub const fn toggled(self) -> Self {
        match self {
            Check::Off | Check::Mixed => Check::On,
            Check::On => Check::Off,
        }
    }
}

/// Sizes, logical px; every default derives from the [`ChoiceBase`] ([`CheckboxMetrics::derive`]), each field's
/// formula and reason is its row in [`geometry`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CheckboxMetrics {
    /// The base numbers these were derived from.
    pub base: ChoiceBase,
    /// Row height: T = 44, the touch target; the whole row takes the press.
    pub height: f32,
    /// The box's side: even(T/φ) − 2u = 24 (the switch's knob, the slider's thumb).
    pub box_d: f32,
    /// The box's corner radius: 2u = 4.
    pub radius: f32,
    /// The mark's box: box − 4u = 16.
    pub mark: f32,
    /// The mark's stroke width: u = 2.
    pub stroke: f32,
    /// Gap from the box to the label: 4u = 8.
    pub gap: f32,
    /// Focus ring width: u = 2.
    pub ring_w: f32,
    /// Gap between the box and the focus ring: 2u = 4.
    pub ring_gap: f32,
    /// Label font size: base font = 14.
    pub font: f32,
    /// Label row height: even(font·√2) = 20.
    pub label_row: f32,
}

impl CheckboxMetrics {
    /// Every size from `b`.
    pub const fn derive(b: ChoiceBase) -> Self {
        let box_d = even_const(b.target / b.phi) - 2. * b.u;
        Self {
            base: b,
            height: b.target,
            box_d,
            radius: 2. * b.u,
            mark: box_d - step(4., b.u, b.target),
            stroke: b.u,
            gap: step(4., b.u, b.target),
            ring_w: b.u,
            ring_gap: 2. * b.u,
            font: b.font,
            label_row: even_const(b.font * b.line),
        }
    }

    /// The owner's design, derived from [`ChoiceBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(ChoiceBase::DEFAULT);

    /// Where the ring reaches outside the box: gap + width.
    pub fn ring(&self) -> f32 {
        self.ring_gap + self.ring_w
    }

    /// A bare checkbox's width: the box; the ring overhangs.
    pub fn bare_width(&self) -> f32 {
        self.box_d
    }

    /// A labelled row's least width: the box, the gap and one target (T) of label (an ellipsis and a
    /// few letters).
    pub fn min_row(&self) -> f32 {
        self.box_d + self.gap + self.height
    }
}

impl Default for CheckboxMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel's numbers, each derived from the metrics' base ([`CheckboxTuning::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CheckboxTuning {
    /// The box colour and the mark's pose when entering a state: (ω², 2ζω).
    pub settle: (f32, f32),
    /// The same when leaving: 20% faster (Encouraged #1).
    pub settle_exit: (f32, f32),
    /// The mark drawing in, ζ = 1, ω = 2/lag: it finishes a beat after the box colour (Overlap).
    pub detail: (f32, f32),
    /// The press feedback: (ω², 2ζω).
    pub press: (f32, f32),
    /// The mark's scale while pressed.
    pub press_scale: f32,
    /// How much of the tick an unchecked box previews while pressed: 1/φ².
    pub preview: f32,
}

impl CheckboxTuning {
    /// The feel from `m`'s base.
    pub fn derive(m: &CheckboxMetrics) -> Self {
        let b = m.base;
        Self {
            settle: spring_for(b.settle_zeta, b.settle_time),
            settle_exit: spring_for(b.settle_zeta, b.settle_time * b.exit),
            detail: spring_for(1., b.detail_lag_time * 5.83 / 2.),
            press: spring_for(1., b.press_time),
            press_scale: b.press_scale,
            preview: 1. / (b.phi * b.phi),
        }
    }

    /// The calmer feel: derived from [`CheckboxMetrics::DESIGN`].
    pub fn calm() -> Self {
        Self::derive(&CheckboxMetrics::DESIGN)
    }
}

impl Default for CheckboxTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The elastic checkbox's defaults in the theme (`theme.parts.elastic_checkbox`); an instance's `.metrics(..)` /
/// `.tuning(..)` win over them.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticCheckboxTokens {
    /// Sizes.
    pub metrics: CheckboxMetrics,
    /// The feel.
    pub tuning: CheckboxTuning,
}

/// The checkbox's geometry table: every size, position, gap, radius and timing, derived. Add a row per new
/// dimension; the harness shows a part's rows (J), compares each with the derived defaults' row and checks every
/// measured row in every recorded frame.
pub fn geometry(m: &CheckboxMetrics, t: &CheckboxTuning) -> Vec<Rule> {
    let b = &m.base;
    rows! {
        "base", "u (grid unit)", b.u, "u = 2", "Pixel grid: an even unit puts half of any multiple on a whole pixel at 1x (shared with the switch).", Spec, M::None;
        "base", "target", b.target, "T = 44", "Fitts / minimum touch target: Apple HIG 44 pt (WCAG 2.5.8 24 px minimum). The whole row takes the press.", Spec, M::None;
        "row", "row height", m.height, "h = T", "The row is the touch target; the box and label run on its centre line.", Spec, M::None;
        "box", "box width", m.box_d, "even(T/φ) − 2u = 28 − 4", "The switch's knob and the slider's thumb: one control-glyph size across the widgets. Even, so it centres on a whole pixel.", Always, M::Width("box");
        "box", "box height", m.box_d, "box_h = box_w", "A square; the box never changes size, so no frame can leave the grid.", Always, M::Height("box");
        "box", "box radius", m.radius, "2u", "Material's 2 dp scaled to the 24 px box (×1.33 ≈ 2.7) on the grid. Owner's Avoid #1 (no pill) and #16 (no squircle): a rounded square. Avoid #8: no border; the off box is a solid role.", Spec, M::None;
        "box", "box centred on label", 0., "box_cy − label_cy = 0", "One centre line for the row (both even about one whole-pixel centre).", Always, M::Distance(("box", Side::CentreY), ("label", Side::CentreY));
        "mark", "mark width", m.mark, "box − 4u = 16", "Inset 2u on every side: concentric with the box, room for the stroke's round caps (u/2 beyond the points).", Always, M::Width("mark");
        "mark", "mark height", m.mark, "mark_h = mark_w", "The mark's box is square and fixed; the skeleton moves inside it.", Always, M::Height("mark");
        "mark", "mark inset left", (m.box_d - m.mark) / 2., "(box − mark)/2 = 2u", "Equal inset on every side of the box.", Always, M::Distance(("box", Side::Left), ("mark", Side::Left));
        "mark", "mark inset right", (m.box_d - m.mark) / 2., "(box − mark)/2 = 2u", "Equal to the left inset.", Always, M::Distance(("mark", Side::Right), ("box", Side::Right));
        "mark", "mark centred x", 0., "mark_cx − box_cx = 0", "Optical centring: the tick's bounding box is centred on the mark box.", Always, M::Distance(("box", Side::CentreX), ("mark", Side::CentreX));
        "mark", "mark centred y", 0., "mark_cy − box_cy = 0", "As x.", Always, M::Distance(("box", Side::CentreY), ("mark", Side::CentreY));
        "mark", "stroke", m.stroke, "u = 2", "One grid unit: mark/8, the weight of the switch's 2 px inset and the ring; round caps and joins (no sharp tips).", Spec, M::None;
        "mark", "tick shape", 45., "arms at 45°, long = φ · short", "A right angle, as every platform's check; the arms are √2/φ² and √2/φ of the box wide, so the tick is exactly the mark box wide and 1/φ tall.", Spec, M::None;
        "mark", "dash shape", 0.5, "the same three points on y = ½", "Indeterminate shares the tick's skeleton: A, B, C lerp onto the centre line, so tick ↔ dash morphs and nothing is swapped (owner's morph icons).", Spec, M::None;
        "label", "box to label gap", m.gap, "4u = 8", "Two grid steps of the focus-ring gap; a label reads with its box, not with the next row.", Always, M::Distance(("box", Side::Right), ("label", Side::Left));
        "label", "font size", m.font, "font = 14", "Owner's design (14 px labels). Avoid #4: no negative kerning; Avoid #18/#20: sentence case, no period.", Spec, M::None;
        "label", "label row", m.label_row, "even(font·√2)", "Inside the 1.3–1.5 UI line-height band, on an even pixel.", Always, M::Height("label");
        "ring", "focus ring offset", m.ring(), "box_left − ring_left = gap + width = 2u + u", "The switch's ring (the owner's outline 2 px, offset 4 px). Keyboard focus only (WCAG 2.4.7). The box sits one ring offset in from the row so the ring never leaves the row.", Always, M::Distance(("ring", Side::Left), ("box", Side::Left));
        "ring", "focus ring radius", m.radius + m.ring(), "ring_r = box_r + gap + width", "Concentric radii: the ring's curve runs parallel to the box's.", Spec, M::None;
        "colour", "contrast", b.contrast, "off box's edge: first of secondary, input, ring, muted-fg with ≥ 3:1 on the surface; on box: primary; mark: the higher of background/foreground on the on colour", "WCAG 1.4.11 non-text contrast 3:1. Avoid #7: off and on by colour role, never opacity; disabled uses the muted roles.", Spec, M::None;
        "motion", "morph, never teleport", 0., "box colour, mark draw and pose are springs; inputs retarget them", "Owner's baseline: morph over teleport. Off → on draws the tick from its first point; on → mixed moves the three points onto the centre line; an interruption retargets from the current value and velocity.", Spec, M::None;
        "motion", "settle ζ", b.settle_zeta, "ζ = 1", "Encouraged #13: no bounce on everyday UI.", Spec, M::None;
        "motion", "settle time", b.settle_time, "t = 0.3 s; ω = 5.83/t", "Material medium 300 ms; the switch's and slider's.", Spec, M::None;
        "motion", "settle spring", t.settle.0, "k = ω²", "From settle ζ and time.", Spec, M::None;
        "motion", "exit spring", t.settle_exit.0, "k = (5.83/(0.8·t))²", "Encouraged #1: exits about 20% faster than entrances.", Spec, M::None;
        "motion", "mark lag", b.detail_lag_time, "2/ω = 0.1 s, ζ = 1", "Overlap: the box (body) colours first, the mark draws a beat later; the owner's staggers are 70–120 ms.", Spec, M::None;
        "motion", "press scale", t.press_scale, "0.97 on the mark", "Encouraged #4. The box stays on whole pixels (0.97 of 24 px is not even), so the mark, a path, takes the scale.", Spec, M::None;
        "motion", "press time", b.press_time, "0.1 s", "Material short 100 ms.", Spec, M::None;
        "motion", "tick preview", t.preview, "1/φ² of the tick", "A pressed unchecked box draws that much of the tick, so the press answers before the release; letting go inside completes it from there, outside draws it back out.", Spec, M::None;
    }
}

/// Whether the pointer is down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// No pointer.
    Free,
    /// A pointer is down on the row.
    Held,
}

/// One input to the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CheckInput {
    /// A pointer went down on the row.
    Press,
    /// It let go on the row: toggles.
    Release,
    /// It let go outside: nothing changes.
    Cancel,
    /// Keys or the app set the value.
    Set(Check),
}

/// The checkbox's motion: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckModel {
    /// The feel.
    pub tuning: CheckboxTuning,
    /// The clock time the model has reached, seconds.
    pub time: f64,
    /// The value.
    pub value: Check,
    /// Whether a pointer is down.
    pub hold: Hold,
    /// The box colour, 0 off to 1 on.
    pub fill: SpringState,
    /// How much of the stroke is drawn, 0 to 1.
    pub draw: SpringState,
    /// The skeleton's pose, 0 tick to 1 dash.
    pub dash: SpringState,
    /// The press, 0 to 1.
    pub press: SpringState,
}

impl CheckModel {
    /// At rest at `value`, at time `t`.
    pub fn new(value: Check, t: f64) -> Self {
        let at = |x| SpringState { x, v: 0. };
        let on = f32::from(u8::from(value != Check::Off));
        Self {
            tuning: CheckboxTuning::calm(),
            time: t,
            value,
            hold: Hold::Free,
            fill: at(on),
            draw: at(on),
            dash: at(f32::from(u8::from(value == Check::Mixed))),
            press: at(0.),
        }
    }

    /// Where each spring is headed: (fill, draw, dash, press). The draw follows the box colour, so the mark
    /// finishes after it.
    fn targets(&self) -> [f32; 4] {
        let on = self.value != Check::Off;
        let held = self.hold == Hold::Held;
        [
            f32::from(u8::from(on)),
            match (on, held) {
                (true, _) => self.fill.x.clamp(0., 1.),
                (false, true) => self.tuning.preview,
                (false, false) => 0.,
            },
            match self.value {
                Check::Mixed => 1.,
                Check::On => 0.,
                // Leaving the mark where it is: it fades by drawing out, it does not change pose.
                Check::Off => f32::from(u8::from(self.dash.x > 0.5)),
            },
            f32::from(u8::from(held)),
        ]
    }
}

impl Motion for CheckModel {
    type Input = CheckInput;
    type Value = Check;
    type Tuning = CheckboxTuning;
    const LET_GO: Option<CheckInput> = Some(CheckInput::Cancel);

    fn value(&self) -> Check {
        self.value
    }

    fn time(&self) -> f64 {
        self.time
    }

    fn set_time(&mut self, t: f64) {
        self.time = t;
    }

    fn step(&mut self, dt: f32) {
        let t = self.tuning;
        let [fill, draw, dash, press] = self.targets();
        let on = self.value != Check::Off;
        let body = if on { t.settle } else { t.settle_exit };
        spring_step(&mut self.fill, fill, body.0, body.1, dt);
        let mark = if on { t.detail } else { t.settle_exit };
        spring_step(&mut self.draw, draw, mark.0, mark.1, dt);
        spring_step(&mut self.dash, dash, t.settle.0, t.settle.1, dt);
        spring_step(&mut self.press, press, t.press.0, t.press.1, dt);
    }

    fn apply_now(&mut self, input: CheckInput) {
        // (hold, input) → next. Every input retargets the springs from where they are: nothing jumps.
        match (self.hold, input) {
            (Hold::Free, CheckInput::Press) => self.hold = Hold::Held,
            (Hold::Held, CheckInput::Press)
            | (Hold::Free, CheckInput::Release | CheckInput::Cancel) => {}
            (Hold::Held, CheckInput::Release) => {
                self.value = self.value.toggled();
                self.hold = Hold::Free;
            }
            (Hold::Held, CheckInput::Cancel) => self.hold = Hold::Free,
            (_, CheckInput::Set(value)) => {
                self.value = value;
                self.hold = Hold::Free;
            }
        }
    }

    fn moving(&self) -> bool {
        let [fill, draw, dash, press] = self.targets();
        let rest = |s: &SpringState, at: f32| s.v == 0. && s.x == at;
        !(rest(&self.fill, fill)
            && rest(&self.draw, draw)
            && rest(&self.dash, dash)
            && rest(&self.press, press))
    }

    fn held(&self) -> bool {
        self.hold == Hold::Held
    }

    fn released(mut self) -> Self {
        self.hold = Hold::Free;
        self
    }

    fn set_tuning(&mut self, tuning: CheckboxTuning) {
        self.tuning = tuning;
    }

    fn key(&self, key: &str) -> Option<CheckInput> {
        // Key → input, as a native checkbox: Space toggles (Enter does not).
        (key == "space").then(|| CheckInput::Set(self.value.toggled()))
    }

    fn end(&self) -> Option<bool> {
        Some(self.value != Check::Off)
    }
}

/// What [`checkbox_parts`] needs besides the model.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    /// The row's top-left, logical px.
    pub origin: Point<Pixels>,
    /// The row's width, logical px.
    pub width: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// The label (empty for none).
    pub label: &'a str,
    /// The label's width in logical px.
    pub label_width: f32,
    /// Whether the focus ring shows (keyboard focus).
    pub ring: bool,
    /// Sizes.
    pub metrics: CheckboxMetrics,
}

/// The checkbox's parts, in drawing order, device px. Every size is even about one whole-pixel centre line and
/// every edge is whole, so GPUI's edge snapping draws exactly these rectangles.
pub fn checkbox_parts(model: &CheckModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let m = frame.metrics;
    let ox = dev(f32::from(frame.origin.x) * s);
    let cy = dev(f32::from(frame.origin.y) * s) + dev(m.height * s / 2.);
    let (bd, md) = (even(m.box_d * s), even(m.mark * s));
    let ring = dev(m.ring() * s);
    let left = ox;
    let row = even(m.label_row * s);
    vec![
        Part {
            name: "label",
            bounds: rect(
                left + bd + dev(m.gap * s),
                cy - row / 2.,
                dev(frame.label_width * s),
                row,
            ),
            opacity: if frame.label.is_empty() { 0. } else { 1. },
        },
        Part {
            name: "ring",
            bounds: rect(
                left - ring,
                cy - bd / 2. - ring,
                bd + 2. * ring,
                bd + 2. * ring,
            ),
            opacity: f32::from(u8::from(frame.ring)),
        },
        Part {
            name: "box",
            bounds: rect(left, cy - bd / 2., bd, bd),
            opacity: 1.,
        },
        Part {
            name: "mark",
            bounds: rect(left + (bd - md) / 2., cy - md / 2., md, md),
            opacity: f32::from(u8::from(model.draw.x > 0.001)),
        },
    ]
}

/// The mark's polyline in logical px inside `b`: the skeleton at the model's pose, drawn to the model's progress,
/// scaled about the box's centre by the press.
fn mark_points(model: &CheckModel, b: &gpui::Bounds<Pixels>) -> Vec<Point<Pixels>> {
    let scale = 1. - (1. - model.tuning.press_scale) * model.press.x.clamp(0., 1.);
    let pose = tick_dash(model.dash.x.clamp(0., 1.));
    trim(&pose, model.draw.x)
        .into_iter()
        .map(|(x, y)| {
            let at = |v: f32| 0.5 + (v - 0.5) * scale;
            point(
                b.origin.x + b.size.width * at(x),
                b.origin.y + b.size.height * at(y),
            )
        })
        .collect()
}

/// The checkbox's state entity.
pub type CheckboxState = ChoiceState<CheckModel>;

/// The parts hook: called each paint with the drawn parts (debug harnesses).
type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The elastic checkbox element: the box at the start of a 44 px row, the label after it; the whole row toggles.
#[derive(IntoElement)]
pub struct ElasticCheckbox {
    state: Entity<CheckboxState>,
    label: SharedString,
    /// None: by the label ([`Width::row`]): a bare checkbox hugs, a labelled one fills its column.
    width: Option<Width>,
    max_w: Option<f32>,
    metrics: Option<CheckboxMetrics>,
    tuning: Option<CheckboxTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticCheckbox {
    /// A checkbox over `state`, labelled "Remember me": a row that fills its column; with an empty label it hugs
    /// the box.
    pub fn new(state: &Entity<CheckboxState>) -> Self {
        Self {
            state: state.clone(),
            label: "Remember me".into(),
            width: None,
            max_w: None,
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// Sizes for this instance, over the theme's (`theme.parts.elastic_checkbox.metrics`).
    pub fn metrics(mut self, metrics: CheckboxMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: CheckboxTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// The label; empty for none.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// The row's width, logical px: fixed, over the hug or fill default.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(Width::Fixed(width));
        self
    }

    /// How it takes its width, over the default (a bare checkbox hugs, a labelled one fills).
    pub fn sizing(mut self, width: Width) -> Self {
        self.width = Some(width);
        self
    }

    /// The most it grows to while filling, logical px.
    pub fn max_w(mut self, max: f32) -> Self {
        self.max_w = Some(max);
        self
    }

    /// Debug hook: `hook` gets every drawn part each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticCheckbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Instance over theme over the derived default (the theme's tokens default to it).
        let tokens = cx.theme().parts.elastic_checkbox;
        let metrics = self.metrics.unwrap_or(tokens.metrics).at_text_scale(cx);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, cx| s.prepare(tuning, cx));
        let (value, disabled, focus) = {
            let s = state.read(cx);
            (s.value(), s.disabled, s.focus.clone())
        };
        let paints = Paints::of(cx, disabled, metrics.base.contrast);
        let font = elastic_font(window, cx);
        let (label, on_parts) = (self.label.clone(), self.on_parts);
        let sizing = self.width.unwrap_or(Width::row(&label));
        let hug = match label.is_empty() {
            true => metrics.bare_width(),
            false => metrics.box_d + metrics.gap + text_width(window, &label, &font, metrics.font),
        };
        let paint_state = state.clone();
        let key_state = state.clone();
        let root = div()
            .id(("elastic-checkbox", state.entity_id()))
            .track_focus(&focus.clone().tab_stop(!disabled))
            .role(Role::CheckBox)
            .aria_label(label.clone())
            .aria_toggled(match value {
                Check::Off => Toggled::False,
                Check::On => Toggled::True,
                Check::Mixed => Toggled::Mixed,
            })
            .aria_disabled(disabled);
        sizing
            .apply(root, hug, metrics.min_row(), self.max_w)
            .h(px(metrics.height))
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                if !crate::slider::chorded(&event.keystroke.modifiers)
                    && key_state.update(cx, |s, cx| s.key(&event.keystroke.key, cx))
                {
                    cx.stop_propagation();
                }
            })
            .child(
                canvas(
                    move |bounds, window, _| hitbox(bounds, window),
                    move |bounds, hitbox, window, cx| {
                        let s = window.scale_factor();
                        let width = f32::from(bounds.size.width);
                        // The label takes the row after the box and its gap, cut with an ellipsis past that.
                        let room = width - metrics.box_d - metrics.gap;
                        let line =
                            fitted_line(window, &label, &font, metrics.font, paints.label, room);
                        let model = paint_state.read(cx).model.clone();
                        let frame = Frame {
                            origin: bounds.origin,
                            width,
                            scale: s,
                            label: &label,
                            label_width: f32::from(line.width),
                            ring: crate::part_draw::ring_visible(&focus, window, cx),
                            metrics,
                        };
                        let parts = checkbox_parts(&model, &frame);
                        for part in parts.iter().filter(|p| p.opacity > 0.) {
                            let b = logical(&part.bounds, s);
                            // Part → how it is drawn. A new part adds a row.
                            match part.name {
                                "box" => paint_mark_box(
                                    window,
                                    &cx.theme().radius,
                                    &part.bounds,
                                    s,
                                    metrics.radius,
                                    paints.track,
                                    model.fill.x,
                                    disabled,
                                ),
                                "mark" => stroke_round(
                                    window,
                                    &mark_points(&model, &b),
                                    metrics.stroke,
                                    paints.knob.1,
                                ),
                                "ring" => paint_box_ring(
                                    window,
                                    &cx.theme().radius,
                                    &part.bounds,
                                    s,
                                    [metrics.radius + metrics.ring(); 4],
                                    metrics.ring_w,
                                    paints.ring,
                                ),
                                "label" => paint_text(&line, &b, TextAlign::Left, window, cx),
                                _ => {}
                            }
                        }
                        if let Some(hook) = &on_parts {
                            hook(&parts, window, cx);
                        }
                        if model.moving() && matches!(paint_state.read(cx).clock, Clock::Live(_)) {
                            window.request_animation_frame();
                        }
                        let inside = move |p: Point<f32>| {
                            p.x >= 0. && p.x <= width && p.y >= 0. && p.y <= metrics.height
                        };
                        wire(
                            window,
                            hitbox,
                            bounds,
                            &paint_state,
                            cx,
                            |_| Some(CheckInput::Press),
                            |_| None,
                            move |p| {
                                Some(if inside(p) {
                                    CheckInput::Release
                                } else {
                                    CheckInput::Cancel
                                })
                            },
                        );
                    },
                )
                .size_full(),
            )
    }
}

impl ChoiceState<CheckModel> {
    /// A checkbox state at `value`, on the live clock.
    pub fn checkbox(value: Check, cx: &mut Context<Self>) -> Self {
        Self::new(|t| CheckModel::new(value, t), cx)
    }
}
