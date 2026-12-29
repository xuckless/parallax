// The generic date and time fields: the segment editing of `time_field.rs` (digits, steps, ranges, AM/PM; its
// `SegmentEditor` unchanged) with the owner's baseline on top: the selection highlight is one shared element that
// travels and resizes from segment to segment (Encouraged #20), appears by growing from its segment (ease-out
// entrance), and the digits are tabular (Avoid #17), so a value never shifts its neighbours.

//! The elastic date and time fields: one editor model, one highlight that travels between segments.

use gpui::Role as AccessRole;
use jiff::civil;
use parallax_motion::touch_physics::SpringState;

use super::{HourCycle, Segment, SegmentEditor, TimePrecision, english_segment_label};
use crate::pickers::{
    Colour, Draw, Frame, Look, PickerBase, PickerTokens, Ptr, Role, Subject, go, rests,
};
use crate::slider::elastic::{
    Measure, Rule, STEP, Side, Timed, When, dev, even, even_const, rect, rule, spring_for,
};

/// Sizes, logical px, derived from [`PickerBase`]; the formula and reason of each is its row in [`geometry`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldMetrics {
    /// The base numbers these were derived from.
    pub base: PickerBase,
    /// Field height: T = 44.
    pub height: f32,
    /// The highlight's inset from the field on every side: 2u = 4.
    pub inset: f32,
    /// The highlight's padding around its text: 2u = 4.
    pub pad: f32,
    /// The highlight's corner radius: 2u = 4.
    pub hl_radius: f32,
    /// Focus ring width: u = 2.
    pub ring_w: f32,
    /// Gap between the field and its ring: 2u = 4, every widget's.
    pub ring_gap: f32,
    /// Text size: the base font = 14.
    pub font: f32,
    /// A text box's height: even(font·√2) = 20.
    pub row: f32,
    /// Least contrast of a placeholder on the field fill: 4.5 (WCAG 1.4.3 text).
    pub placeholder_contrast: f32,
}

impl FieldMetrics {
    /// Every size from `b`.
    pub const fn derive(b: PickerBase) -> Self {
        Self {
            base: b,
            height: b.target,
            inset: 2. * b.u,
            pad: 2. * b.u,
            hl_radius: 2. * b.u,
            ring_w: b.u,
            ring_gap: 2. * b.u,
            font: b.font,
            row: even_const(b.font * b.line),
            placeholder_contrast: 4.5,
        }
    }

    /// The owner's design, derived from [`PickerBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(PickerBase::DEFAULT);

    /// The highlight's height: height − 2·inset = 36 (structural: equal inset above and below).
    pub fn hl_h(&self) -> f32 {
        self.height - 2. * self.inset
    }

    /// The field's corner radius: highlight radius + inset = 8 (concentric radii).
    pub fn radius(&self) -> f32 {
        self.hl_radius + self.inset
    }
}

impl Default for FieldMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel, derived from the metrics and their base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldTuning {
    /// The highlight's travel: (ω², 2ζω) from settle ζ and time.
    pub settle: (f32, f32),
    /// The text colour follows the highlight a beat later (Overlap).
    pub detail: (f32, f32),
    /// The highlight's entrance (ease-out, Encouraged #1): ζ = 1 over the short time.
    pub show: (f32, f32),
}

impl FieldTuning {
    /// The feel from `m` and its base.
    pub fn derive(m: &FieldMetrics) -> Self {
        let b = m.base;
        Self {
            settle: spring_for(b.settle_zeta, b.settle_time),
            detail: spring_for(1., b.detail_lag_time * 5.83 / 2.),
            show: spring_for(1., b.stretch_time),
        }
    }
}

impl Default for FieldTuning {
    fn default() -> Self {
        Self::derive(&FieldMetrics::DESIGN)
    }
}

/// The fields' defaults in the theme (`theme.parts.pickers.field`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct FieldTokens {
    /// Sizes.
    pub metrics: FieldMetrics,
    /// The feel.
    pub tuning: FieldTuning,
}

