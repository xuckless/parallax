// The generic calendar: the month grid of `calendar.rs` (its dates, bounds and month arithmetic) drawn as one pure
// model advanced by an explicit clock. The owner's baseline (docs/widget-harness.md): the selection indicator travels
// between days as a shared element (Encouraged #20), months slide with Overlap (the grid first, the title a beat
// later), nothing jumps, every part on whole device pixels, every size derived ([`geometry`]).

//! The elastic calendar: a month grid whose selection indicator travels from day to day and whose months slide.

use gpui::Role as AccessRole;
use jiff::civil;
use parallax_motion::touch_physics::SpringState;

use super::DateBounds;
use crate::pickers::{
    Colour, Draw, Frame, Look, Node, PickerBase, PickerTokens, Ptr, Role, Subject, go, rests,
};
use crate::slider::elastic::{
    Measure, Rule, STEP, Side, Timed, When, dev, even, even_const, rect, rule, spring_for,
};

/// The month the lanes count from: December 2026 (month index = year·12 + month − 1).
const ZERO: i32 = 2026 * 12 + 11;

/// Month names, January first. Replace for another language.
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Weekday initials, Monday first (ISO 8601 week).
const WEEKDAYS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];

/// Sizes, logical px. Every default derives from [`PickerBase`] ([`CalendarMetrics::derive`]); the formula and reason
/// of each is its row in [`geometry`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalendarMetrics {
    /// The base numbers these were derived from.
    pub base: PickerBase,
    /// A day's cell, a square: T = 44 (the touch target).
    pub cell: f32,
    /// The header row (month buttons and title): T.
    pub header_h: f32,
    /// The weekday row: even(T/φ) = 28.
    pub weekday_h: f32,
    /// The indicator's inset from its cell: 2u = 4.
    pub inset: f32,
    /// Focus ring width: u = 2.
    pub ring_w: f32,
    /// Gap between the indicator and the ring: u = 2.
    pub ring_gap: f32,
    /// Day and weekday font size, px: base font = 14.
    pub font: f32,
    /// Title font size, px: font + u = 16.
    pub title_font: f32,
    /// A text box's height: even(font·√2) = 20.
    pub row: f32,
    /// The chevron's stroke width: u = 2.
    pub stroke: f32,
}

impl CalendarMetrics {
    /// Every size from `b`.
    pub const fn derive(b: PickerBase) -> Self {
        Self {
            base: b,
            cell: b.target,
            header_h: b.target,
            weekday_h: even_const(b.target / b.phi),
            inset: 2. * b.u,
            ring_w: b.u,
            ring_gap: b.u,
            font: b.font,
            title_font: b.font + b.u,
            row: even_const(b.font * b.line),
            stroke: b.u,
        }
    }

    /// The owner's design, derived from [`PickerBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(PickerBase::DEFAULT);

    /// The indicator's diameter: cell − 2·inset = 36 (structural: equal inset on every side).
    pub fn indicator_d(&self) -> f32 {
        self.cell - 2. * self.inset
    }

    /// The cell for a width: T, or wider when the width allows (cells ≥ T where space allows).
    pub fn cell_for(&self, width: f32) -> f32 {
        even((width / 7.).floor()).max(self.cell)
    }
}

impl Default for CalendarMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel, derived from the metrics and their base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalendarTuning {
    /// The indicator and the month slide: (ω², 2ζω) from settle ζ and time.
    pub settle: (f32, f32),
    /// The details (title, day colours) follow the body a beat later: ζ = 1, ω = 2/lag (Overlap).
    pub detail: (f32, f32),
    /// The indicator's entrance: ζ = 1 over the short time (ease-out entrance, Encouraged #1).
    pub pop: (f32, f32),
}

impl CalendarTuning {
    /// The feel from `m` and its base.
    pub fn derive(m: &CalendarMetrics) -> Self {
        let b = m.base;
        Self {
            settle: spring_for(b.settle_zeta, b.settle_time),
            detail: spring_for(1., b.detail_lag_time * 5.83 / 2.),
            pop: spring_for(1., b.stretch_time),
        }
    }
}

