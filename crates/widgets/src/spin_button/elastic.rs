// Written for Parallax from the elastic button group ([`crate::button_group::elastic`]) and the owner's baseline: a
// minus button, a value field and a plus button, joined by the group's 2 px gap and corner rule, in the elastic
// button's sizes; the value rolls (two rows of tabular digits slide through the field's clip) so a change never
// jumps, however far it goes. Press, hold and repeat follow React Aria's `useSpinButton` (a step on press, then after
// 400 ms one every 60 ms); keys follow the WAI-ARIA spin button (arrows step, Page keys step by ten, Home and End
// jump to the ends).

//! The elastic spin button: a number with minus and plus steppers. Its motion is a pure model ([`SpinModel`])
//! advanced by an explicit clock, so a harness can replay recorded input at any time, and its geometry is a pure
//! function ([`spin_parts`]) of that model, in the device pixels it is drawn on.

use gpui::{
    App, ContentMask, Context, Entity, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TextAlign, Window, canvas, div, point, px,
};
use parallax_motion::touch_physics::{SpringState, spring_step};

use crate::ActiveTheme as _;
use crate::button_group::elastic::{BASE, GroupMetrics, GroupTuning, matches_button};
use crate::choice_kit::{
    ButtonFills, ChoiceBase, ChoiceState, Motion, follow_hover, hitbox, logical, paint_box_corners,
    paint_box_ring, paint_icon, paint_text, rows, shape, wire,
};
use crate::slider::elastic::{
    Clock, Measure as M, Part, Rule, Side, dev, elastic_font, even, even_const, rect, spring_for,
};
use crate::switch::elastic::mix;
use crate::text_scale::AtTextScale as _;

/// The minus stepper's index in the model's arrays.
pub const MINUS_AT: usize = 0;
/// The plus stepper's index in the model's arrays.
pub const PLUS_AT: usize = 1;

/// Sizes, logical px: the button group's, plus the value field and the steppers' icon slot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpinMetrics {
    /// The group's sizes (height, radii, gap, label font, ring).
    pub group: GroupMetrics,
    /// A stepper's width: T = 44, a square target.
    pub stepper_w: f32,
    /// The value field's width: even(T·φ) = 72, room for three digits at 15 px.
    pub field_w: f32,
    /// The icon slot: the elastic button's (20).
    pub icon: f32,
    /// The glyphs' stroke: the elastic button's (2).
    pub stroke: f32,
}

impl SpinMetrics {
    /// Every size from `b`.
    pub const fn derive(b: ChoiceBase) -> Self {
        let group = GroupMetrics::derive(b);
        Self {
            group,
            stepper_w: b.target,
            field_w: even_const(b.target * b.phi),
            icon: group.button.icon,
            stroke: group.button.stroke,
        }
    }

    /// The owner's design, derived from [`ChoiceBase::DEFAULT`] with the button's letters.
    pub const DESIGN: Self = Self::derive(BASE);

    /// The control's width: two steppers, the field and two gaps.
    pub fn total(&self) -> f32 {
        2. * self.stepper_w + self.field_w + 2. * self.group.gap
    }
}

impl Default for SpinMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel's numbers: the group's fills, plus the roll and the repeat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpinTuning {
    /// The group's fills (a stepper's press preview and return).
    pub group: GroupTuning,
    /// The value rolling: (ω², 2ζω), the settle's.
    pub roll: (f32, f32),
    /// A stepper becoming available or not: (ω², 2ζω), the settle's.
    pub avail: (f32, f32),
    /// Hold time before the repeat starts, s (React Aria `useSpinButton`: 400 ms).
    pub repeat_delay: f32,
    /// Time between repeats, s (React Aria: 60 ms).
    pub repeat_every: f32,
}

impl SpinTuning {
    /// The feel from `m`'s base.
    pub fn derive(m: &SpinMetrics) -> Self {
        let b = m.group.base;
        let settle = spring_for(b.settle_zeta, b.settle_time);
        Self {
            group: GroupTuning::derive(&m.group),
            roll: settle,
            avail: settle,
            repeat_delay: b.repeat_delay,
            repeat_every: b.repeat_every,
        }
    }

