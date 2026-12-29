// The generic date picker: the elastic date field and the elastic calendar on one surface. The owner's baseline
// (docs/widget-harness.md): the field morphs into the calendar (the surface grows from the field's rectangle, no cut,
// MORPH OVER TELEPORT), the surface moves first and the calendar settles in a beat later (Overlap), revealed by the
// growing surface rather than by opacity, and a date picked in the calendar travels into the field.

//! The elastic date picker: a date field that opens into a month calendar by growing, one surface.

use gpui::{Bounds, Role as AccessRole};
use jiff::civil;
use parallax_motion::touch_physics::SpringState;

use crate::calendar::elastic::{CalendarInput, CalendarMetrics, CalendarModel, CalendarTuning};
use crate::overlays::{OverlayBase, clear_of};
use crate::pickers::{
    Colour, Draw, Frame, Look, Over, PickerBase, PickerTokens, Ptr, Role, Subject, go, rests,
};
use crate::slider::elastic::{
    Measure, Rule, STEP, Side, Timed, When, dev, even, even_const, rect, rule, spring_for,
};
use crate::text_field::elastic::RAISED;
use crate::time_field::elastic::{FieldInput, FieldMetrics, FieldModel, FieldTuning};

/// Sizes, logical px, derived from [`PickerBase`]; the formula and reason of each is its row in [`geometry`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DatePickerMetrics {
    /// The base numbers these were derived from.
    pub base: PickerBase,
    /// The field's sizes.
    pub field: FieldMetrics,
    /// The calendar's sizes.
    pub calendar: CalendarMetrics,
    /// The open surface's padding around the field row and calendar: 2u = 4.
    pub pad: f32,
    /// The gap between the field row and the calendar: u = 2.
    pub gap: f32,
    /// How far the calendar settles in from above: even(T/φ) = 28 (the weekday row's height, one row of travel).
    pub travel: f32,
}

impl DatePickerMetrics {
    /// Every size from `b`.
    pub const fn derive(b: PickerBase) -> Self {
        Self {
            base: b,
            field: FieldMetrics::derive(b),
            calendar: CalendarMetrics::derive(b),
            pad: 2. * b.u,
            gap: b.u,
            travel: even_const(b.target / b.phi),
        }
    }

    /// The owner's design, derived from [`PickerBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(PickerBase::DEFAULT);

    /// The calendar's width: seven cells.
    pub fn cal_w(&self) -> f32 {
        7. * self.calendar.cell
    }

    /// The calendar's height: header + weekdays + six rows.
    pub fn cal_h(&self) -> f32 {
        self.calendar.header_h + self.calendar.weekday_h + 6. * self.calendar.cell
    }

    /// The open surface's width: calendar + 2·pad.
    pub fn open_w(&self) -> f32 {
        self.cal_w() + 2. * self.pad
    }

    /// The open surface's height: pad + field row + gap + calendar + pad.
    pub fn open_h(&self) -> f32 {
        2. * self.pad + self.field.height + self.gap + self.cal_h()
    }

    /// The open surface's corner radius: field radius + pad (concentric with the field row inside it).
    pub fn open_radius(&self) -> f32 {
        self.field.radius() + self.pad
    }
}

impl Default for DatePickerMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel, derived from the metrics and their base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DatePickerTuning {
    /// The surface's growth: (ω², 2ζω) from settle ζ and time.
    pub settle: (f32, f32),
    /// The calendar's settle-in follows the surface a beat later (Overlap).
    pub detail: (f32, f32),
    /// The inner calendar's feel.
    pub calendar: CalendarTuning,
    /// The inner field's feel.
    pub field: FieldTuning,
}

impl DatePickerTuning {
    /// The feel from `m` and its base.
    pub fn derive(m: &DatePickerMetrics) -> Self {
        let b = m.base;
        Self {
            settle: spring_for(b.settle_zeta, b.settle_time),
            detail: spring_for(1., b.detail_lag_time * 5.83 / 2.),
            calendar: CalendarTuning::derive(&m.calendar),
            field: FieldTuning::derive(&m.field),
        }
    }
}

impl Default for DatePickerTuning {
    fn default() -> Self {
        Self::derive(&DatePickerMetrics::DESIGN)
    }
}

/// The date picker's defaults in the theme (`theme.parts.pickers.date_picker`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct DatePickerTokens {
    /// Sizes.
    pub metrics: DatePickerMetrics,
    /// The feel.
    pub tuning: DatePickerTuning,
}