impl Default for CalendarTuning {
    fn default() -> Self {
        Self::derive(&CalendarMetrics::DESIGN)
    }
}

/// The calendar's defaults in the theme (`theme.parts.pickers.calendar`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct CalendarTokens {
    /// Sizes.
    pub metrics: CalendarMetrics,
    /// The feel.
    pub tuning: CalendarTuning,
}

/// The calendar's geometry table: every size, position, gap, radius and timing, derived. Add a row per new dimension;
/// the harness checks every measured row in every recorded frame.
pub fn geometry(m: &CalendarMetrics, t: &CalendarTuning) -> Vec<Rule> {
    let b = &m.base;
    let _ = t;
    vec![
        rule("base", "u (grid unit)", b.u, "u = 2", "Pixel grid: an even unit puts half of any multiple on a whole pixel at 1x.", When::Spec, Measure::None),
        rule("base", "target", b.target, "T = 44", "Fitts / minimum touch target: Apple HIG 44 pt (WCAG 2.5.8 24 px minimum).", When::Spec, Measure::None),
        rule("frame", "size constant across phases (width)", 7. * m.cell, "7 · cell", "Owner rule (the Button): a widget never changes size when its state or phase changes; the box is sized once, six rows for any month.", When::Always, Measure::Width("frame")),
        rule("frame", "size constant across phases (height)", m.header_h + m.weekday_h + 6. * m.cell, "header + weekday + 6 · cell", "As the width: months of four, five or six weeks all sit in the same six rows.", When::Always, Measure::Height("frame")),
        rule("icon", "icon slot centre constant, x (previous)", m.header_h / 2., "prev_cx − frame_left = T/2", "Owner rule (the Button): the chevron lives in one fixed T × T slot, drawn on the 24 keyline box centred in it (parallax-icons chevron-left); the slot never moves with the month.", When::Always, Measure::Distance(("frame", Side::Left), ("prev", Side::CentreX))),
        rule("icon", "icon slot centre constant, y (previous)", m.header_h / 2., "prev_cy − frame_top = T/2", "As x.", When::Always, Measure::Distance(("frame", Side::Top), ("prev", Side::CentreY))),
        rule("icon", "icon slot centre constant, x (next)", m.header_h / 2., "frame_right − next_cx = T/2", "As the previous button, mirrored.", When::Always, Measure::Distance(("next", Side::CentreX), ("frame", Side::Right))),
        rule("day", "cell width", m.cell, "cell = T", "Seven columns of one target each, so every day is a full touch target: 7 × 44 = 308. Wider space grows the cell on an even size.", When::Always, Measure::Width("day")),
        rule("day", "cell height", m.cell, "cell = T", "A square cell: the same target in both directions; six rows hold any month.", When::Always, Measure::Height("day")),
        rule("indicator", "indicator diameter", m.indicator_d(), "d = cell − 2·inset (structural)", "Equal inset on every side of the cell; a real circle (owner's Avoid #1/#16 allow it: a selection disc, not a pill).", When::Rest, Measure::Width("indicator")),
        rule("indicator", "indicator height", m.indicator_d(), "h = d", "A circle: width and height equal at rest.", When::Rest, Measure::Height("indicator")),
        rule("indicator", "indicator radius", m.indicator_d() / 2., "r = d / 2", "A circle; concentric with the ring outside it.", When::Rest, Measure::Radius("indicator")),
        rule("indicator", "inset", m.inset, "inset = 2u", "Equal on all four sides of the selected day; two grid units keep the disc off the neighbours' discs by 8 px (4 + 4).", When::Rest, Measure::Distance(("day-selected", Side::Left), ("indicator", Side::Left))),
        rule("indicator", "centred in its day, x", 0., "indicator_cx − day_cx = 0", "The indicator rests exactly on its cell: whole-pixel centre, both sizes even.", When::Rest, Measure::Distance(("day-selected", Side::CentreX), ("indicator", Side::CentreX))),
        rule("indicator", "centred in its day, y", 0., "indicator_cy − day_cy = 0", "As x.", When::Rest, Measure::Distance(("day-selected", Side::CentreY), ("indicator", Side::CentreY))),
        rule("ring", "ring offset", m.ring_gap + m.ring_w, "indicator_left − ring_left = gap + width = 2u", "Owner's design (outline 2 px); the ring's outer edge is the cell's edge (d + 2·(gap + width) = cell), so it never clips.", When::Rest, Measure::Distance(("ring", Side::Left), ("indicator", Side::Left))),
        rule("ring", "ring radius", m.indicator_d() / 2. + m.ring_gap + m.ring_w, "ring_r = indicator_r + gap + width", "Concentric radii: the ring runs parallel to the indicator.", When::Rest, Measure::Radius("ring")),
        rule("header", "month button width", b.target, "T", "Fitts: the previous and next buttons are full targets.", When::Always, Measure::Width("prev")),
        rule("header", "month button height", m.header_h, "header = T", "The header row is one target tall.", When::Always, Measure::Height("prev")),
        rule("header", "title row", m.row, "even(title font · √2)", "Inside the 1.3–1.5 UI line-height band, on an even pixel so it centres on the header's whole-pixel middle.", When::Always, Measure::Height("title")),
        rule("header", "title centred", 0., "title_cy − header_cy = 0", "One centre line for the header (both even).", When::Always, Measure::Distance(("prev", Side::CentreY), ("title", Side::CentreY))),
        rule("weekday", "weekday row", m.weekday_h, "even(T / φ) = even(27.19)", "Golden ratio under the target: a quieter row than the days, still above WCAG 2.5.8's 24 px.", When::Always, Measure::Height("weekday")),
        rule("weekday", "weekday width", m.cell, "cell", "Each weekday label sits over its column.", When::Always, Measure::Width("weekday")),
        rule("font", "day font", m.font, "font = 14", "Owner's body size. Digits are tabular (owner's Avoid #17), so a day's number never shifts its cell.", When::Spec, Measure::None),
        rule("font", "title font", m.title_font, "font + u = 16", "One grid unit over the body: a heading, no negative kerning (Avoid #4), sentence case and no period (Avoid #18/#20).", When::Spec, Measure::None),
        rule("colour", "contrast", b.contrast, "day text: foreground on background; selected: on-primary on primary", "WCAG 1.4.3 text 4.5:1 through the theme's paired roles; the selection is a solid role, never opacity (Avoid #7); days outside the bounds use the muted role (WCAG exempts inactive).", When::Spec, Measure::None),
        rule("a11y", "spoken names", 0., "weekday: full day name; day: full date", "WCAG 1.3.1 / 4.1.2: the visible single letters stay, the accessible names are 'Monday' and 'Friday, 4 December 2026'; the selected day is marked selected.", When::Spec, Measure::None),
        rule("motion", "indicator travels", 0., "ix, iy are springs toward the selected cell", "Encouraged #20: one indicator travels between days and across a month change; it appears by growing from its cell (ease-out entrance, #1), never by cutting in.", When::Spec, Measure::None),
        rule("motion", "months slide", 0., "view is a spring toward the shown month", "Morph over teleport: the grid slides by one page, the title follows a beat later (Overlap); no bounce (Encouraged #13); an interruption retargets from the current page.", When::Spec, Measure::None),
        rule("motion", "settle ζ", b.settle_zeta, "ζ = 1", "Critically damped: calm, no overshoot.", When::Spec, Measure::None),
        rule("motion", "settle time", b.settle_time, "300 ms", "Material medium duration; the owner's track fade .3 s.", When::Spec, Measure::None),
        rule("motion", "detail lag", b.detail_lag_time, "100 ms", "Overlap: the owner's 70–120 ms stagger.", When::Spec, Measure::None),
    ]
}