    /// The calmer feel: derived from [`SpinMetrics::DESIGN`].
    pub fn calm() -> Self {
        Self::derive(&SpinMetrics::DESIGN)
    }
}

impl Default for SpinTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The elastic spin button's defaults in the theme (`theme.parts.elastic_spin_button`); an instance's
/// `.metrics(..)` / `.tuning(..)` win over them.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticSpinTokens {
    /// Sizes.
    pub metrics: SpinMetrics,
    /// The feel.
    pub tuning: SpinTuning,
}

/// The spin button's geometry table.
pub fn geometry(m: &SpinMetrics, t: &SpinTuning) -> Vec<Rule> {
    let g = &m.group;
    let b = &g.base;
    let mut table = matches_button(g, "minus", None);
    table.extend(rows! {
        "base", "target", b.target, "T = 44", "Fitts / minimum touch target: Apple HIG 44 pt (WCAG 2.5.8 24 px minimum). Both steppers are full-height targets.", Spec, M::None;
        "stepper", "stepper width", m.stepper_w, "w = T", "A square target of the button's height.", Always, M::Width("minus");
        "stepper", "plus matches minus", m.stepper_w, "w = T", "Both steppers are one size.", Always, M::Width("plus");
        "stepper", "gap to field", g.gap, "u = 2", "The button group's 2 px strip of the page, no divider (owner's Avoid #6).", Always, M::Distance(("minus", Side::Right), ("value", Side::Left));
        "stepper", "gap to field (plus)", g.gap, "u = 2", "As the minus side: the field sits in the middle.", Always, M::Distance(("value", Side::Right), ("plus", Side::Left));
        "value", "field width", m.field_w, "even(T·φ) = even(71.2)", "Golden ratio of the target: room for three tabular digits at 15 px. Fixed whatever the value: the control never changes size.", Always, M::Width("value");
        "value", "field height", g.height, "h = T", "As the steppers.", Always, M::Height("value");
        "value", "digit row", g.label_row, "even(font·√2) = 22 (rolls through the field's clip)", "Inside the 1.3–1.5 UI line-height band. Two rows a field-height apart slide through the clip, so a digit enters as the old one leaves and nothing jumps; tabular digits (owner's Avoid #17) keep the width still.", Spec, M::None;
        "icon", "icon slot", m.icon, "ButtonMetrics.icon = 20", "The elastic button's icon box: one fixed slot per stepper; the glyph never moves in it.", Always, M::Width("minus-icon");
        "icon", "minus slot centre x", 0., "slot_cx − stepper_cx = 0", "The slot's centre is constant across phases (owner's pattern, the Button).", Always, M::Distance(("minus", Side::CentreX), ("minus-icon", Side::CentreX));
        "icon", "minus slot centre y", 0., "slot_cy − stepper_cy = 0", "As x.", Always, M::Distance(("minus", Side::CentreY), ("minus-icon", Side::CentreY));
        "icon", "plus slot centre x", 0., "slot_cx − stepper_cx = 0", "As the minus.", Always, M::Distance(("plus", Side::CentreX), ("plus-icon", Side::CentreX));
        "icon", "plus slot centre y", 0., "slot_cy − stepper_cy = 0", "As the minus.", Always, M::Distance(("plus", Side::CentreY), ("plus-icon", Side::CentreY));
        "ring", "focus ring offset", g.ring(), "control_left − ring_left = gap + width = 2u + u", "The switch's ring, around the whole control (one focus stop, WAI-ARIA spin button). Keyboard focus only (WCAG 2.4.7).", Always, M::Distance(("ring", Side::Left), ("minus", Side::Left));
        "colour", "contrast", b.contrast, "cells: secondary; digits: foreground; a pressed stepper moves toward primary; an unavailable one toward muted", "WCAG 1.4.3 4.5:1 for digits and glyphs on their fills (disabled is exempt). Avoid #7: states by colour role, never opacity.", Spec, M::None;
        "motion", "morph, never teleport", 0., "the value, each stepper's fill and availability are springs", "Owner's baseline: a change rolls the digits; reaching a limit fades the stepper to the muted role; an interruption retargets from the current value and velocity.", Spec, M::None;
        "motion", "roll", t.roll.0, "k = ω², ζ = 1, t = 0.3 s", "Encouraged #13 (no bounce); Material medium 300 ms; the switch's.", Spec, M::None;
        "motion", "press preview", t.group.preview, "1/φ³ toward the on role", "The button group's: the press answers at once (no 0.97 scale: cells share edges on whole pixels).", Spec, M::None;
        "motion", "repeat delay", t.repeat_delay, "0.4 s", "React Aria `useSpinButton`: hold this long before the repeat starts.", Spec, M::None;
        "motion", "repeat interval", t.repeat_every, "0.06 s", "React Aria `useSpinButton`: a step every 60 ms while held.", Spec, M::None;
        "value", "digits slot", g.label_row, "label row, centred in the field", "The digits roll inside one fixed slot the field's width: its size and centre never change with the value (the owner's pattern: fixed slot, content moves inside).", Always, M::Height("digits");
        "value", "digits centred x", 0., "digits_cx − field_cx = 0", "Fixed slot, centred.", Always, M::Distance(("value", Side::CentreX), ("digits", Side::CentreX));
        "value", "digits centred y", 0., "digits_cy − field_cy = 0", "Fixed slot, centred.", Always, M::Distance(("value", Side::CentreY), ("digits", Side::CentreY));
    });
    table
}