/// The geometry table: every size, position, gap, radius and timing, derived.
pub fn geometry(m: &FieldMetrics, t: &FieldTuning) -> Vec<Rule> {
    let b = &m.base;
    let _ = t;
    vec![
        rule(
            "base",
            "u (grid unit)",
            b.u,
            "u = 2",
            "Pixel grid: an even unit puts half of any multiple on a whole pixel at 1x.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "base",
            "target",
            b.target,
            "T = 44",
            "Fitts / minimum touch target: Apple HIG 44 pt (WCAG 2.5.8 24 px minimum).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "field",
            "field height",
            m.height,
            "h = T",
            "The field is one touch target tall; each segment's highlight spans nearly all of it.",
            When::Always,
            Measure::Height("field"),
        ),
        rule(
            "frame",
            "size constant across phases (height)",
            m.height,
            "h = T",
            "Owner rule (the Button): the field box never changes with focus, the selected segment or a typed value.",
            When::Always,
            Measure::Height("frame"),
        ),
        rule(
            "frame",
            "size constant across phases (width)",
            0.,
            "frame_right − field_right = 0",
            "The box is laid out from each segment's widest value (tabular digits), so it is one width for every value, focus and segment; the frame is that layout, the field is what is drawn.",
            When::Always,
            Measure::Distance(("frame", Side::Right), ("field", Side::Right)),
        ),
        rule(
            "colour",
            "placeholder contrast",
            m.placeholder_contrast,
            "mix(muted, foreground, t) at the least t where contrast on the field fill ≥ 4.5",
            "WCAG 1.4.3 text 4.5:1. The muted role alone is 4.35:1 on the light field fill (6.0:1 dark), so each theme's placeholder is the muted role mixed toward the foreground just until it reaches 4.5:1: quieter than a typed value (full foreground), still readable. Separators stay at the foreground.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "text",
            "digits change in place",
            0.,
            "old and new text share the segment's slot, crossfading on the short spring",
            "Owner rule (the Button): labels crossfade in place at one fixed x and baseline; the slot is as wide as the widest value, so a changed digit never shifts its neighbours (Avoid #17 tabular).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "field",
            "field radius",
            m.radius(),
            "r = hl_radius + inset = 8",
            "Concentric radii: the field's curve runs parallel to the highlight's. Owner's Avoid #16: a plain rounded rectangle, no squircle; Avoid #8: no border.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "highlight",
            "highlight height",
            m.hl_h(),
            "h = field_h − 2·inset",
            "Equal inset above and below.",
            When::Shown,
            Measure::Height("segment-hl"),
        ),
        rule(
            "highlight",
            "inset above",
            m.inset,
            "hl_top − field_top = inset = 2u",
            "Two grid units: the highlight sits clear of the field's rounded corners (inset ≥ half the corner radius).",
            When::Shown,
            Measure::Distance(("field", Side::Top), ("segment-hl", Side::Top)),
        ),
        rule(
            "highlight",
            "inset below",
            m.inset,
            "field_bottom − hl_bottom = inset",
            "Equal to the inset above, every frame it is shown.",
            When::Shown,
            Measure::Distance(("segment-hl", Side::Bottom), ("field", Side::Bottom)),
        ),
        rule(
            "highlight",
            "centred",
            0.,
            "hl_cy − field_cy = 0",
            "Shared centre line (both heights even).",
            When::Shown,
            Measure::Distance(("field", Side::CentreY), ("segment-hl", Side::CentreY)),
        ),
        rule(
            "highlight",
            "highlight padding",
            m.pad,
            "hl_left − text_left = 2u at rest",
            "Two grid units of air around the digits; the segment's slot is the width of its widest value (tabular digits), so the highlight never resizes while typing.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "text",
            "text row",
            m.row,
            "even(font · √2)",
            "Inside the 1.3–1.5 UI line-height band, on an even pixel.",
            When::Always,
            Measure::Height("seg"),
        ),
        rule(
            "text",
            "text centred",
            0.,
            "text_cy − field_cy = 0",
            "One centre line for the field.",
            When::Always,
            Measure::Distance(("field", Side::CentreY), ("seg", Side::CentreY)),
        ),
        rule(
            "ring",
            "ring offset",
            m.ring_gap + m.ring_w,
            "field_left − ring_left = gap + width = 3u",
            "Owner's design (outline 2 px, offset); keyboard focus only (WCAG 2.4.7).",
            When::Always,
            Measure::Distance(("ring", Side::Left), ("field", Side::Left)),
        ),
        rule(
            "colour",
            "contrast",
            b.contrast,
            "text: foreground on the field; highlighted: on-primary on primary",
            "WCAG 1.4.3 text 4.5:1 through the theme's paired roles; the highlight is a solid role (Avoid #7). Values are the foreground (18.2:1 light, 14.5:1 dark); placeholders are derived (next row).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "highlight resizes between segments",
            0.,
            "hl x and width interpolate between the two segments' rectangles",
            "Allowed by design: one shared indicator (Encouraged #20) travels and resizes from the year's slot to the day's; the field itself and its segment slots never change size, so nothing around the highlight moves.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "highlight travels",
            0.,
            "p, the highlight's segment position, is a spring",
            "Encouraged #20: one highlight travels and resizes between segments; it appears by growing from its segment (ease-out entrance), never by cutting in; the text colour follows a beat later (Overlap).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "settle ζ",
            b.settle_zeta,
            "ζ = 1",
            "Critically damped: calm, no overshoot (Encouraged #13).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "settle time",
            b.settle_time,
            "300 ms",
            "Material medium duration.",
            When::Spec,
            Measure::None,
        ),
    ]
}