/// One input to the calendar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CalendarInput {
    /// Pick a day (ignored when outside the bounds).
    Select(civil::Date),
    /// Show another month, by this many (the selection stays).
    Month(i32),
    /// Move the selection by this many days (keys).
    Step(i32),
}

/// The calendar's motion: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct CalendarModel {
    /// The feel.
    pub tuning: CalendarTuning,
    /// The clock time reached, s.
    pub time: f64,
    /// The day the app calls today.
    pub today: civil::Date,
    /// The selectable days.
    pub bounds: DateBounds,
    /// The picked day.
    pub selected: Option<civil::Date>,
    /// The shown month: year·12 + month − 1.
    pub shown: i32,
    /// The view along the months, in pages from [`ZERO`].
    pub view: SpringState,
    /// The title's view, a beat behind.
    pub title: SpringState,
    /// The indicator's column, in cells along the months laid end to end (7 per month).
    pub ix: SpringState,
    /// The indicator's row.
    pub iy: SpringState,
    /// The day colours' follower of the indicator, column.
    pub fx: SpringState,
    /// The day colours' follower of the indicator, row.
    pub fy: SpringState,
    /// The indicator's size, 0 to 1.
    pub pop: SpringState,
}

fn month_of(d: civil::Date) -> i32 {
    i32::from(d.year()) * 12 + i32::from(d.month()) - 1
}