/// Whether a stepper is held, and when its next repeat is due.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// No pointer.
    Free,
    /// A pointer is down on this stepper; it repeats at `next` on the model's clock.
    Held {
        /// [`MINUS_AT`] or [`PLUS_AT`].
        stepper: usize,
        /// When the next repeat is due, s.
        next: f64,
    },
}

/// One input to the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpinInput {
    /// A pointer went down on this stepper: it steps at once and starts the repeat.
    Press(usize),
    /// The pointer let go.
    Release,
    /// Keys or the screen reader move the value by this many steps.
    By(i32),
    /// Keys or the app set the value (clamped).
    Set(i32),
}

/// The spin button's motion: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct SpinModel {
    /// The feel.
    pub tuning: SpinTuning,
    /// The clock time the model has reached, seconds.
    pub time: f64,
    /// The least value.
    pub min: i32,
    /// The greatest value.
    pub max: i32,
    /// One step.
    pub step: i32,
    /// The value.
    pub value: i32,
    /// Whether a stepper is held.
    pub hold: Hold,
    /// Each stepper's fill, 0 off role to 1 on role.
    pub fill: [SpringState; 2],
    /// Each stepper's unavailability, 0 available to 1 at its limit.
    pub limit: [SpringState; 2],
    /// The value shown, in steps from the least: it rolls to the value.
    pub shown: SpringState,
}

impl SpinModel {
    /// A value in `min..=max` by `step`, at rest, at time `t`.
    pub fn new(min: i32, max: i32, step: i32, value: i32, t: f64) -> Self {
        let at = |x| SpringState { x, v: 0. };
        // Repair the range first: `clamp` panics when min > max.
        let (step, max) = (step.max(1), max.max(min));
        let value = value.clamp(min, max);
        let mut model = Self {
            tuning: SpinTuning::calm(),
            time: t,
            min,
            max,
            step,
            value,
            hold: Hold::Free,
            fill: [at(0.); 2],
            limit: [at(0.); 2],
            shown: at(0.),
        };
        model.shown = at(model.index());
        model.limit = [at(model.limit_of(MINUS_AT)), at(model.limit_of(PLUS_AT))];
        model
    }

    /// The value in steps from the least.
    pub fn index(&self) -> f32 {
        // Wider than the value: `max - min` can pass `i32`, as can a step off either end.
        ((i64::from(self.value) - i64::from(self.min)) / i64::from(self.step)) as f32
    }