/// One input to a field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldInput {
    /// Focus came or went.
    Focus(bool),
    /// Select a segment.
    Select(Segment),
    /// Move the selection by this many segments.
    Move(i32),
    /// Step the selected segment.
    Step(i32),
    /// A digit was typed.
    Digit(u32),
    /// Clear the selected segment.
    Clear,
    /// A or P was typed into the period.
    Period(bool),
}

/// A field's motion and value: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldModel {
    /// The feel.
    pub tuning: FieldTuning,
    /// The clock time reached, s.
    pub time: f64,
    /// The segments and their values.
    pub(crate) editor: SegmentEditor,
    /// Whether the field has focus.
    pub focused: bool,
    /// The highlight's place along the segments (fractional index).
    pub p: SpringState,
    /// The text colours' follower of `p`.
    pub fp: SpringState,
    /// The highlight's size, 0 to 1.
    pub show: SpringState,
    /// Each segment's text before its last change.
    pub old: Vec<String>,
    /// Each segment's text now.
    pub last: Vec<String>,
    /// Each segment's crossfade from `old` to `last`, 0 to 1 (digits change in place, in their fixed slot).
    pub fade: [SpringState; 4],
}

impl FieldModel {
    fn with(editor: SegmentEditor, tuning: FieldTuning, t: f64) -> Self {
        let mut m = Self {
            tuning,
            time: t,
            editor,
            focused: false,
            p: SpringState { x: 0., v: 0. },
            fp: SpringState { x: 0., v: 0. },
            show: SpringState { x: 0., v: 0. },
            old: Vec::new(),
            last: Vec::new(),
            fade: [SpringState { x: 1., v: 0. }; 4],
        };
        m.p.x = m.target();
        m.fp.x = m.p.x;
        m.last = m.labels();
        m.old = m.last.clone();
        m
    }

    /// A date field at rest on 4 December 2026, month first.
    pub fn date(tuning: FieldTuning, t: f64) -> Self {
        let today = civil::date(2026, 12, 4);
        let mut editor = SegmentEditor::for_date(super::DateOrder::Mdy, today);
        editor.set_date(Some(today));
        editor.segment = Segment::Month;
        Self::with(editor, tuning, t)
    }

    /// A time field at rest on 09:30, 12-hour.
    pub fn time(tuning: FieldTuning, t: f64) -> Self {
        let mut editor = SegmentEditor::new();
        editor.set_precision(TimePrecision::Minute);
        editor.set_hour_cycle(HourCycle::H12);
        editor.set_time(civil::time(9, 30, 0, 0));
        editor.segment = Segment::Hour;
        Self::with(editor, tuning, t)
    }