/// (column, row) of `d` in its month's grid, Monday first.
fn cell_of(d: civil::Date) -> (i32, i32) {
    let first = d.first_of_month();
    let k = i32::from(first.weekday().to_monday_zero_offset()) + i32::from(d.day()) - 1;
    (k % 7, k / 7)
}

fn date_at(month: i32, day: i32) -> Option<civil::Date> {
    let (y, m) = (month.div_euclid(12), month.rem_euclid(12) + 1);
    civil::Date::new(i16::try_from(y).ok()?, i8::try_from(m).ok()?, i8::try_from(day).ok()?).ok()
}

impl CalendarModel {
    /// At rest on December 2026 with 4 December selected, at time `t` (the harness's fixed "today").
    pub fn new(tuning: CalendarTuning, t: f64) -> Self {
        let today = civil::date(2026, 12, 4);
        let mut m = Self {
            tuning,
            time: t,
            today,
            bounds: DateBounds::default(),
            selected: Some(today),
            shown: month_of(today),
            view: SpringState { x: 0., v: 0. },
            title: SpringState { x: 0., v: 0. },
            ix: SpringState { x: 0., v: 0. },
            iy: SpringState { x: 0., v: 0. },
            fx: SpringState { x: 0., v: 0. },
            fy: SpringState { x: 0., v: 0. },
            pop: SpringState { x: 1., v: 0. },
        };
        let (x, y) = m.target();
        (m.ix.x, m.iy.x, m.fx.x, m.fy.x) = (x, y, x, y);
        m
    }

    /// The indicator's resting place (world column, row).
    fn target(&self) -> (f32, f32) {
        match self.selected {
            Some(d) => {
                let (c, r) = cell_of(d);
                (((month_of(d) - ZERO) * 7 + c) as f32, r as f32)
            }
            None => (self.ix.x, self.iy.x),
        }
    }

    fn view_target(&self) -> f32 {
        (self.shown - ZERO) as f32
    }

    fn pop_target(&self) -> f32 {
        f32::from(u8::from(self.selected.is_some()))
    }

    /// Whether `d` may be picked.
    pub fn selectable(&self, d: civil::Date) -> bool {
        self.bounds.contains(&d)
    }

    fn select(&mut self, d: civil::Date) {
        if !self.selectable(d) {
            return;
        }
        if self.selected.is_none() {
            // Nothing to travel from: the indicator appears on the day by growing (pop), not by cutting in.
            let (x, y) = {
                let (c, r) = cell_of(d);
                (((month_of(d) - ZERO) * 7 + c) as f32, r as f32)
            };
            (self.ix, self.iy) = (SpringState { x, v: 0. }, SpringState { x: y, v: 0. });
            (self.fx, self.fy) = (self.ix, self.iy);
            self.pop = SpringState { x: 0., v: 0. };
        }
        self.selected = Some(d);
        self.shown = month_of(d);
    }

    /// The model at time `t`: whole steps only.
    pub fn advance_to(&mut self, t: f64) {
        while self.time + STEP <= t + 1e-9 {
            self.step(STEP as f32);
            self.time += STEP;
        }
    }

