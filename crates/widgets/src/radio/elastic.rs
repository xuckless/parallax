// Written for Parallax from the elastic switch's template ([`crate::switch::elastic`]) and the owner's baseline: the
// dot grows from the circle's centre a beat after the circle takes its colour (Overlap), the choice moves between
// radios by one retargeted spring each (the old dot shrinks while the new one grows), the keyboard ring slides from
// row to row (a shared element), and a pressed unselected radio previews its dot. Keys follow the WAI-ARIA radio
// group pattern: arrows move the choice and wrap, Space chooses the focused radio; one Tab stop.

//! The elastic radio group: one choice among a few. Its motion is a pure model ([`RadioModel`]) advanced by an
//! explicit clock, so a harness can replay recorded input at any time, and its geometry is a pure function
//! ([`radio_parts`]) of that model, in the device pixels it is drawn on.

use gpui::{
    App, Context, Entity, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    Pixels, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TextAlign, Window, canvas, div, px,
};
use parallax_motion::touch_physics::{SpringState, spring_step};

use crate::ActiveTheme as _;
use crate::choice_kit::{
    ChoiceBase, ChoiceState, Motion, hitbox, key_tint, logical, paint_disc, paint_fill,
    paint_mark_box, paint_ring, paint_text, rows, wire,
};
use crate::fluid::{Width, fitted_line};
use crate::sizing::step;
use crate::slider::elastic::{
    Clock, Measure as M, Part, Rule, Side, dev, elastic_font, even, even_const, rect, spring_for,
};
use crate::switch::elastic::Paints;
use crate::text_field::elastic::text_width;
use crate::text_scale::AtTextScale as _;

/// Most radios in one group (a group is a few choices: Hick's law; the part names are a table of this length).
pub const MAX: usize = 8;

/// Part names per radio: (circle, dot, label). Extend with [`MAX`].
const NAMES: [[&str; 3]; MAX] = [
    ["radio-0", "dot-0", "label-0"],
    ["radio-1", "dot-1", "label-1"],
    ["radio-2", "dot-2", "label-2"],
    ["radio-3", "dot-3", "label-3"],
    ["radio-4", "dot-4", "label-4"],
    ["radio-5", "dot-5", "label-5"],
    ["radio-6", "dot-6", "label-6"],
    ["radio-7", "dot-7", "label-7"],
];

/// Sizes, logical px; every default derives from the [`ChoiceBase`] ([`RadioMetrics::derive`]), each field's formula
/// and reason is its row in [`geometry`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadioMetrics {
    /// The base numbers these were derived from.
    pub base: ChoiceBase,
    /// One row's height: T = 44, the touch target; the whole row takes the press.
    pub height: f32,
    /// The circle's diameter: even(T/φ) − 2u = 24 (the checkbox's box, the switch's knob).
    pub circle: f32,
    /// The dot's diameter: even(circle/φ²) = 10.
    pub dot: f32,
    /// Gap from the circle to its label: 4u = 8.
    pub gap: f32,
    /// Focus ring width: u = 2.
    pub ring_w: f32,
    /// Gap between the circle and the focus ring: 2u = 4.
    pub ring_gap: f32,
    /// Label font size: base font = 14.
    pub font: f32,
    /// Label row height: even(font·√2) = 20.
    pub label_row: f32,
}

impl RadioMetrics {
    /// Every size from `b`.
    pub const fn derive(b: ChoiceBase) -> Self {
        let circle = even_const(b.target / b.phi) - 2. * b.u;
        Self {
            base: b,
            height: b.target,
            circle,
            dot: even_const(circle / (b.phi * b.phi)),
            gap: step(4., b.u, b.target),
            ring_w: b.u,
            ring_gap: 2. * b.u,
            font: b.font,
            label_row: even_const(b.font * b.line),
        }
    }

    /// The owner's design, derived from [`ChoiceBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(ChoiceBase::DEFAULT);