    /// 1 when stepper `i` can do nothing (at its limit), else 0.
    fn limit_of(&self, i: usize) -> f32 {
        let (value, step) = (i64::from(self.value), i64::from(self.step));
        let at_limit = match i {
            MINUS_AT => value - step < i64::from(self.min),
            _ => value + step > i64::from(self.max),
        };
        f32::from(u8::from(at_limit))
    }

    /// Where stepper `i`'s fill is headed: a press moves it `preview` toward the on role.
    fn fill_target(&self, i: usize) -> f32 {
        match self.hold {
            Hold::Held { stepper, .. } if stepper == i && self.limit_of(i) == 0. => {
                self.tuning.group.preview
            }
            Hold::Held { .. } | Hold::Free => 0.,
        }
    }

    /// Moves the value by `steps` steps, clamped.
    fn bump(&mut self, steps: i32) {
        let next = i64::from(self.value) + i64::from(steps) * i64::from(self.step);
        self.value = next.clamp(self.min.into(), self.max.into()) as i32;
    }
}

impl Motion for SpinModel {
    type Input = SpinInput;
    type Value = i32;
    type Tuning = SpinTuning;
    const LET_GO: Option<SpinInput> = Some(SpinInput::Release);

    fn value(&self) -> i32 {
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
        // The repeat: due at `next` on the model's clock, so a replay repeats at the same frames.
        if let Hold::Held { stepper, next } = self.hold
            && self.time + f64::from(dt) >= next
        {
            self.bump(if stepper == PLUS_AT { 1 } else { -1 });
            self.hold = Hold::Held {
                stepper,
                next: next + f64::from(t.repeat_every),
            };
        }
        for i in [MINUS_AT, PLUS_AT] {
            let to = self.fill_target(i);
            let k = if to > self.fill[i].x {
                t.group.settle
            } else {
                t.group.settle_exit
            };
            spring_step(&mut self.fill[i], to, k.0, k.1, dt);
            let limit = self.limit_of(i);
            spring_step(&mut self.limit[i], limit, t.avail.0, t.avail.1, dt);
        }
        let index = self.index();
        spring_step(&mut self.shown, index, t.roll.0, t.roll.1, dt);
    }

    fn apply_now(&mut self, input: SpinInput) {
        // (hold, input) → next. Every input retargets the springs from where they are: nothing jumps.
        match (self.hold, input) {
            (Hold::Free, SpinInput::Press(i)) if i <= PLUS_AT => {
                self.hold = Hold::Held {
                    stepper: i,
                    next: self.time + f64::from(self.tuning.repeat_delay),
                };
                if self.limit_of(i) == 0. {
                    self.bump(if i == PLUS_AT { 1 } else { -1 });
                }
            }
            (Hold::Held { .. }, SpinInput::Release) => self.hold = Hold::Free,
            (_, SpinInput::By(steps)) => self.bump(steps),
            (_, SpinInput::Set(value)) => self.value = value.clamp(self.min, self.max),
            (Hold::Free, SpinInput::Release)
            | (Hold::Held { .. }, SpinInput::Press(_))
            | (Hold::Free, SpinInput::Press(_)) => {}
        }
    }

    fn moving(&self) -> bool {
        let rest = |s: &SpringState, at: f32| s.v == 0. && s.x == at;
        self.hold != Hold::Free
            || !(rest(&self.shown, self.index())
                && [MINUS_AT, PLUS_AT].iter().all(|&i| {
                    rest(&self.fill[i], self.fill_target(i))
                        && rest(&self.limit[i], self.limit_of(i))
                }))
    }

    fn held(&self) -> bool {
        self.hold != Hold::Free
    }

    fn released(mut self) -> Self {
        self.hold = Hold::Free;
        self
    }

    fn set_tuning(&mut self, tuning: SpinTuning) {
        self.tuning = tuning;
    }

    fn key(&self, key: &str) -> Option<SpinInput> {
        // Key → input (WAI-ARIA spin button): arrows step, Page keys step by ten, Home and End jump.
        match key {
            "up" | "right" => Some(SpinInput::By(1)),
            "down" | "left" => Some(SpinInput::By(-1)),
            "pageup" => Some(SpinInput::By(10)),
            "pagedown" => Some(SpinInput::By(-10)),
            "home" => Some(SpinInput::Set(self.min)),
            "end" => Some(SpinInput::Set(self.max)),
            _ => None,
        }
    }