    fn step(&mut self, dt: f32) {
        let tu = self.tuning;
        let (tx, ty) = self.target();
        let to = self.view_target();
        go(&mut self.view, to, tu.settle, dt);
        go(&mut self.ix, tx, tu.settle, dt);
        go(&mut self.iy, ty, tu.settle, dt);
        go(&mut self.title, self.view.x, tu.detail, dt);
        go(&mut self.fx, self.ix.x, tu.detail, dt);
        go(&mut self.fy, self.iy.x, tu.detail, dt);
        let to = self.pop_target();
        go(&mut self.pop, to, tu.pop, dt);
    }

    /// Whether anything still moves.
    pub fn moving(&self) -> bool {
        let (tx, ty) = self.target();
        !(rests(&self.view, self.view_target())
            && rests(&self.ix, tx)
            && rests(&self.iy, ty)
            && rests(&self.title, self.view.x)
            && rests(&self.fx, self.ix.x)
            && rests(&self.fy, self.iy.x)
            && rests(&self.pop, self.pop_target()))
    }

    /// Advances to `timed.t`, then applies its input. Every input retargets the springs from where they are.
    pub fn apply(&mut self, timed: Timed<CalendarInput>) {
        self.advance_to(timed.t);
        match timed.input {
            CalendarInput::Select(d) => self.select(d),
            CalendarInput::Month(n) => self.shown += n,
            CalendarInput::Step(n) => {
                let from = self.selected.unwrap_or(self.today);
                if let Ok(d) = from.checked_add(jiff::Span::new().days(i64::from(n))) {
                    self.select(d);
                }
            }
        }
    }
}

/// The page's days: (day, column, row) for the month `page`.
fn page_days(page: i32) -> Vec<(civil::Date, i32, i32)> {
    let Some(first) = date_at(page, 1) else {
        return Vec::new();
    };
    (1..=i32::from(first.days_in_month()))
        .filter_map(|day| {
            let d = date_at(page, day)?;
            let (c, r) = cell_of(d);
            Some((d, c, r))
        })
        .collect()
}

/// Smooth 0 to 1 as `dist` (cells) falls from `far` to `near`.
fn near(dist: f32, near: f32, far: f32) -> f32 {
    ((far - dist) / (far - near)).clamp(0., 1.)
}

impl Subject for CalendarModel {
    type Metrics = CalendarMetrics;
    type Tuning = CalendarTuning;
    type Input = CalendarInput;
    const ROLE: AccessRole = AccessRole::Grid;

    fn tokens(t: &PickerTokens) -> (CalendarMetrics, CalendarTuning) {
        (t.calendar.metrics, t.calendar.tuning)
    }
    fn time(&self) -> f64 {
        self.time
    }
    fn set_time(&mut self, t: f64) {
        self.time = t;
    }
    fn advance_to(&mut self, t: f64) {
        CalendarModel::advance_to(self, t)
    }
    fn apply(&mut self, timed: Timed<CalendarInput>) {
        CalendarModel::apply(self, timed)
    }
    fn moving(&self) -> bool {
        CalendarModel::moving(self)
    }
    fn held(&self) -> bool {
        false
    }
    fn set_tuning(&mut self, t: CalendarTuning) {
        self.tuning = t;
    }
    fn released(self) -> Self {
        self
    }
    fn size(m: &CalendarMetrics, width: f32) -> (f32, f32) {
        let cell = m.cell_for(width);
        (7. * cell, m.header_h + m.weekday_h + 6. * cell)
    }