/// The geometry table: every size, position, gap, radius and timing, derived.
pub fn geometry(m: &DatePickerMetrics, t: &DatePickerTuning) -> Vec<Rule> {
    let b = &m.base;
    let _ = t;
    let mut rules = vec![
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
            "frame",
            "size constant across phases (width)",
            0.,
            "frame_right − field_box_right = 0",
            "The box in the page is the field's, open or closed: the calendar opens over the page, so nothing around the picker moves and no empty room is kept.",
            When::Always,
            Measure::Distance(("field-box", Side::Right), ("frame", Side::Right)),
        ),
        rule(
            "frame",
            "size constant across phases (height)",
            m.field.height,
            "h = T",
            "As the width.",
            When::Always,
            Measure::Height("frame"),
        ),
        rule(
            "frame",
            "closed field box height",
            m.field.height,
            "h = T",
            "Owner rule (the Button): the field box keeps its height whatever the phase or value.",
            When::Always,
            Measure::Height("field-box"),
        ),
        rule(
            "frame",
            "closed card equals the field box",
            0.,
            "card_right − field_box_right = 0 at rest closed",
            "Closed, the card is exactly the field's box (no value, focus or phase widens it); the field row inside is the date field's own slot layout.",
            When::RestAtMin,
            Measure::Distance(("field-box", Side::Right), ("card", Side::Right)),
        ),
        rule(
            "card",
            "closed height",
            m.field.height,
            "h = field height = T",
            "Closed, the surface is the field's own rectangle: the picker rests as one target.",
            When::RestAtMin,
            Measure::Height("card"),
        ),
        rule(
            "card",
            "open height",
            m.open_h(),
            "h = 2·pad + T + gap + calendar",
            "Pad, field row, gap and the calendar's header, weekday row and six rows.",
            When::RestAtMax,
            Measure::Height("card"),
        ),
        rule(
            "card",
            "open width",
            m.open_w(),
            "w = 7·cell + 2·pad",
            "The calendar's seven target-wide columns plus the pad on both sides.",
            When::RestAtMax,
            Measure::Width("card"),
        ),
        rule(
            "card",
            "open radius",
            m.open_radius(),
            "r = field radius + pad = 12",
            "Concentric radii: the field row's curve (8) runs parallel to the surface's, one pad inside. Closed, the radius is the field's 8: it grows with the surface.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "card",
            "pad",
            m.pad,
            "pad = 2u",
            "Two grid units, the field's own inset: the field row keeps its distance to the edge as it moves in.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "card",
            "calendar gap",
            m.gap,
            "gap = u",
            "One grid unit: the calendar's header row is itself a full target, so no extra air.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "card",
            "calendar travel",
            m.travel,
            "travel = even(T / φ) = 28",
            "The calendar settles in from one weekday row above its place, a beat after the surface: Overlap, revealed by the growing surface's clip, never by opacity.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "calendar",
            "cell",
            m.calendar.cell,
            "cell = T",
            "As the calendar: every day a full target.",
            When::Always,
            Measure::Width("day"),
        ),
        rule(
            "motion",
            "card grows over the page",
            0.,
            "a popup over the field, kept inside the window",
            "Allowed by design: an overlay opening, not a widget resizing: the box in the page stays the field's (frame rows above), so nothing around the picker moves; the card grows from the field's rectangle by one spring, and moves only as far as the window's edge asks.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "morph, never teleport",
            0.,
            "card width, height and radius are one spring toward open or closed",
            "The field's rectangle becomes the calendar's surface: it grows from where it is; an interruption retargets from the current size; no bounce (Encouraged #13).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "settle ζ",
            b.settle_zeta,
            "ζ = 1",
            "Critically damped: calm.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "settle time",
            b.settle_time,
            "200 ms",
            "Material medium duration; closing takes a fifth less: the calendar leaves first, then the surface.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "detail lag",
            b.detail_lag_time,
            "100 ms",
            "Overlap: the owner's 70–120 ms stagger.",
            When::Spec,
            Measure::None,
        ),
    ];
    rules.extend(
        crate::calendar::elastic::geometry(&m.calendar, &t.calendar)
            .into_iter()
            .filter(|r| {
                r.part == "indicator"
                    || r.part == "ring"
                    || r.part == "header"
                    || r.part == "weekday"
            }),
    );
    rules
}

/// One input to the date picker.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DatePickerInput {
    /// Open or close the calendar.
    Open(bool),
    /// To the calendar.
    Calendar(CalendarInput),
    /// To the field.
    Field(FieldInput),
}