    /// Where the ring reaches outside the circle: gap + width.
    pub fn ring(&self) -> f32 {
        self.ring_gap + self.ring_w
    }

    /// The group's least width while filling: the circle, the gap and one target (T) of label (an
    /// ellipsis and a few letters).
    pub fn min_row(&self) -> f32 {
        self.circle + self.gap + self.height
    }
}

impl Default for RadioMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel's numbers, each derived from the metrics' base ([`RadioTuning::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadioTuning {
    /// The circle's colour when chosen: (ω², 2ζω).
    pub settle: (f32, f32),
    /// The same when unchosen: 20% faster (Encouraged #1).
    pub settle_exit: (f32, f32),
    /// The dot growing, ζ = 1, ω = 2/lag: it finishes a beat after the circle's colour (Overlap).
    pub detail: (f32, f32),
    /// The press feedback: (ω², 2ζω).
    pub press: (f32, f32),
    /// The ring sliding between rows: (ω², 2ζω), the settle's.
    pub ring: (f32, f32),
    /// The dot's scale while pressed.
    pub press_scale: f32,
    /// How big a pressed unchosen radio's dot previews, a fraction of the dot: 1/φ².
    pub preview: f32,
}

impl RadioTuning {
    /// The feel from `m`'s base.
    pub fn derive(m: &RadioMetrics) -> Self {
        let b = m.base;
        Self {
            settle: spring_for(b.settle_zeta, b.settle_time),
            settle_exit: spring_for(b.settle_zeta, b.settle_time * b.exit),
            detail: spring_for(1., b.detail_lag_time * 5.83 / 2.),
            press: spring_for(1., b.press_time),
            ring: spring_for(b.settle_zeta, b.settle_time),
            press_scale: b.press_scale,
            preview: 1. / (b.phi * b.phi),
        }
    }

    /// The calmer feel: derived from [`RadioMetrics::DESIGN`].
    pub fn calm() -> Self {
        Self::derive(&RadioMetrics::DESIGN)
    }
}

impl Default for RadioTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The elastic radio's defaults in the theme (`theme.parts.elastic_radio`); an instance's `.metrics(..)` /
/// `.tuning(..)` win over them.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticRadioTokens {
    /// Sizes.
    pub metrics: RadioMetrics,
    /// The feel.
    pub tuning: RadioTuning,
}

/// The radio group's geometry table (rows measured on radio 0, and the pitch between radios 0 and 1; a group has at
/// least two radios on the harness).
pub fn geometry(m: &RadioMetrics, t: &RadioTuning) -> Vec<Rule> {
    let b = &m.base;
    rows! {
        "base", "u (grid unit)", b.u, "u = 2", "Pixel grid: an even unit puts half of any multiple on a whole pixel at 1x (shared with the switch).", Spec, M::None;
        "base", "target", b.target, "T = 44", "Fitts / minimum touch target: Apple HIG 44 pt (WCAG 2.5.8 24 px minimum). Each row takes the press.", Spec, M::None;
        "row", "row pitch", m.height, "pitch = T", "Rows touch end to end, so there is no dead strip between targets and no divider is needed (owner's Avoid #6).", Always, M::Distance(("radio-0", Side::Top), ("radio-1", Side::Top));
        "radio", "circle width", m.circle, "even(T/φ) − 2u = 28 − 4", "The checkbox's box and the switch's knob: one control-glyph size. Even, so it centres on a whole pixel.", Always, M::Width("radio-0");
        "radio", "circle height", m.circle, "h = w", "A circle: a radio is a real circle (owner's Avoid #1 allows the real thing); it never changes size.", Always, M::Height("radio-0");
        "radio", "circle radius", m.circle / 2., "r = d / 2", "A circle, drawn with the corner radius of half its side. Avoid #8: no border; the off circle is a solid role.", Always, M::Radius("radio-0");
        "radio", "circle centred on label", 0., "circle_cy − label_cy = 0", "One centre line for the row (both even about one whole-pixel centre).", Always, M::Distance(("radio-0", Side::CentreY), ("label-0", Side::CentreY));
        "dot", "dot diameter", m.dot, "even(circle/φ²) = even(9.2)", "Golden minor section of the circle; leaves a ring of 7 px, wider than the dot's own radius, so it reads as a dot in a disc. Even, so it stays centred.", RestAtMax, M::Width("dot-0");
        "dot", "dot centred x", 0., "dot_cx − circle_cx = 0", "The dot grows from the centre, in every frame of the growth.", Always, M::Distance(("radio-0", Side::CentreX), ("dot-0", Side::CentreX));
        "dot", "dot centred y", 0., "dot_cy − circle_cy = 0", "As x.", Always, M::Distance(("radio-0", Side::CentreY), ("dot-0", Side::CentreY));
        "dot", "dot smooth", 0., "disc path, diameter = dot · growth", "While it grows the dot is an anti-aliased disc of the exact size about the exact centre (no stepping); the part reports the even box it lands on, so the pixel rows hold at rest.", Spec, M::None;
        "label", "circle to label gap", m.gap, "4u = 8", "As the checkbox: a label reads with its circle.", Always, M::Distance(("radio-0", Side::Right), ("label-0", Side::Left));
        "label", "font size", m.font, "font = 14", "Owner's design (14 px labels). Avoid #4: no negative kerning; Avoid #18/#20: sentence case, no period.", Spec, M::None;
        "label", "label row", m.label_row, "even(font·√2)", "Inside the 1.3–1.5 UI line-height band, on an even pixel.", Always, M::Height("label-0");
        "ring", "focus ring offset", m.ring(), "circle_left − ring_left = gap + width = 2u + u", "The switch's ring. Keyboard focus only (WCAG 2.4.7). The circle sits one ring offset in from the row so the ring never leaves it.", Always, M::Distance(("ring", Side::Left), ("radio-0", Side::Left));
        "ring", "focus ring width", m.circle + 2. * m.ring(), "circle + 2·(gap + width)", "Concentric with the circle; it is a circle too.", Always, M::Width("ring");
        "ring", "focus ring slide", t.ring.0, "k = ω², as the settle", "Shared element: the ring travels from the old row to the new one on the settle spring and retargets mid-way; it never jumps (owner's #20, morph over teleport).", Spec, M::None;
        "colour", "contrast", b.contrast, "off circle's edge: first of secondary, input, ring, muted-fg with ≥ 3:1 on the surface; on circle: primary; dot: the higher of background/foreground on the on colour", "WCAG 1.4.11 non-text contrast 3:1. Avoid #7: off and on by colour role, never opacity; disabled uses the muted roles.", Spec, M::None;
        "motion", "morph, never teleport", 0., "colour, dot and ring are springs; inputs retarget them", "Owner's baseline: morph over teleport. Choosing another radio shrinks the old dot while the new one grows; an interruption retargets from the current value and velocity.", Spec, M::None;
        "motion", "settle ζ, time", b.settle_zeta, "ζ = 1, t = 0.3 s", "Encouraged #13: no bounce on everyday UI; Material medium 300 ms; the switch's.", Spec, M::None;
        "motion", "settle spring", t.settle.0, "k = ω², ω = 5.83/t", "From settle ζ and time.", Spec, M::None;
        "motion", "exit spring", t.settle_exit.0, "k = (5.83/(0.8·t))²", "Encouraged #1: exits about 20% faster than entrances.", Spec, M::None;
        "motion", "dot lag", b.detail_lag_time, "2/ω = 0.1 s, ζ = 1", "Overlap: the circle (body) colours first, the dot grows a beat later; the owner's staggers are 70–120 ms.", Spec, M::None;
        "motion", "press scale", t.press_scale, "0.97 on the dot", "Encouraged #4. The circle stays on whole pixels (0.97 of 24 px is not even); the dot's even steps absorb it.", Spec, M::None;
        "motion", "dot preview", t.preview, "1/φ² of the dot", "A pressed unchosen radio grows that much dot, so the press answers before the release.", Spec, M::None;
    }
}

/// Whether the pointer is down, and on which radio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// No pointer.
    Free,
    /// A pointer is down on this radio.
    Held(usize),
}

/// One input to the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RadioInput {
    /// A pointer went down on this radio.
    Press(usize),
    /// It let go over this radio: chooses it when it is the one pressed.
    Release(usize),
    /// It let go outside every radio.
    Cancel,
    /// Keys or the app choose this radio.
    Set(usize),
}

/// The radio group's motion: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct RadioModel {
    /// The feel.
    pub tuning: RadioTuning,
    /// The clock time the model has reached, seconds.
    pub time: f64,
    /// How many radios.
    pub n: usize,
    /// The chosen radio.
    pub value: Option<usize>,
    /// Whether a pointer is down.
    pub hold: Hold,
    /// Each circle's colour, 0 off to 1 on.
    pub fill: [SpringState; MAX],
    /// Each dot's growth, 0 to 1.
    pub dot: [SpringState; MAX],
    /// Each radio's press, 0 to 1.
    pub press: [SpringState; MAX],
    /// The keyboard ring's row, in rows from the first.
    pub ring: SpringState,
}

impl RadioModel {
    /// `n` radios at rest with `value` chosen, at time `t`.
    pub fn new(n: usize, value: Option<usize>, t: f64) -> Self {
        let at = |x| SpringState { x, v: 0. };
        let chosen = |i: usize| f32::from(u8::from(value == Some(i)));
        Self {
            tuning: RadioTuning::calm(),
            time: t,
            n: n.min(MAX),
            value,
            hold: Hold::Free,
            fill: std::array::from_fn(|i| at(chosen(i))),
            dot: std::array::from_fn(|i| at(chosen(i))),
            press: [at(0.); MAX],
            ring: at(value.unwrap_or(0) as f32),
        }
    }

    /// The app clears the choice at time `t`: the dot shrinks and the circle empties from where they are. Not an input:
    /// a person cannot unchoose a radio, only the app can.
    pub fn clear(&mut self, t: f64) {
        self.advance_to(t);
        self.value = None;
        self.hold = Hold::Free;
    }

    /// The radio the keyboard ring is on: the chosen one, else the first (the one Tab stop).
    pub fn cursor(&self) -> usize {
        self.value.unwrap_or(0)
    }

    /// Radio `i`'s targets: (fill, dot, press). The dot follows the circle's colour, so it finishes after it.
    fn targets(&self, i: usize) -> [f32; 3] {
        let chosen = self.value == Some(i);
        let held = self.hold == Hold::Held(i);
        [
            f32::from(u8::from(chosen)),
            match (chosen, held) {
                (true, _) => self.fill[i].x.clamp(0., 1.),
                (false, true) => self.tuning.preview,
                (false, false) => 0.,
            },
            f32::from(u8::from(held)),
        ]
    }
}

impl Motion for RadioModel {
    type Input = RadioInput;
    type Value = Option<usize>;
    type Tuning = RadioTuning;
    const LET_GO: Option<RadioInput> = Some(RadioInput::Cancel);

    fn value(&self) -> Option<usize> {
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
        for i in 0..self.n {
            let [fill, dot, press] = self.targets(i);
            let chosen = self.value == Some(i);
            let body = if chosen { t.settle } else { t.settle_exit };
            spring_step(&mut self.fill[i], fill, body.0, body.1, dt);
            let mark = if chosen { t.detail } else { t.settle_exit };
            spring_step(&mut self.dot[i], dot, mark.0, mark.1, dt);
            spring_step(&mut self.press[i], press, t.press.0, t.press.1, dt);
        }
        let cursor = self.cursor() as f32;
        spring_step(&mut self.ring, cursor, t.ring.0, t.ring.1, dt);
    }

    fn apply_now(&mut self, input: RadioInput) {
        // (hold, input) → next. Every input retargets the springs from where they are: nothing jumps.
        match (self.hold, input) {
            (Hold::Free, RadioInput::Press(i)) if i < self.n => self.hold = Hold::Held(i),
            (Hold::Held(held), RadioInput::Release(i)) => {
                self.hold = Hold::Free;
                if held == i {
                    self.value = Some(i);
                }
            }
            (Hold::Held(_), RadioInput::Cancel) => self.hold = Hold::Free,
            (_, RadioInput::Set(i)) if i < self.n => {
                self.value = Some(i);
                self.hold = Hold::Free;
            }
            (Hold::Free, RadioInput::Press(_) | RadioInput::Release(_) | RadioInput::Cancel)
            | (Hold::Held(_), RadioInput::Press(_))
            | (_, RadioInput::Set(_)) => {}
        }
    }

    fn moving(&self) -> bool {
        let rest = |s: &SpringState, at: f32| s.v == 0. && s.x == at;
        !(0..self.n).all(|i| {
            let [fill, dot, press] = self.targets(i);
            rest(&self.fill[i], fill) && rest(&self.dot[i], dot) && rest(&self.press[i], press)
        }) || !rest(&self.ring, self.cursor() as f32)
    }

    fn held(&self) -> bool {
        self.hold != Hold::Free
    }

    fn released(mut self) -> Self {
        self.hold = Hold::Free;
        self
    }

    fn set_tuning(&mut self, tuning: RadioTuning) {
        self.tuning = tuning;
    }

    fn key(&self, key: &str) -> Option<RadioInput> {
        // Key → step through the group, wrapping (WAI-ARIA radio group); Space chooses the focused radio.
        let at = self.cursor();
        let step = |by: isize| (at as isize + by).rem_euclid(self.n.max(1) as isize) as usize;
        match key {
            "down" | "right" => Some(RadioInput::Set(step(1))),
            "up" | "left" => Some(RadioInput::Set(step(-1))),
            "space" => Some(RadioInput::Set(at)),
            _ => None,
        }
    }

    fn end(&self) -> Option<bool> {
        Some(self.value.is_some())
    }
}

/// What [`radio_parts`] needs besides the model.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    /// The group's top-left, logical px.
    pub origin: Point<Pixels>,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// The labels, one per radio.
    pub labels: &'a [SharedString],
    /// Each label's width in logical px.
    pub label_widths: &'a [f32],
    /// Whether the focus ring shows (keyboard focus).
    pub ring: bool,
    /// Sizes.
    pub metrics: RadioMetrics,
}

/// The group's parts, in drawing order, device px. Every size is even about whole-pixel centres and every edge is
/// whole, so GPUI's edge snapping draws exactly these rectangles.
pub fn radio_parts(model: &RadioModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let m = frame.metrics;
    let ox = dev(f32::from(frame.origin.x) * s);
    let oy = dev(f32::from(frame.origin.y) * s);
    let pitch = dev(m.height * s);
    let (cd, row) = (even(m.circle * s), even(m.label_row * s));
    let ring = dev(m.ring() * s);
    let left = ox;
    let mid = |i: f32| oy + dev(i * pitch) + dev(m.height * s / 2.);
    let mut parts = Vec::new();
    for i in 0..model.n {
        let cy = mid(i as f32);
        let scale = model.dot[i].x.clamp(0., 1.)
            * (1. - (1. - model.tuning.press_scale) * model.press[i].x.clamp(0., 1.));
        // The part reports the box the dot lands on (even, whole pixels); the dot itself is drawn smooth at `scale`.
        let dd = even(m.dot * s * scale);
        let label = frame.labels.get(i).map_or("", |l| l.as_ref());
        parts.push(Part {
            name: NAMES[i][2],
            bounds: rect(
                left + cd + dev(m.gap * s),
                cy - row / 2.,
                dev(frame.label_widths.get(i).copied().unwrap_or(0.) * s),
                row,
            ),
            opacity: f32::from(u8::from(!label.is_empty())),
        });
        parts.push(Part {
            name: NAMES[i][0],
            bounds: rect(left, cy - cd / 2., cd, cd),
            opacity: 1.,
        });
        parts.push(Part {
            name: NAMES[i][1],
            bounds: rect(left + (cd - dd) / 2., cy - dd / 2., dd, dd),
            opacity: f32::from(u8::from(scale * m.dot * s > 0.05)),
        });
    }
    // The ring last, on the row it is sliding to.
    let ring_cy = mid(model.ring.x);
    parts.push(Part {
        name: "ring",
        bounds: rect(
            left - ring,
            ring_cy - cd / 2. - ring,
            cd + 2. * ring,
            cd + 2. * ring,
        ),
        opacity: f32::from(u8::from(frame.ring)),
    });
    parts
}

/// The radio group's state entity.
pub type RadioState = ChoiceState<RadioModel>;

/// The parts hook: called each paint with the drawn parts (debug harnesses).
type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The elastic radio group element: a column of 44 px rows, each a circle and a label; the whole row chooses.
#[derive(IntoElement)]
pub struct ElasticRadioGroup {
    state: Entity<RadioState>,
    labels: Vec<SharedString>,
    width: Width,
    max_w: Option<f32>,
    metrics: Option<RadioMetrics>,
    tuning: Option<RadioTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticRadioGroup {
    /// A group over `state`, labelled `labels` (one per radio the state holds), filling its column.
    pub fn new(state: &Entity<RadioState>, labels: Vec<SharedString>) -> Self {
        Self {
            state: state.clone(),
            labels,
            width: Width::Fill,
            max_w: None,
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// Sizes for this instance, over the theme's (`theme.parts.elastic_radio.metrics`).
    pub fn metrics(mut self, metrics: RadioMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: RadioTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// The group's width, logical px: fixed, over filling the column.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Width::Fixed(width);
        self
    }

    /// How it takes its width, over filling the column.
    pub fn sizing(mut self, width: Width) -> Self {
        self.width = width;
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

impl RenderOnce for ElasticRadioGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.elastic_radio;
        let metrics = self.metrics.unwrap_or(tokens.metrics).at_text_scale(cx);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, cx| s.prepare(tuning, cx));
        let (n, value, disabled, focus) = {
            let s = state.read(cx);
            (s.model.n, s.value(), s.disabled, s.focus.clone())
        };
        let paints = Paints::of(cx, disabled, metrics.base.contrast);
        let font = elastic_font(window, cx);
        let (labels, on_parts) = (self.labels.clone(), self.on_parts);
        // Hugging (by choice): the widest label after the circle and its gap.
        let lead = metrics.circle + metrics.gap;
        let hug = lead
            + labels
                .iter()
                .map(|l| text_width(window, l, &font, metrics.font))
                .fold(0., f32::max);
        let paint_state = state.clone();
        let key_state = state.clone();
        // The screen reader's nodes sit under the canvas, so they never take its pointer.
        let nodes = (0..n).map(|i| {
            div()
                .id(("elastic-radio-node", i))
                .absolute()
                .top(px(i as f32 * metrics.height))
                .left_0()
                .w_full()
                .h(px(metrics.height))
                .role(Role::RadioButton)
                .aria_label(labels.get(i).cloned().unwrap_or_default())
                .aria_selected(value == Some(i))
                .aria_position_in_set(i + 1)
                .aria_size_of_set(n)
        });
        let root = div()
            .id(("elastic-radio", state.entity_id()))
            .track_focus(&focus.clone().tab_stop(!disabled))
            .role(Role::RadioGroup)
            .aria_disabled(disabled)
            .relative();
        self.width
            .apply(root, hug, metrics.min_row(), self.max_w)
            .h(px(metrics.height * n as f32))
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                if !crate::slider::chorded(&event.keystroke.modifiers)
                    && key_state.update(cx, |s, cx| s.key(&event.keystroke.key, cx))
                {
                    cx.stop_propagation();
                }
            })
            .children(nodes)
            .child(
                canvas(
                    move |bounds, window, _| hitbox(bounds, window),
                    move |bounds, hitbox, window, cx| {
                        let s = window.scale_factor();
                        let width = f32::from(bounds.size.width);
                        // Each label takes the row after its circle, cut with an ellipsis past that.
                        let lines: Vec<_> = labels
                            .iter()
                            .map(|l| {
                                fitted_line(
                                    window,
                                    l,
                                    &font,
                                    metrics.font,
                                    paints.label,
                                    width - lead,
                                )
                            })
                            .collect();
                        let widths: Vec<f32> = lines.iter().map(|l| f32::from(l.width)).collect();
                        let model = paint_state.read(cx).model.clone();
                        let frame = Frame {
                            origin: bounds.origin,
                            scale: s,
                            labels: &labels,
                            label_widths: &widths,
                            ring: crate::part_draw::ring_visible(&focus, window, cx),
                            metrics,
                        };
                        // With nothing chosen no dot says where the keyboard is.
                        let keyed = model.value.is_none()
                            && crate::part_draw::key_visible(&focus, window, cx);
                        let parts = radio_parts(&model, &frame);
                        for part in parts.iter().filter(|p| p.opacity > 0.) {
                            let b = logical(&part.bounds, s);
                            // Part → how it is drawn: circles by the radio's index, the ring, the labels.
                            let at = NAMES.iter().position(|names| names.contains(&part.name));
                            let half = part.bounds.size.width / 2. / s;
                            match (part.name, at) {
                                ("ring", _) => paint_ring(
                                    window,
                                    &part.bounds,
                                    s,
                                    half,
                                    metrics.ring_w,
                                    paints.ring,
                                ),
                                (name, Some(i)) if name == NAMES[i][0] => {
                                    if keyed {
                                        let clear = gpui::Hsla {
                                            a: 0.,
                                            ..paints.label
                                        };
                                        let tint =
                                            key_tint(clear, paints.label, keyed, model.ring.x, i);
                                        paint_fill(window, &part.bounds, s, half, tint);
                                    }
                                    paint_mark_box(
                                        window,
                                        &cx.theme().radius,
                                        &part.bounds,
                                        s,
                                        half,
                                        paints.track,
                                        model.fill[i].x,
                                        disabled,
                                    )
                                }
                                (name, Some(i)) if name == NAMES[i][1] => {
                                    // Smooth while it grows or shrinks; the same disc as the part at rest.
                                    let k = model.dot[i].x.clamp(0., 1.)
                                        * (1.
                                            - (1. - model.tuning.press_scale)
                                                * model.press[i].x.clamp(0., 1.));
                                    paint_disc(window, b.center(), metrics.dot * k, paints.knob.1);
                                }
                                (_, Some(i)) => {
                                    paint_text(&lines[i], &b, TextAlign::Left, window, cx)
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
                        let row_at = move |p: Point<f32>| {
                            let row = (p.y / metrics.height).floor();
                            (p.x >= 0. && p.x <= width && row >= 0. && (row as usize) < n)
                                .then_some(row as usize)
                        };
                        wire(
                            window,
                            hitbox,
                            bounds,
                            &paint_state,
                            cx,
                            move |p| row_at(p).map(RadioInput::Press),
                            |_| None,
                            move |p| {
                                Some(row_at(p).map_or(RadioInput::Cancel, RadioInput::Release))
                            },
                        );
                    },
                )
                .size_full(),
            )
    }
}

impl ChoiceState<RadioModel> {
    /// A radio group state of `n` radios with `value` chosen, on the live clock.
    pub fn radio(n: usize, value: Option<usize>, cx: &mut Context<Self>) -> Self {
        Self::new(|t| RadioModel::new(n, value, t), cx)
    }
}