    fn end(&self) -> Option<bool> {
        match self.value {
            v if v == self.min => Some(false),
            v if v == self.max => Some(true),
            _ => None,
        }
    }
}

/// The two rows rolling through the field: (value, offset in field heights from the field's top; 0 = in place,
/// −1 = one field above). The rows are the steps either side of where the roll is; at rest only one shows.
pub fn roll_rows(model: &SpinModel) -> [(i32, f32); 2] {
    let at = model.shown.x;
    let base = at.floor();
    let value = |i: f32| {
        let value = i64::from(model.min) + i as i64 * i64::from(model.step);
        value.clamp(i32::MIN.into(), i32::MAX.into()) as i32
    };
    [(value(base), base - at), (value(base + 1.), base + 1. - at)]
}

/// What [`spin_parts`] needs besides the model.
#[derive(Clone, Copy)]
pub struct Frame {
    /// The box's top-left, logical px; the control is centred in it.
    pub origin: Point<Pixels>,
    /// The box's width, logical px.
    pub width: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Whether the focus ring shows (keyboard focus).
    pub ring: bool,
    /// Sizes.
    pub metrics: SpinMetrics,
}

/// The spin button's parts, in drawing order, device px: every size even about one whole-pixel centre line and
/// every edge whole, so GPUI's edge snapping draws exactly these rectangles.
pub fn spin_parts(frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let (m, g) = (frame.metrics, frame.metrics.group);
    let cy = dev(f32::from(frame.origin.y) * s) + dev(g.height * s / 2.);
    let (bh, ring, gap) = (even(g.height * s), dev(g.ring() * s), dev(g.gap * s));
    let (sw, fw, icon) = (even(m.stepper_w * s), even(m.field_w * s), even(m.icon * s));
    let total = 2. * sw + fw + 2. * gap;
    let left = dev(f32::from(frame.origin.x) * s) + dev((frame.width * s - total) / 2.);
    let (field, plus) = (left + sw + gap, left + sw + gap + fw + gap);
    let cell = |name, x, w| Part {
        name,
        bounds: rect(x, cy - bh / 2., w, bh),
        opacity: 1.,
    };
    let slot = |name, x| Part {
        name,
        bounds: rect(x + (sw - icon) / 2., cy - icon / 2., icon, icon),
        opacity: 1.,
    };
    vec![
        Part {
            name: "ring",
            bounds: rect(
                left - ring,
                cy - bh / 2. - ring,
                total + 2. * ring,
                bh + 2. * ring,
            ),
            opacity: f32::from(u8::from(frame.ring)),
        },
        cell("minus", left, sw),
        cell("value", field, fw),
        cell("plus", plus, sw),
        Part {
            name: "digits",
            bounds: rect(
                field,
                cy - even(g.label_row * s) / 2.,
                fw,
                even(g.label_row * s),
            ),
            opacity: 1.,
        },
        slot("minus-icon", left),
        slot("plus-icon", plus),
    ]
}

/// The spin button's state entity.
pub type SpinState = ChoiceState<SpinModel>;