    fn draws(&self, m: &CalendarMetrics, f: &Frame) -> Vec<Draw> {
        let s = f.scale;
        let (ox, oy) = (
            dev(f32::from(f.origin.x) * s),
            dev(f32::from(f.origin.y) * s),
        );
        let cell = even(m.cell_for(f.width) * s);
        let grid_w = 7. * cell;
        let head = even(m.header_h * s);
        let wd_h = even(m.weekday_h * s);
        let row = even(m.row * s);
        let grid_top = oy + head + wd_h;
        let grid = rect(ox, grid_top, grid_w, 6. * cell);
        let title_rect = rect(ox + head, oy, grid_w - 2. * head, head);
        // The box is sized once, for every phase (owner rule, the Button, 2026-12-04): it never changes with the month.
        let mut out = vec![Draw::new("frame", rect(ox, oy, grid_w, head + wd_h + 6. * cell), 0., Look::Bare)];
        let ink = Colour::Role(Role::Foreground);
        // Header: the month buttons and the title pages (the title slides a beat behind the grid).
        for (name, icon, x) in [
            ("prev", "chevron-left", ox),
            ("next", "chevron-right", ox + grid_w - head),
        ] {
            out.push(Draw::new(
                name,
                rect(x, oy, head, head),
                0.,
                Look::Icon(icon, ink),
            ));
        }
        let (view, title) = (self.view.x, self.title.x);
        let pages = |at: f32| {
            let lo = at.floor() as i32;
            [lo, lo + 1]
        };
        for page in pages(title) {
            let offset = dev((page as f32 - title) * title_rect.size.width);
            let month = page + ZERO;
            if (page as f32 - title).abs() >= 1. {
                continue;
            }
            let text = format!(
                "{} {}",
                MONTHS[month.rem_euclid(12) as usize],
                month.div_euclid(12)
            );
            out.push(
                Draw::new(
                    "title",
                    rect(
                        title_rect.origin.x + offset,
                        oy + (head - row) / 2.,
                        title_rect.size.width,
                        row,
                    ),
                    0.,
                    Look::Text {
                        text,
                        size: m.title_font,
                        colour: ink,
                        centred: true,
                    },
                )
                .clipped(title_rect),
            );
        }
        for (i, label) in WEEKDAYS.iter().enumerate() {
            out.push(Draw::new(
                "weekday",
                rect(ox + i as f32 * cell, oy + head, cell, wd_h),
                0.,
                Look::Text {
                    text: (*label).into(),
                    size: m.font,
                    colour: ink,
                    centred: true,
                },
            ));
        }
        // The days of each visible page: the colour of a number follows the indicator's follower (Overlap).
        let (fx, fy) = (self.fx.x, self.fy.x);
        for page in pages(view) {
            if (page as f32 - view).abs() >= 1. {
                continue;
            }
            let offset = dev((page as f32 - view) * grid_w);
            for (d, c, r) in page_days(page + ZERO) {
                let world = (page as f32) * 7. + c as f32;
                let dist = ((world - fx).powi(2) + (r as f32 - fy).powi(2)).sqrt();
                let k = if self.selected.is_some() { near(dist, 0.2, 0.6) } else { 0. };
                let colour = if !self.selectable(d) {
                    Colour::Role(Role::Quiet)
                } else if d == self.today {
                    Colour::Mix(Role::Primary, Role::OnPrimary, k)
                } else {
                    Colour::Mix(Role::Foreground, Role::OnPrimary, k)
                };
                let name = if Some(d) == self.selected && self.pop.x > 0. {
                    "day-selected"
                } else {
                    "day"
                };
                out.push(
                    Draw::new(
                        name,
                        rect(
                            ox + offset + c as f32 * cell,
                            grid_top + r as f32 * cell,
                            cell,
                            cell,
                        ),
                        0.,
                        Look::Text {
                            text: d.day().to_string(),
                            size: m.font,
                            colour,
                            centred: true,
                        },
                    )
                    .clipped(grid),
                );
            }
        }
        if self.selected.is_some() && self.pop.x > 0. {
            let d = even(m.indicator_d() * s * self.pop.x.min(1.));
            let cx = ox + dev((self.ix.x - view * 7.) * cell) + cell / 2.;
            let cy = grid_top + dev(self.iy.x * cell) + cell / 2.;
            // Drawn under the day numbers' text but over the page: pushed first by reordering below.
            let disc = Draw::new(
                "indicator",
                rect(cx - d / 2., cy - d / 2., d, d),
                d / 2.,
                Look::Fill(Colour::Role(Role::Primary)),
            )
            .clipped(grid);
            let ring = dev((m.ring_gap + m.ring_w) * s);
            let outer = d + 2. * ring;
            let focus = Draw::new(
                "ring",
                rect(cx - outer / 2., cy - outer / 2., outer, outer),
                outer / 2.,
                Look::Ring(Colour::Role(Role::Ring), dev(m.ring_w * s)),
            )
            .clipped(grid)
            .when(f.ring);
            // The disc goes under the numbers: the first day part's index.
            let at = out.iter().position(|p| p.part.name.starts_with("day")).unwrap_or(0);
            out.insert(at, disc);
            out.push(focus);
        }
        out
    }