/// The date picker's motion: its surface springs and its two inner models. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct DatePickerModel {
    /// The feel.
    pub tuning: DatePickerTuning,
    /// The clock time reached, s.
    pub time: f64,
    /// Whether the calendar is open (its target).
    pub open: bool,
    /// The surface, 0 closed to 1 open.
    pub grow: SpringState,
    /// The calendar's settle-in, a beat behind.
    pub detail: SpringState,
    /// The date field.
    pub field: FieldModel,
    /// The calendar.
    pub calendar: CalendarModel,
}

impl DatePickerModel {
    /// Closed, on 4 December 2026, at time `t`.
    pub fn new(tuning: DatePickerTuning, t: f64) -> Self {
        Self::on(tuning, t, civil::date(2026, 12, 4))
    }

    /// As [`DatePickerModel::new`], with `today` the day the calendar highlights and opens on.
    pub fn on(tuning: DatePickerTuning, t: f64, today: civil::Date) -> Self {
        Self {
            tuning,
            time: t,
            open: false,
            grow: SpringState { x: 0., v: 0. },
            detail: SpringState { x: 0., v: 0. },
            field: FieldModel::date(tuning.field, t),
            calendar: {
                let mut c = CalendarModel::on(tuning.calendar, t, today);
                // The calendar sits on the open surface.
                c.ground = Role::Background;
                c
            },
        }
    }

    fn target(&self) -> f32 {
        f32::from(u8::from(self.open))
    }

    /// The model at time `t`: whole steps only.
    pub fn advance_to(&mut self, t: f64) {
        while self.time + STEP <= t + 1e-9 {
            let (dt, tu) = (STEP as f32, self.tuning);
            let to = self.target();
            // Opening, the surface leads and the calendar follows it. Closing takes the exits' share of the time: the
            // calendar leaves first, in a third of it, and the surface follows once hardly any of it is seen.
            let exit = OverlayBase::DEFAULT.surface_out / 3.;
            let quick = |n: f32| (tu.settle.0 / (n * n), tu.settle.1 / n);
            let (grow, grow_to, detail, detail_to) = match self.open {
                true => (tu.settle, to, tu.detail, self.grow.x),
                false => {
                    let stay = f32::from(u8::from(self.detail.x > 0.25));
                    (quick(2. * exit), stay, quick(exit), to)
                }
            };
            go(&mut self.detail, detail_to, detail, dt);
            go(&mut self.grow, grow_to, grow, dt);
            self.time += STEP;
        }
        self.field.advance_to(t);
        self.calendar.advance_to(t);
    }

    /// Whether anything still moves.
    pub fn moving(&self) -> bool {
        !(rests(&self.grow, self.target()) && rests(&self.detail, self.grow.x))
            || self.field.moving()
            || self.calendar.moving()
    }

    /// The app sets the date at time `t`: a day travels into the field and the calendar as a pick does, without
    /// opening or closing the picker; `None` empties both. Not an input: a person cannot empty a picker by picking.
    pub fn set_date(&mut self, date: Option<civil::Date>, t: f64) {
        let open = self.open;
        match date {
            Some(day) => self.apply(Timed {
                t,
                input: DatePickerInput::Calendar(CalendarInput::Select(day)),
            }),
            None => {
                self.advance_to(t);
                self.calendar.selected = None;
                self.field.editor.set_date(None);
                self.field.refresh();
            }
        }
        self.open = open;
    }

    /// Advances to `timed.t`, then applies its input.
    pub fn apply(&mut self, timed: Timed<DatePickerInput>) {
        self.advance_to(timed.t);
        let t = timed.t;
        match timed.input {
            DatePickerInput::Open(open) => self.open = open,
            DatePickerInput::Calendar(input) => {
                let was = self.calendar.selected;
                self.calendar.apply(Timed { t, input });
                // A day picked in the calendar travels into the field; the picker closes after a pick.
                if self.calendar.selected != was {
                    self.field.editor.set_date(self.calendar.selected);
                    self.field.refresh();
                }
                if matches!(input, CalendarInput::Select(_)) {
                    self.open = false;
                }
            }
            DatePickerInput::Field(input) => {
                self.field.apply(Timed { t, input });
                if let Some(d) = self.field.editor.date()
                    && self.calendar.selected != Some(d)
                {
                    self.calendar.apply(Timed {
                        t,
                        input: CalendarInput::Select(d),
                    });
                    // The calendar ignores a day outside its bounds: the field shows what it kept.
                    if self.calendar.selected != Some(d) {
                        self.field.editor.set_date(self.calendar.selected);
                        self.field.refresh();
                    }
                }
            }
        }
    }
}