    fn index(&self) -> usize {
        self.editor
            .segments()
            .iter()
            .position(|s| *s == self.editor.segment)
            .unwrap_or(0)
    }

    fn target(&self) -> f32 {
        self.index() as f32
    }

    /// Each segment's text.
    fn labels(&self) -> Vec<String> {
        let labels = &english_segment_label;
        self.editor
            .segments()
            .iter()
            .map(|seg| self.editor.label(*seg, labels).to_string())
            .collect()
    }

    /// Notes any segment whose text changed: it crossfades from the old text in place (never shifts its slot).
    pub fn refresh(&mut self) {
        let now = self.labels();
        for (i, text) in now.iter().enumerate() {
            if self.last.get(i) != Some(text) && i < 4 {
                self.old.resize(now.len(), String::new());
                self.old[i] = self.last.get(i).cloned().unwrap_or_default();
                self.fade[i] = SpringState { x: 0., v: 0. };
            }
        }
        self.last = now;
    }

    fn show_target(&self) -> f32 {
        f32::from(u8::from(self.focused))
    }

    /// The separator after segment `i`.
    fn separator(&self, i: usize) -> &'static str {
        match self.editor.fields {
            super::Fields::Date { order, .. } => order.layout().1,
            super::Fields::Time { .. } => match self.editor.segments().get(i + 1) {
                Some(Segment::Period) | None => "",
                Some(_) => ":",
            },
        }
    }

    /// The model at time `t`: whole steps only.
    pub fn advance_to(&mut self, t: f64) {
        while self.time + STEP <= t + 1e-9 {
            let (dt, tu) = (STEP as f32, self.tuning);
            let to = self.target();
            go(&mut self.p, to, tu.settle, dt);
            go(&mut self.fp, self.p.x, tu.detail, dt);
            let to = self.show_target();
            go(&mut self.show, to, tu.show, dt);
            for fade in &mut self.fade {
                go(fade, 1., tu.show, dt);
            }
            self.time += STEP;
        }
    }

    /// Whether anything still moves.
    pub fn moving(&self) -> bool {
        !(rests(&self.p, self.target())
            && rests(&self.fp, self.p.x)
            && rests(&self.show, self.show_target())
            && self.fade.iter().all(|f| rests(f, 1.)))
    }

    /// Advances to `timed.t`, then applies its input. Every input retargets the springs from where they are.
    pub fn apply(&mut self, timed: Timed<FieldInput>) {
        self.advance_to(timed.t);
        match timed.input {
            FieldInput::Focus(on) => self.focused = on,
            FieldInput::Select(s) => {
                self.editor.select_segment(s);
            }
            FieldInput::Move(n) => {
                self.editor.move_segment(n as isize);
            }
            FieldInput::Step(n) => {
                self.editor.step(n);
            }
            FieldInput::Digit(d) => {
                self.editor.input_digit(d);
            }
            FieldInput::Clear => {
                self.editor.clear_segment();
            }
            FieldInput::Period(pm) => {
                self.editor.input_period(pm);
            }
        }
        self.refresh();
    }

    /// The layout in device px at `scale`: the field's width and each segment's (highlight x, highlight width,
    /// slot width). Slots are the width of the widest value, so typing never moves anything.
    pub fn layout(&self, m: &FieldMetrics, f: &Frame) -> (f32, Vec<(f32, f32, f32)>) {
        let s = f.scale;
        let (inset, pad) = (dev(m.inset * s), dev(m.pad * s));
        let mut x = inset;
        let segments = self.editor.segments();
        let out = segments
            .iter()
            .enumerate()
            .map(|(i, seg)| {
                let template = match seg {
                    Segment::Year => "0000",
                    Segment::Period => "AM",
                    _ => "00",
                };
                let slot = even((f.measure)(template, m.font) * s);
                let hl = slot + 2. * pad;
                let at = (x, hl, slot);
                let sep = self.separator(i);
                let gap = if i + 1 < segments.len() {
                    even((f.measure)(sep, m.font) * s) + 2. * dev(m.base.u * s)
                } else {
                    0.
                };
                x += hl + gap;
                at
            })
            .collect();
        (x + inset, out)
    }
}