    fn pointer(&self, m: &CalendarMetrics, f: &Frame, ptr: Ptr) -> Vec<CalendarInput> {
        let Ptr::Down(x, y) = ptr else {
            return Vec::new();
        };
        let cell = m.cell_for(f.width);
        let w = 7. * cell;
        if y < m.header_h {
            return match (x < m.header_h, x >= w - m.header_h) {
                (true, _) => vec![CalendarInput::Month(-1)],
                (_, true) => vec![CalendarInput::Month(1)],
                (false, false) => Vec::new(),
            };
        }
        let top = m.header_h + m.weekday_h;
        if y < top || x < 0. || x >= w {
            return Vec::new();
        }
        let k = ((y - top) / cell).floor() as i32 * 7 + (x / cell).floor() as i32;
        let Some(first) = date_at(self.shown, 1) else {
            return Vec::new();
        };
        let day = k - i32::from(first.weekday().to_monday_zero_offset()) + 1;
        match date_at(self.shown, day) {
            Some(d) if day >= 1 && d.month() == first.month() => vec![CalendarInput::Select(d)],
            _ => Vec::new(),
        }
    }

    fn key(&self, key: &str, shift: bool) -> Option<CalendarInput> {
        // Key → what it does. Add a key with a row.
        Some(match (key, shift) {
            ("left", _) => CalendarInput::Step(-1),
            ("right", _) => CalendarInput::Step(1),
            ("up", _) => CalendarInput::Step(-7),
            ("down", _) => CalendarInput::Step(7),
            ("pageup", false) => CalendarInput::Month(-1),
            ("pagedown", false) => CalendarInput::Month(1),
            ("pageup", true) => CalendarInput::Month(-12),
            ("pagedown", true) => CalendarInput::Month(12),
            _ => return None,
        })
    }

    fn resize(&self, _: &CalendarMetrics, _: f32) -> Option<CalendarInput> {
        None
    }

    fn rules(m: &CalendarMetrics, t: &CalendarTuning) -> Vec<Rule> {
        geometry(m, t).into_iter().map(|r| r.tol(0.5)).collect()
    }

    fn a11y(&self, m: &CalendarMetrics, width: f32) -> Vec<Node> {
        // Weekday letters stay visible; their spoken names are the full day names, a day's the full date.
        let cell = m.cell_for(width);
        let top = m.header_h + m.weekday_h;
        let mut nodes: Vec<Node> = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
            .iter()
            .enumerate()
            .map(|(i, name)| Node {
                label: (*name).into(),
                role: AccessRole::ColumnHeader,
                at: (i as f32 * cell, m.header_h, cell, m.weekday_h),
                selected: false,
                disabled: false,
            })
            .collect();
        nodes.extend(page_days(self.shown).into_iter().map(|(d, c, r)| Node {
            label: d.strftime("%A, %-d %B %Y").to_string(),
            role: AccessRole::GridCell,
            at: (c as f32 * cell, top + r as f32 * cell, cell, cell),
            selected: Some(d) == self.selected,
            disabled: !self.selectable(d),
        }));
        nodes
    }

    fn applies(&self, rule: &Rule) -> bool {
        match rule.when {
            When::Always => true,
            When::Rest | When::RestAtMin | When::RestAtMax => !self.moving(),
            When::Shown | When::Spec => false,
        }
    }

    fn value_text(&self) -> String {
        self.selected.map(|d| d.to_string()).unwrap_or_default()
    }
}