/// The overlap of two device rectangles.
fn meet(a: Bounds<f32>, b: Bounds<f32>) -> Bounds<f32> {
    let (x0, y0) = (a.origin.x.max(b.origin.x), a.origin.y.max(b.origin.y));
    let x1 = (a.origin.x + a.size.width).min(b.origin.x + b.size.width);
    let y1 = (a.origin.y + a.size.height).min(b.origin.y + b.size.height);
    rect(x0, y0, (x1 - x0).max(0.), (y1 - y0).max(0.))
}

impl Subject for DatePickerModel {
    type Metrics = DatePickerMetrics;
    type Tuning = DatePickerTuning;
    type Input = DatePickerInput;
    const ROLE: AccessRole = AccessRole::ComboBox;

    fn text_scaled(metrics: DatePickerMetrics, k: f32) -> DatePickerMetrics {
        crate::text_scale::AtTextScale::at(metrics, k)
    }
    fn tokens(t: &PickerTokens) -> (DatePickerMetrics, DatePickerTuning) {
        (t.date_picker.metrics, t.date_picker.tuning)
    }
    fn time(&self) -> f64 {
        self.time
    }
    fn set_time(&mut self, t: f64) {
        self.time = t;
        self.field.time = t;
        self.calendar.time = t;
    }
    fn advance_to(&mut self, t: f64) {
        DatePickerModel::advance_to(self, t)
    }
    fn apply(&mut self, timed: Timed<DatePickerInput>) {
        DatePickerModel::apply(self, timed)
    }
    fn moving(&self) -> bool {
        DatePickerModel::moving(self)
    }
    fn held(&self) -> bool {
        false
    }
    fn set_tuning(&mut self, t: DatePickerTuning) {
        self.tuning = t;
        self.field.tuning = t.field;
        self.calendar.tuning = t.calendar;
    }
    fn released(self) -> Self {
        self
    }
    fn size(m: &DatePickerMetrics, _: f32) -> (f32, f32) {
        (m.open_w(), m.open_h())
    }

    fn over(&self, m: &DatePickerMetrics, f: &Frame) -> Option<Over> {
        Some(Over {
            closed: (self.field.layout(&m.field, f).0 / f.scale, m.field.height),
            open: self.open,
            shown: self.grow.x.clamp(0., 1.),
            surface: "card",
        })
    }

    fn marked(&self, m: &DatePickerMetrics) -> Option<(f32, f32)> {
        self.open.then(|| {
            let top = m.pad + m.field.height + m.gap;
            let (a, b) = self.calendar.marked(&m.calendar, m.cal_w());
            (top + a - m.pad, top + b + m.pad)
        })
    }

    fn dismiss(&self) -> Option<DatePickerInput> {
        self.open.then_some(DatePickerInput::Open(false))
    }

    fn draws(&self, m: &DatePickerMetrics, f: &Frame) -> Vec<Draw> {
        let s = f.scale;
        let (ox, oy) = (
            dev(f32::from(f.origin.x) * s),
            dev(f32::from(f.origin.y) * s),
        );
        let k = self.grow.x.clamp(0., 1.);
        let lerp = |a: f32, b: f32| a + (b - a) * k;
        // The closed width is the field's own (its layout); the rest are logical numbers.
        let (field_w, _) = self.field.layout(&m.field, f);
        let (w, h) = (
            dev(lerp(field_w, even(m.open_w() * s))),
            even(lerp(even(m.field.height * s), even(m.open_h() * s))),
        );
        let radius = dev(lerp(m.field.radius(), m.open_radius()) * s);
        let card = rect(ox, oy, w, h);
        // The widget's box in the page is the field's, open or closed: the surface grows over the page, and the widget's
        // neighbours never move.
        let mut out = vec![Draw::new(
            "frame",
            rect(ox, oy, field_w, even(m.field.height * s)),
            0.,
            Look::Bare,
        )];
        out.push(Draw::new(
            "card",
            card,
            radius,
            // Closed it is a field; open it is a surface over the page, near the page's own colour.
            Look::Fill(Colour::Mix(Role::Field, Role::Background, RAISED * k)),
        ));
        let at =
            |dx: f32, dy: f32| gpui::point(f.origin.x + gpui::px(dx), f.origin.y + gpui::px(dy));
        // The field row moves from the surface's corner to one pad inside it.
        let row = Frame {
            origin: at(m.pad * k, m.pad * k),
            ..*f
        };
        // The closed field's box, constant: the card equals it at rest closed (the row below).
        out.push(Draw::new(
            "field-box",
            rect(ox, oy, field_w, even(m.field.height * s)),
            0.,
            Look::Bare,
        ));
        out.extend(
            self.field
                .draws(&m.field, &row)
                .into_iter()
                .filter(|d| {
                    d.part.name != "field" && d.part.name != "ring" && d.part.name != "frame"
                })
                .map(|d| d.clipped(card)),
        );
        // The calendar settles in a beat later, from one row above its place, revealed by the surface.
        let d = self.detail.x.clamp(0., 1.);
        let cal = Frame {
            origin: at(m.pad, m.pad + m.field.height + m.gap - m.travel * (1. - d)),
            width: m.cal_w(),
            ..*f
        };
        let visible = k > 0. && d > 0.;
        // Never over the field row: under it, down to the surface's edge.
        let under = dev((m.pad * k + m.field.height) * s);
        let area = rect(ox, oy + under, w, (h - under).max(0.));
        let full = rect(
            ox,
            oy + dev((m.pad + m.field.height) * s),
            even(m.open_w() * s),
            even(m.open_h() * s) - dev((m.pad + m.field.height) * s),
        );
        // It leaves before the edge comes, and nothing at the edge is ever cut.
        let shown = f32::from(u8::from(visible)) * d * d;
        out.extend(
            self.calendar
                .draws(&m.calendar, &cal)
                .into_iter()
                .map(|mut d| {
                    d.clip = Some(meet(area, d.clip.unwrap_or(area)));
                    if d.look != Look::Bare {
                        d.part.opacity *=
                            shown * clear_of(&d.part.bounds, &area, &full, 8. * m.base.u * s);
                    }
                    d
                }),
        );
        let ring = dev((m.field.ring_gap + m.field.ring_w) * s);
        out.push(
            Draw::new(
                "ring",
                rect(ox - ring, oy - ring, w + 2. * ring, h + 2. * ring),
                radius + ring,
                Look::Ring(Colour::Role(Role::Ring), dev(m.field.ring_w * s)),
            )
            .when(f.ring),
        );
        out
    }