impl Subject for FieldModel {
    type Metrics = FieldMetrics;
    type Tuning = FieldTuning;
    type Input = FieldInput;
    const ROLE: AccessRole = AccessRole::Group;

    fn text_scaled(metrics: FieldMetrics, k: f32) -> FieldMetrics {
        crate::text_scale::AtTextScale::at(metrics, k)
    }
    fn tokens(t: &PickerTokens) -> (FieldMetrics, FieldTuning) {
        (t.field.metrics, t.field.tuning)
    }
    fn time(&self) -> f64 {
        self.time
    }
    fn set_time(&mut self, t: f64) {
        self.time = t;
    }
    fn advance_to(&mut self, t: f64) {
        FieldModel::advance_to(self, t)
    }
    fn apply(&mut self, timed: Timed<FieldInput>) {
        FieldModel::apply(self, timed)
    }
    fn moving(&self) -> bool {
        FieldModel::moving(self)
    }
    fn held(&self) -> bool {
        false
    }
    fn set_tuning(&mut self, t: FieldTuning) {
        self.tuning = t;
    }
    fn released(self) -> Self {
        self
    }
    fn size(m: &FieldMetrics, width: f32) -> (f32, f32) {
        (width, m.height)
    }

    fn draws(&self, m: &FieldMetrics, f: &Frame) -> Vec<Draw> {
        let s = f.scale;
        let (ox, oy) = (
            dev(f32::from(f.origin.x) * s),
            dev(f32::from(f.origin.y) * s),
        );
        let (w, slots) = self.layout(m, f);
        let h = even(m.height * s);
        let (hl_h, inset) = (even(m.hl_h() * s), dev(m.inset * s));
        let row = even(m.row * s);
        let radius = dev(m.radius() * s);
        // The field's box comes from the slots' widest values, so no value, focus or highlight position changes it.
        let mut out = vec![Draw::new("frame", rect(ox, oy, w, h), 0., Look::Bare)];
        out.push(Draw::new(
            "field",
            rect(ox, oy, w, h),
            radius,
            Look::Fill(Colour::Role(Role::Field)),
        ));
        // The highlight: between two segments' rectangles by the fractional position, grown from its centre.
        let p = self.p.x.clamp(0., (slots.len() - 1) as f32);
        let (i, k) = (p.floor() as usize, p - p.floor());
        let next = slots.get(i + 1).copied().unwrap_or(slots[i]);
        let lerp = |a: f32, b: f32| a + (b - a) * k;
        let (hx, hw) = (
            dev(lerp(slots[i].0, next.0)),
            even(lerp(slots[i].1, next.1)),
        );
        let g = self.show.x.clamp(0., 1.);
        let (gw, gh) = (even(hw * g), even(hl_h * g));
        let (cx, cy) = (ox + hx + hw / 2., oy + h / 2.);
        out.push(
            Draw::new(
                "segment-hl",
                rect(cx - gw / 2., cy - gh / 2., gw, gh),
                dev(m.hl_radius * s * g),
                Look::Fill(Colour::Role(Role::Primary)),
            )
            .when(g > 0.),
        );
        let labels = &english_segment_label;
        for (n, (seg, (x, hl, slot))) in self.editor.segments().iter().zip(&slots).enumerate() {
            let near = (1. - (self.fp.x - n as f32).abs()).clamp(0., 1.) * g;
            let empty = self.editor.value(*seg).is_none();
            let placeholder = empty.then_some(m.placeholder_contrast);
            let _ = labels;
            let slot_box = rect(ox + x + (hl - slot) / 2., cy - row / 2., *slot, row);
            let fade = self.fade.get(n).map_or(1., |f| f.x.clamp(0., 1.));
            let text = |text: String, colour: Colour| Look::Text {
                text,
                size: m.font,
                colour,
                centred: true,
            };
            if fade < 1. {
                // The digits change in place: the old text fades into the slot's background, the new one out of it
                // (the highlight under a selected segment, else the field), never shifting the slot.
                let old = self.old.get(n).cloned().unwrap_or_default();
                let slot = |shown| Colour::Slot {
                    rest: Role::Foreground,
                    ground: Role::Field,
                    near,
                    shown,
                    placeholder,
                };
                out.push(Draw::new(
                    "seg-old",
                    slot_box,
                    0.,
                    text(old, slot(1. - fade)),
                ));
                out.push(Draw::new(
                    "seg",
                    slot_box,
                    0.,
                    text(self.last.get(n).cloned().unwrap_or_default(), slot(fade)),
                ));
            } else {
                let now = self.last.get(n).cloned().unwrap_or_default();
                out.push(Draw::new(
                    "seg",
                    slot_box,
                    0.,
                    text(
                        now,
                        Colour::Slot {
                            rest: Role::Foreground,
                            ground: Role::Field,
                            near,
                            shown: 1.,
                            placeholder,
                        },
                    ),
                ));
            }
            let sep = self.separator(n);
            if !sep.is_empty() && n + 1 < slots.len() {
                let (gx, gw) = (x + hl, slots[n + 1].0 - (x + hl));
                out.push(Draw::new(
                    "sep",
                    rect(ox + gx, cy - row / 2., gw, row),
                    0.,
                    Look::Text {
                        text: sep.into(),
                        size: m.font,
                        colour: Colour::Role(Role::Foreground),
                        centred: true,
                    },
                ));
            }
        }
        let ring = dev((m.ring_gap + m.ring_w) * s);
        out.push(
            Draw::new(
                "ring",
                rect(ox - ring, oy - ring, w + 2. * ring, h + 2. * ring),
                radius + ring,
                Look::Ring(Colour::Role(Role::Ring), dev(m.ring_w * s)),
            )
            .when(f.ring),
        );
        let _ = inset;
        out
    }