/// The parts hook: called each paint with the drawn parts (debug harnesses).
type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The elastic spin button element: minus, the rolling value, plus; centred in its box, which hugs the control (its
/// focus ring included) unless [`ElasticSpinButton::width`] widens it.
#[derive(IntoElement)]
pub struct ElasticSpinButton {
    state: Entity<SpinState>,
    label: SharedString,
    width: Option<f32>,
    metrics: Option<SpinMetrics>,
    tuning: Option<SpinTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticSpinButton {
    /// A spin button over `state`, named `label` for the screen reader, in a box as wide as the control.
    pub fn new(state: &Entity<SpinState>, label: impl Into<SharedString>) -> Self {
        Self {
            state: state.clone(),
            label: label.into(),
            width: None,
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// Sizes for this instance, over the theme's (`theme.parts.elastic_spin_button.metrics`).
    pub fn metrics(mut self, metrics: SpinMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: SpinTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// The box's width, logical px, the control centred in it. Never narrower than the control and its focus ring
    /// (`metrics.total()` plus the ring on both sides): a smaller width hugs the control; for a smaller control,
    /// give smaller [`metrics`](Self::metrics).
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Debug hook: `hook` gets every drawn part each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticSpinButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.elastic_spin_button;
        let metrics = self.metrics.unwrap_or(tokens.metrics).at_text_scale(cx);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let g = metrics.group;
        let state = self.state.clone();
        state.update(cx, |s, cx| s.prepare(tuning, cx));
        let (model, disabled, focus) = {
            let s = state.read(cx);
            (s.model.clone(), s.disabled, s.focus.clone())
        };
        let colours = cx.theme().colors;
        let fills = ButtonFills::of(&colours, disabled);
        let font = elastic_font(window, cx);
        let icons = cx.theme().parts.icons.set.clone();
        let hug = metrics.total();
        let width = self.width.map_or(hug, |width| width.max(hug));
        let (label, on_parts) = (self.label.clone(), self.on_parts);
        let height = g.height;
        let paint_state = state.clone();
        let key_state = state.clone();
        let (left, centre) = ((width - metrics.total()) / 2., metrics.field_w);
        // The screen reader's nodes sit under the canvas, so they never take its pointer.
        let stepper = |i: usize, x: f32, name: &'static str| {
            div()
                .id(("elastic-spin-node", i))
                .absolute()
                .top_0()
                .left(px(x))
                .w(px(metrics.stepper_w))
                .h(px(g.height))
                .role(Role::Button)
                .aria_label(name)
        };
        div()
            .id(("elastic-spin-button", state.entity_id()))
            .track_focus(&focus.clone().tab_stop(!disabled))
            .role(Role::SpinButton)
            .aria_label(label)
            .aria_numeric_value(f64::from(model.value))
            .aria_min_numeric_value(f64::from(model.min))
            .aria_max_numeric_value(f64::from(model.max))
            .aria_numeric_value_step(f64::from(model.step))
            .aria_disabled(disabled)
            .relative()
            .w(px(width))
            // A fixed box: siblings never squeeze it under what it paints.
            .flex_none()
            .h(px(height))
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                if !crate::slider::chorded(&event.keystroke.modifiers)
                    && key_state.update(cx, |s, cx| s.key(&event.keystroke.key, cx))
                {
                    cx.stop_propagation();
                }
            })
            .child(stepper(MINUS_AT, left, "Decrease"))
            .child(stepper(
                PLUS_AT,
                left + metrics.stepper_w + g.gap + centre + g.gap,
                "Increase",
            ))
            .child(
                canvas(
                    move |bounds, window, _| hitbox(bounds, window),
                    move |bounds, hitbox, window, cx| {
                        let s = window.scale_factor();
                        let model = paint_state.read(cx).model.clone();
                        let frame = Frame {
                            origin: bounds.origin,
                            width,
                            scale: s,
                            ring: crate::part_draw::ring_visible(&focus, window, cx),
                            metrics,
                        };
                        let parts = spin_parts(&frame);
                        let find =
                            |name: &str| parts.iter().find(|p| p.name == name).map(|p| p.bounds);
                        let (hovers, fading) = paint_state.read(cx).hovers(cx);
                        // Cell colours: the button's, toward muted by the limit.
                        let button = |i: usize| {
                            fills.fill(model.fill[i].x, model.tuning.group.preview, hovers[i])
                        };
                        let cell = |i: usize| {
                            mix(button(i), colours.muted, model.limit[i].x.clamp(0., 1.))
                        };
                        let glyph_colour = |i: usize| {
                            let ink = fills.ink(button(i));
                            mix(
                                ink,
                                colours.muted_foreground,
                                model.limit[i].x.clamp(0., 1.),
                            )
                        };
                        let still = fills.fill(0., model.tuning.group.preview, 0.);
                        for part in parts.iter().filter(|p| p.opacity > 0.) {
                            let b = logical(&part.bounds, s);
                            // Part → how it is drawn. A new part adds a row.
                            match part.name {
                                "ring" => paint_box_ring(
                                    window,
                                    &cx.theme().radius,
                                    &part.bounds,
                                    s,
                                    [g.radius + g.ring(); 4],
                                    g.ring_w,
                                    colours.ring,
                                ),
                                "minus" => paint_box_corners(
                                    window,
                                    &cx.theme().radius,
                                    &part.bounds,
                                    s,
                                    [g.radius, g.inner, g.inner, g.radius],
                                    cell(MINUS_AT),
                                ),
                                "plus" => paint_box_corners(
                                    window,
                                    &cx.theme().radius,
                                    &part.bounds,
                                    s,
                                    [g.inner, g.radius, g.radius, g.inner],
                                    cell(PLUS_AT),
                                ),
                                "value" => {
                                    paint_box_corners(
                                        window,
                                        &cx.theme().radius,
                                        &part.bounds,
                                        s,
                                        [g.inner; 4],
                                        still,
                                    );
                                    // The rolling rows, clipped to the field: each a field-height apart.
                                    window.with_content_mask(
                                        Some(ContentMask::rect(b)),
                                        |window| {
                                            for (value, offset) in roll_rows(&model) {
                                                let text: SharedString = value.to_string().into();
                                                let line = shape(
                                                    window,
                                                    &text,
                                                    g.font,
                                                    fills.ink(still),
                                                    &font,
                                                );
                                                let w = px(f32::from(line.width));
                                                let row = px(g.label_row);
                                                let at = gpui::Bounds::new(
                                                    point(
                                                        b.origin.x + (b.size.width - w) / 2.,
                                                        b.origin.y
                                                            + (b.size.height - row) / 2.
                                                            + b.size.height * offset,
                                                    ),
                                                    gpui::size(w, row),
                                                );
                                                paint_text(&line, &at, TextAlign::Left, window, cx);
                                            }
                                        },
                                    );
                                }
                                "minus-icon" | "plus-icon" => {
                                    let plus = part.name == "plus-icon";
                                    let name = if plus { "plus" } else { "minus" };
                                    if let Some(paths) = icons.get(name) {
                                        let colour = glyph_colour(usize::from(plus));
                                        paint_icon(
                                            window,
                                            paths,
                                            b,
                                            metrics.icon,
                                            metrics.stroke,
                                            colour,
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                        if let Some(hook) = &on_parts {
                            hook(&parts, window, cx);
                        }
                        if (model.moving() || fading)
                            && matches!(paint_state.read(cx).clock, Clock::Live(_))
                        {
                            window.request_animation_frame();
                        }
                        // Hit spans of the two steppers in the canvas's own logical px.
                        let span = |name: &str| {
                            find(name).map_or((0., 0.), |b| {
                                let x = b.origin.x / s - f32::from(bounds.origin.x);
                                (x, x + b.size.width / s)
                            })
                        };
                        let spans = [span("minus"), span("plus")];
                        let band = (0., g.height);
                        let stepper_at = move |p: Point<f32>| {
                            (p.y >= band.0 && p.y <= band.1)
                                .then(|| spans.iter().position(|(a, b)| p.x >= *a && p.x <= *b))
                                .flatten()
                        };
                        follow_hover(window, &hitbox, &paint_state, stepper_at);
                        wire(
                            window,
                            hitbox,
                            bounds,
                            &paint_state,
                            cx,
                            move |p| stepper_at(p).map(SpinInput::Press),
                            |_| None,
                            |_| Some(SpinInput::Release),
                        );
                    },
                )
                .size_full(),
            )
    }
}

impl ChoiceState<SpinModel> {
    /// A spin button state over `min..=max` by `step`, at `value`, on the live clock.
    pub fn spin_button(min: i32, max: i32, step: i32, value: i32, cx: &mut Context<Self>) -> Self {
        Self::new(|t| SpinModel::new(min, max, step, value, t), cx)
    }
}