    fn pointer(&self, m: &DatePickerMetrics, f: &Frame, ptr: Ptr) -> Vec<DatePickerInput> {
        let Ptr::Down(x, y) = ptr else {
            return Vec::new();
        };
        let row_top = if self.open { m.pad } else { 0. };
        let row_left = row_top;
        if y < row_top + m.field.height {
            let inner = Frame {
                width: m.open_w(),
                ..*f
            };
            let mut out: Vec<_> = self
                .field
                .pointer(&m.field, &inner, Ptr::Down(x - row_left, y - row_top))
                .into_iter()
                .map(DatePickerInput::Field)
                .collect();
            out.insert(0, DatePickerInput::Open(true));
            return out;
        }
        if !self.open {
            return Vec::new();
        }
        let cal = Frame {
            width: m.cal_w(),
            ..*f
        };
        let (cx, cy) = (x - m.pad, y - (m.pad + m.field.height + m.gap));
        self.calendar
            .pointer(&m.calendar, &cal, Ptr::Down(cx, cy))
            .into_iter()
            .map(DatePickerInput::Calendar)
            .collect()
    }

    fn focus(&self, on: bool) -> Option<DatePickerInput> {
        Some(DatePickerInput::Field(FieldInput::Focus(on)))
    }

    fn key(&self, key: &str, shift: bool) -> Option<DatePickerInput> {
        match (self.open, key) {
            (true, "escape") if self.calendar.level != crate::calendar::elastic::Level::Days => {
                self.calendar.key(key, shift).map(DatePickerInput::Calendar)
            }
            (true, "escape") => Some(DatePickerInput::Open(false)),
            // Enter on a year or month grid zooms in; on the days it closes.
            (true, "enter") if self.calendar.level == crate::calendar::elastic::Level::Days => {
                Some(DatePickerInput::Open(false))
            }
            (false, "enter") => Some(DatePickerInput::Open(true)),
            (true, _) => self.calendar.key(key, shift).map(DatePickerInput::Calendar),
            (false, _) => self.field.key(key, shift).map(DatePickerInput::Field),
        }
    }

    fn resize(&self, _: &DatePickerMetrics, _: f32) -> Option<DatePickerInput> {
        None
    }

    fn rules(m: &DatePickerMetrics, t: &DatePickerTuning) -> Vec<Rule> {
        geometry(m, t).into_iter().map(|r| r.tol(0.5)).collect()
    }

    fn applies(&self, rule: &Rule) -> bool {
        let rest = !self.moving();
        match rule.when {
            When::Always => true,
            When::Rest => rest,
            When::RestAtMin => rest && !self.open,
            When::RestAtMax => rest && self.open,
            When::Shown | When::Spec => false,
        }
    }

    fn value_text(&self) -> String {
        self.calendar
            .selected
            .map(|d: civil::Date| d.to_string())
            .unwrap_or_default()
    }
}