    fn pointer(&self, m: &FieldMetrics, f: &Frame, ptr: Ptr) -> Vec<FieldInput> {
        let Ptr::Down(x, _) = ptr else {
            return Vec::new();
        };
        let (_, slots) = self.layout(m, &Frame { scale: 1., ..*f });
        let hit = slots
            .iter()
            .zip(self.editor.segments())
            .min_by(|(a, _), (b, _)| {
                let d = |s: &&(f32, f32, f32)| (x - (s.0 + s.1 / 2.)).abs();
                d(a).total_cmp(&d(b))
            })
            .map(|(_, seg)| *seg);
        let mut out = vec![FieldInput::Focus(true)];
        out.extend(hit.map(FieldInput::Select));
        out
    }

    fn focus(&self, on: bool) -> Option<FieldInput> {
        Some(FieldInput::Focus(on))
    }

    fn key(&self, key: &str, _shift: bool) -> Option<FieldInput> {
        // Key → what it does. Add a key with a row.
        match key {
            "left" => Some(FieldInput::Move(-1)),
            "right" => Some(FieldInput::Move(1)),
            "up" => Some(FieldInput::Step(1)),
            "down" => Some(FieldInput::Step(-1)),
            "backspace" | "delete" => Some(FieldInput::Clear),
            "a" => Some(FieldInput::Period(false)),
            "p" => Some(FieldInput::Period(true)),
            digit => digit
                .parse::<u32>()
                .ok()
                .filter(|d| *d < 10 && digit.len() == 1)
                .map(FieldInput::Digit),
        }
    }

    fn resize(&self, _: &FieldMetrics, _: f32) -> Option<FieldInput> {
        None
    }

    fn rules(m: &FieldMetrics, t: &FieldTuning) -> Vec<Rule> {
        geometry(m, t).into_iter().map(|r| r.tol(0.5)).collect()
    }

    fn applies(&self, rule: &Rule) -> bool {
        match rule.when {
            When::Always => true,
            When::Rest | When::RestAtMin | When::RestAtMax => !self.moving(),
            When::Shown => self.show.x >= 0.999,
            When::Spec => false,
        }
    }

    fn value_text(&self) -> String {
        match self.editor.date() {
            Some(d) => d.to_string(),
            None => self.editor.time().to_string(),
        }
    }
}
