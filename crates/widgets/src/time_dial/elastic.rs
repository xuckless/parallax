// The generic time dial: the hour and minute faces of `time_dial.rs` (twelve numbers on a ring, a hand to the chosen
// one, the readout tiles, AM/PM) as one pure model. The owner's baseline (docs/widget-harness.md): the hand moves
// along its arc, never in a straight line between two angles (Encouraged #7), the finger owns the hand while it drags
// and a release settles it on the nearest value with a critically damped spring, the readout highlight is one shared
// element travelling between hour and minute (#20), and the numbers swap a beat after the hand sets off (Overlap).

//! The elastic time dial: a hand that arcs between hours and minutes, with a readout whose highlight travels.

use gpui::Role as AccessRole;
use parallax_motion::touch_physics::SpringState;

use crate::pickers::{
    Colour, Draw, Frame, Look, PickerBase, PickerTokens, Ptr, Role, Subject, go, rests,
};
use crate::slider::elastic::{
    Measure, Rule, STEP, Side, Timed, When, dev, even, even_const, rect, rule, spring_for,
};

/// Sizes, logical px, derived from [`PickerBase`]; the formula and reason of each is its row in [`geometry`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DialMetrics {
    /// The base numbers these were derived from.
    pub base: PickerBase,
    /// The dial's diameter: 7T, a calendar's week, at most 128u = 256 (Material 3's 256 dp dial).
    pub dial_d: f32,
    /// The readout tile's height: even(T·φ) = 70.
    pub tile_h: f32,
    /// The colon's width: even(T/φ) = 28.
    pub colon_w: f32,
    /// The hand's knob diameter: T = 44 (the touch target: the value under the finger).
    pub knob_d: f32,
    /// The hand's width: u = 2.
    pub hand_w: f32,
    /// The centre dot's diameter: 4u = 8.
    pub dot_d: f32,
    /// The gap between the readout, the dial and the period row: 4u = 8.
    pub gap: f32,
    /// The period row's height: T.
    pub period_h: f32,
    /// The period highlight's inset: 2u = 4.
    pub inset: f32,
    /// The readout and dial font size: the base font = 14.
    pub font: f32,
    /// The readout digits' size: even(tile_h/φ) = 44.
    pub big_font: f32,
    /// A text box's height: even(font·√2) = 20.
    pub row: f32,
}

impl DialMetrics {
    /// Every size from `b`.
    pub const fn derive(b: PickerBase) -> Self {
        let tile_h = even_const(b.target * b.phi);
        Self {
            base: b,
            dial_d: {
                let (most, week) = (128. * b.u, 7. * b.target);
                if week < most { week } else { most }
            },
            tile_h,
            colon_w: even_const(b.target / b.phi),
            knob_d: b.target,
            hand_w: b.u,
            dot_d: 4. * b.u,
            gap: 4. * b.u,
            period_h: b.target,
            inset: 2. * b.u,
            font: b.font,
            big_font: even_const(tile_h / b.phi),
            row: even_const(b.font * b.line),
        }
    }

    /// The owner's design, derived from [`PickerBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(PickerBase::DEFAULT);

    /// A readout tile's width: (dial − colon) / 2 = 114 (the readout spans the dial's width).
    pub fn tile_w(&self) -> f32 {
        (self.dial_d - self.colon_w) / 2.
    }

    /// The numbers' ring radius: dial radius − knob radius − 2u = 102 (the knob never leaves the face).
    pub fn ring_r(&self) -> f32 {
        self.dial_d / 2. - self.knob_d / 2. - self.inset
    }

    /// The tile's, the period row's and the highlights' corner radius: 4u = 8 (concentric with the 2u inset).
    pub fn radius(&self) -> f32 {
        2. * self.inset
    }

    /// The dial's top: tile + gap.
    pub fn dial_top(&self) -> f32 {
        self.tile_h + self.gap
    }

    /// The whole widget's height.
    pub fn height(&self) -> f32 {
        self.dial_top() + self.dial_d + self.gap + self.period_h
    }
}

impl Default for DialMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel, derived from the metrics and their base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DialTuning {
    /// The hand's arc and the readout highlight: (ω², 2ζω) from settle ζ and time.
    pub settle: (f32, f32),
    /// The numbers and their colour follow a beat later (Overlap).
    pub detail: (f32, f32),
}

impl DialTuning {
    /// The feel from `m` and its base.
    pub fn derive(m: &DialMetrics) -> Self {
        let b = m.base;
        Self {
            settle: spring_for(b.settle_zeta, b.settle_time),
            detail: spring_for(1., b.detail_lag_time * 5.83 / 2.),
        }
    }
}

impl Default for DialTuning {
    fn default() -> Self {
        Self::derive(&DialMetrics::DESIGN)
    }
}

/// The dial's defaults in the theme (`theme.parts.pickers.time_dial`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct DialTokens {
    /// Sizes.
    pub metrics: DialMetrics,
    /// The feel.
    pub tuning: DialTuning,
}

/// The dial's geometry table: every size, position, gap, radius and timing, derived.
pub fn geometry(m: &DialMetrics, t: &DialTuning) -> Vec<Rule> {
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
            "frame",
            "size constant across phases (width)",
            m.dial_d,
            "d",
            "Owner rule (the Button): a widget never changes size when its state or phase changes; hour and minute faces, AM and PM share one box.",
            When::Always,
            Measure::Width("frame"),
        ),
        rule(
            "frame",
            "size constant across phases (height)",
            m.height(),
            "tile + gap + dial + gap + period row",
            "As the width.",
            When::Always,
            Measure::Height("frame"),
        ),
        rule(
            "face",
            "dial diameter",
            m.dial_d,
            "d = 128u",
            "Material 3's 256 dp dial: twelve targets of 44 fit round the ring with room (circumference 2π·102 = 641 ≥ 12 · 44).",
            When::Always,
            Measure::Width("face"),
        ),
        rule(
            "face",
            "dial height",
            m.dial_d,
            "h = d",
            "A circle (a real one: the clock face).",
            When::Always,
            Measure::Height("face"),
        ),
        rule(
            "face",
            "dial radius",
            m.dial_d / 2.,
            "r = d / 2",
            "A circle.",
            When::Always,
            Measure::Radius("face"),
        ),
        rule(
            "ring",
            "ring radius",
            m.ring_r(),
            "R = d/2 − knob/2 − 2u = 102",
            "The knob's whole disc stays inside the face, 2u from its edge (concentric with the face).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "knob",
            "knob diameter",
            m.knob_d,
            "knob = T",
            "The value is a full touch target under the finger.",
            When::Always,
            Measure::Width("knob"),
        ),
        rule(
            "knob",
            "knob height",
            m.knob_d,
            "knob_h = knob_d",
            "A circle in every frame; the knob does not stretch (it rides the arc).",
            When::Always,
            Measure::Height("knob"),
        ),
        rule(
            "knob",
            "knob radius",
            m.knob_d / 2.,
            "r = d / 2",
            "A circle.",
            When::Always,
            Measure::Radius("knob"),
        ),
        rule(
            "knob",
            "knob text row",
            m.row,
            "even(font · √2)",
            "Inside the 1.3–1.5 UI line-height band, on an even pixel.",
            When::Always,
            Measure::Height("knob-text"),
        ),
        rule(
            "knob",
            "knob text centred x",
            0.,
            "text_cx − knob_cx = 0",
            "The value sits in its knob.",
            When::Always,
            Measure::Distance(("knob", Side::CentreX), ("knob-text", Side::CentreX)),
        ),
        rule(
            "knob",
            "knob text centred y",
            0.,
            "text_cy − knob_cy = 0",
            "As x.",
            When::Always,
            Measure::Distance(("knob", Side::CentreY), ("knob-text", Side::CentreY)),
        ),
        rule(
            "hand",
            "hand width",
            m.hand_w,
            "u",
            "One grid unit of stroke: legible against the 256 face, thinner than the knob it joins.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "hand",
            "centre dot",
            m.dot_d,
            "4u",
            "The hand's pivot, concentric with the face.",
            When::Always,
            Measure::Width("centre"),
        ),
        rule(
            "hand",
            "centre dot centred",
            0.,
            "dot_cx − face_cx = 0",
            "The pivot is the face's centre.",
            When::Always,
            Measure::Distance(("face", Side::CentreX), ("centre", Side::CentreX)),
        ),
        rule(
            "tile",
            "tile height",
            m.tile_h,
            "even(T · φ) = even(71.2)",
            "Golden ratio over the target: a readout that reads from arm's length.",
            When::Always,
            Measure::Height("tile-h"),
        ),
        rule(
            "tile",
            "tile width",
            m.tile_w(),
            "(dial − colon) / 2 = 114",
            "Two tiles and the colon span the dial's width.",
            When::Always,
            Measure::Width("tile-h"),
        ),
        rule(
            "tile",
            "highlight is the tile",
            m.tile_h,
            "hl_h = tile_h",
            "The highlight is the tile selected: the same rectangle, travelling from one tile to the other (shared element, Encouraged #20), never resizing.",
            When::Always,
            Measure::Height("tile-hl"),
        ),
        rule(
            "tile",
            "highlight width",
            m.tile_w(),
            "hl_w = tile_w",
            "As the height.",
            When::Always,
            Measure::Width("tile-hl"),
        ),
        rule(
            "tile",
            "readout digits",
            m.big_font,
            "even(tile_h / φ) = 44",
            "Golden ratio inside the tile; tabular digits (owner's Avoid #17) so the readout never shifts as it changes.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "tile",
            "tile radius",
            m.radius(),
            "r = 2·inset = 8",
            "A plain rounded rectangle (owner's Avoid #16: no squircle; #8: no border).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "period",
            "period row height",
            m.period_h,
            "h = T",
            "AM and PM are two full targets side by side.",
            When::Always,
            Measure::Height("ap"),
        ),
        rule(
            "period",
            "highlight inset above",
            m.inset,
            "ap_hl_top − ap_top = 2u",
            "Concentric with the row's 8 px radius (4 + 4); equal on every side.",
            When::Rest,
            Measure::Distance(("ap", Side::Top), ("ap-hl", Side::Top)),
        ),
        rule(
            "period",
            "highlight inset below",
            m.inset,
            "ap_bottom − ap_hl_bottom = 2u",
            "Equal to the inset above.",
            When::Rest,
            Measure::Distance(("ap-hl", Side::Bottom), ("ap", Side::Bottom)),
        ),
        rule(
            "colour",
            "contrast",
            b.contrast,
            "numbers: foreground on the face; the selection: on-primary on primary",
            "WCAG 1.4.3 text 4.5:1 through the theme's paired roles; the selection is a solid role (Avoid #7).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "the hand arcs",
            0.,
            "angle is a spring toward the nearest turn to the new value",
            "Encouraged #7: the hand sweeps the shorter way round the face, never across it; while the finger drags it follows exactly (touch physics) and on release settles with no bounce (#13).",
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
            "300 ms",
            "Material medium duration.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "detail lag",
            b.detail_lag_time,
            "100 ms",
            "Overlap: the numbers swap a beat after the hand sets off.",
            When::Spec,
            Measure::None,
        ),
    ]
}

/// Which face the dial shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// Hours, 1 to 12.
    Hour,
    /// Minutes, 0 to 55 by fives (any minute by dragging).
    Minute,
}

/// One input to the dial.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DialInput {
    /// Show a face.
    Show(Face),
    /// A pointer took the hand at this angle, turns clockwise from 12 o'clock.
    Grab(f32),
    /// The held pointer moved to this angle.
    Drag(f32),
    /// The pointer let go.
    Release,
    /// Pick AM (false) or PM (true).
    Period(bool),
    /// Step the shown face's value.
    Step(i32),
}

/// The dial's motion and value: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct DialModel {
    /// The feel.
    pub tuning: DialTuning,
    /// The clock time reached, s.
    pub time: f64,
    /// The hour, 1 to 12.
    pub hour: u8,
    /// The minute, 0 to 59.
    pub minute: u8,
    /// PM when true.
    pub pm: bool,
    /// The face shown.
    pub face: Face,
    /// The finger's angle while it holds the hand.
    pub held: Option<f32>,
    /// The hand's angle, turns (continuous, not wrapped).
    pub angle: SpringState,
    /// Where the hand settles, turns.
    pub goal: f32,
    /// The readout highlight and face, 0 hour to 1 minute.
    pub blend: SpringState,
    /// The numbers' swap, a beat behind `blend`.
    pub labels: SpringState,
    /// The period highlight, 0 AM to 1 PM.
    pub ap: SpringState,
}

/// `raw` shifted by whole turns to the one nearest `cur`.
fn near_turn(cur: f32, raw: f32) -> f32 {
    let d = raw - cur;
    cur + d - d.round()
}

impl DialModel {
    /// At rest on 9:30 AM, hour face, at time `t`.
    pub fn new(tuning: DialTuning, t: f64) -> Self {
        let mut m = Self {
            tuning,
            time: t,
            hour: 9,
            minute: 30,
            pm: false,
            face: Face::Hour,
            held: None,
            angle: SpringState { x: 0., v: 0. },
            goal: 0.,
            blend: SpringState { x: 0., v: 0. },
            labels: SpringState { x: 0., v: 0. },
            ap: SpringState { x: 0., v: 0. },
        };
        m.angle.x = m.value_turns(Face::Hour);
        m.goal = m.angle.x;
        m
    }

    /// The hand's resting angle for `face`, turns.
    fn value_turns(&self, face: Face) -> f32 {
        match face {
            Face::Hour => f32::from(self.hour % 12) / 12.,
            Face::Minute => f32::from(self.minute) / 60.,
        }
    }

    fn settle(&mut self) {
        self.goal = near_turn(self.angle.x, self.value_turns(self.face));
    }

    fn blend_target(&self) -> f32 {
        f32::from(u8::from(self.face == Face::Minute))
    }

    fn ap_target(&self) -> f32 {
        f32::from(u8::from(self.pm))
    }

    /// Takes the value the hand's angle names on the shown face.
    fn read(&mut self, turns: f32) {
        match self.face {
            Face::Hour => {
                let h = ((turns * 12.).round() as i32).rem_euclid(12) as u8;
                self.hour = if h == 0 { 12 } else { h };
            }
            Face::Minute => self.minute = ((turns * 60.).round() as i32).rem_euclid(60) as u8,
        }
    }

    /// The model at time `t`: whole steps only.
    pub fn advance_to(&mut self, t: f64) {
        while self.time + STEP <= t + 1e-9 {
            let (dt, tu) = (STEP as f32, self.tuning);
            match self.held {
                Some(raw) => {
                    self.angle = SpringState {
                        x: near_turn(self.angle.x, raw),
                        v: 0.,
                    }
                }
                None => go(&mut self.angle, self.goal, tu.settle, dt),
            }
            let to = self.blend_target();
            go(&mut self.blend, to, tu.settle, dt);
            go(&mut self.labels, self.blend.x, tu.detail, dt);
            let to = self.ap_target();
            go(&mut self.ap, to, tu.settle, dt);
            self.time += STEP;
        }
    }

    /// Whether anything still moves.
    pub fn moving(&self) -> bool {
        // Held, the angle sits on the pointer (a move is its own notify): only the other springs can still move.
        let angle = match self.held {
            Some(raw) => near_turn(self.angle.x, raw),
            None => self.goal,
        };
        !(rests(&self.angle, angle)
            && rests(&self.blend, self.blend_target())
            && rests(&self.labels, self.blend.x)
            && rests(&self.ap, self.ap_target()))
    }

    /// Advances to `timed.t`, then applies its input. Every input retargets the springs from where they are.
    pub fn apply(&mut self, timed: Timed<DialInput>) {
        self.advance_to(timed.t);
        match (self.held, timed.input) {
            (_, DialInput::Show(face)) => {
                self.face = face;
                self.settle();
            }
            (None, DialInput::Grab(raw)) | (Some(_), DialInput::Drag(raw)) => {
                self.held = Some(raw);
                self.read(raw);
            }
            (Some(_), DialInput::Grab(_)) | (None, DialInput::Drag(_) | DialInput::Release) => {}
            (Some(_), DialInput::Release) => {
                self.held = None;
                self.settle();
                // A chosen hour leads on to the minutes (Material's dial).
                if self.face == Face::Hour {
                    self.face = Face::Minute;
                    self.settle();
                }
            }
            (_, DialInput::Period(pm)) => self.pm = pm,
            (_, DialInput::Step(n)) => {
                match self.face {
                    Face::Hour => {
                        self.hour = ((i32::from(self.hour) - 1 + n).rem_euclid(12) + 1) as u8
                    }
                    Face::Minute => self.minute = (i32::from(self.minute) + n).rem_euclid(60) as u8,
                }
                self.settle();
            }
        }
    }

    /// The time as text, 12-hour.
    pub fn text(&self) -> String {
        format!(
            "{}:{:02} {}",
            self.hour,
            self.minute,
            if self.pm { "PM" } else { "AM" }
        )
    }
}

impl Subject for DialModel {
    type Metrics = DialMetrics;
    type Tuning = DialTuning;
    type Input = DialInput;
    const ROLE: AccessRole = AccessRole::Group;
    // The hand follows the finger round the dial, on both axes.
    const TOUCH_DRAG: Option<gpui::TouchDragKind> = Some(gpui::TouchDragKind::Pan);

    fn text_scaled(metrics: DialMetrics, k: f32) -> DialMetrics {
        crate::text_scale::AtTextScale::at(metrics, k)
    }
    fn tokens(t: &PickerTokens) -> (DialMetrics, DialTuning) {
        (t.time_dial.metrics, t.time_dial.tuning)
    }
    fn time(&self) -> f64 {
        self.time
    }
    fn set_time(&mut self, t: f64) {
        self.time = t;
    }
    fn advance_to(&mut self, t: f64) {
        DialModel::advance_to(self, t)
    }
    fn apply(&mut self, timed: Timed<DialInput>) {
        DialModel::apply(self, timed)
    }
    fn moving(&self) -> bool {
        DialModel::moving(self)
    }
    fn held(&self) -> bool {
        self.held.is_some()
    }
    fn set_tuning(&mut self, t: DialTuning) {
        self.tuning = t;
    }
    fn released(mut self) -> Self {
        self.held = None;
        self.settle();
        self
    }
    fn size(m: &DialMetrics, _: f32) -> (f32, f32) {
        (m.dial_d, m.height())
    }

    fn draws(&self, m: &DialMetrics, f: &Frame) -> Vec<Draw> {
        let s = f.scale;
        let (ox, oy) = (
            dev(f32::from(f.origin.x) * s),
            dev(f32::from(f.origin.y) * s),
        );
        let d = even(m.dial_d * s);
        let (tile_h, colon) = (even(m.tile_h * s), even(m.colon_w * s));
        let tile_w = (d - colon) / 2.;
        let (gap, row) = (dev(m.gap * s), even(m.row * s));
        let big_row = even(m.big_font * s * std::f32::consts::SQRT_2);
        let radius = dev(m.radius() * s);
        let ink = Colour::Role(Role::Foreground);
        // The box is sized once, for every phase (owner rule, the Button): hour and minute faces share it.
        let mut out = vec![Draw::new(
            "frame",
            rect(ox, oy, d, tile_h + gap + d + gap + even(m.period_h * s)),
            0.,
            Look::Bare,
        )];
        // The readout: two tiles and the highlight, which travels from the hour tile to the minute tile.
        let tile_x = [ox, ox + tile_w + colon];
        let b = self.blend.x.clamp(0., 1.);
        for (name, x) in [("tile-h", tile_x[0]), ("tile-m", tile_x[1])] {
            out.push(Draw::new(
                name,
                rect(x, oy, tile_w, tile_h),
                radius,
                Look::Fill(Colour::Role(Role::Field)),
            ));
        }
        out.push(Draw::new(
            "tile-hl",
            rect(ox + dev(b * (tile_w + colon)), oy, tile_w, tile_h),
            radius,
            Look::Fill(Colour::Role(Role::Primary)),
        ));
        let texts = [
            ("readout-h", tile_x[0], format!("{}", self.hour), 1. - b),
            ("readout-m", tile_x[1], format!("{:02}", self.minute), b),
        ];
        for (name, x, text, on) in texts {
            out.push(Draw::new(
                name,
                rect(x, oy + (tile_h - big_row) / 2., tile_w, big_row),
                0.,
                Look::Text {
                    text,
                    size: m.big_font,
                    colour: Colour::Mix(Role::Foreground, Role::OnPrimary, on),
                    centred: true,
                },
            ));
        }
        out.push(Draw::new(
            "colon",
            rect(ox + tile_w, oy + (tile_h - big_row) / 2., colon, big_row),
            0.,
            Look::Text {
                text: ":".into(),
                size: m.big_font,
                colour: ink,
                centred: true,
            },
        ));
        // The face, its numbers, the hand along its arc, the pivot and the knob with the value.
        let top = oy + tile_h + gap;
        let (cx, cy) = (ox + d / 2., top + d / 2.);
        out.push(Draw::new(
            "face",
            rect(ox, top, d, d),
            d / 2.,
            Look::Fill(Colour::Role(Role::Field)),
        ));
        let ring = m.ring_r() * s;
        let at = |turns: f32, r: f32| {
            let a = turns * std::f32::consts::TAU;
            (cx + r * a.sin(), cy - r * a.cos())
        };
        // The numbers swap where the labels follower crosses half way: out, then in (the colour dips to the face).
        let l = self.labels.x.clamp(0., 1.);
        let minutes = l >= 0.5;
        let dip = 1. - (1. - 2. * l).abs();
        for i in 0..12 {
            let (x, y) = at(i as f32 / 12., ring);
            let text = if minutes {
                format!("{:02}", i * 5)
            } else {
                format!("{}", if i == 0 { 12 } else { i })
            };
            out.push(Draw::new(
                "num",
                rect(
                    dev(x) - even(m.knob_d * s) / 2.,
                    dev(y) - row / 2.,
                    even(m.knob_d * s),
                    row,
                ),
                0.,
                Look::Text {
                    text,
                    size: m.font,
                    colour: Colour::Mix(Role::Foreground, Role::Field, dip),
                    centred: true,
                },
            ));
        }
        let (kx, ky) = at(self.angle.x, ring);
        let (kx, ky) = (dev(kx), dev(ky));
        let kd = even(m.knob_d * s);
        out.push(Draw::new(
            "hand",
            rect(cx.min(kx), cy.min(ky), (cx - kx).abs(), (cy - ky).abs()),
            0.,
            Look::Line(
                Colour::Role(Role::Primary),
                dev(m.hand_w * s),
                (cx, cy),
                (kx, ky),
            ),
        ));
        let dot = even(m.dot_d * s);
        out.push(Draw::new(
            "centre",
            rect(cx - dot / 2., cy - dot / 2., dot, dot),
            dot / 2.,
            Look::Fill(Colour::Role(Role::Primary)),
        ));
        out.push(Draw::new(
            "knob",
            rect(kx - kd / 2., ky - kd / 2., kd, kd),
            kd / 2.,
            Look::Fill(Colour::Role(Role::Primary)),
        ));
        let value = match self.face {
            Face::Hour => format!("{}", self.hour),
            Face::Minute => format!("{:02}", self.minute),
        };
        out.push(Draw::new(
            "knob-text",
            rect(kx - kd / 2., ky - row / 2., kd, row),
            0.,
            Look::Text {
                text: value,
                size: m.font,
                colour: Colour::Role(Role::OnPrimary),
                centred: true,
            },
        ));
        // AM and PM: two targets, one highlight between them.
        let (ap_top, ap_h) = (top + d + gap, even(m.period_h * s));
        let inset = dev(m.inset * s);
        let half = d / 2.;
        out.push(Draw::new(
            "ap",
            rect(ox, ap_top, d, ap_h),
            radius,
            Look::Fill(Colour::Role(Role::Field)),
        ));
        let a = self.ap.x.clamp(0., 1.);
        out.push(Draw::new(
            "ap-hl",
            rect(
                ox + inset + dev(a * half),
                ap_top + inset,
                half - 2. * inset,
                ap_h - 2. * inset,
            ),
            dev(m.inset * s),
            Look::Fill(Colour::Role(Role::Primary)),
        ));
        for (name, text, x, on) in [("ap-am", "AM", ox, 1. - a), ("ap-pm", "PM", ox + half, a)] {
            out.push(Draw::new(
                name,
                rect(x, ap_top + (ap_h - row) / 2., half, row),
                0.,
                Look::Text {
                    text: text.into(),
                    size: m.font,
                    colour: Colour::Mix(Role::Foreground, Role::OnPrimary, on),
                    centred: true,
                },
            ));
        }
        out.push(
            Draw::new(
                "ring",
                rect(
                    ox - 2. * inset,
                    oy - 2. * inset,
                    d + 4. * inset,
                    ap_top + ap_h - oy + 4. * inset,
                ),
                radius + 2. * inset,
                Look::Ring(Colour::Role(Role::Ring), dev(m.hand_w * s)),
            )
            .when(f.ring),
        );
        out
    }

    fn pointer(&self, m: &DialMetrics, _: &Frame, ptr: Ptr) -> Vec<DialInput> {
        let (cx, cy) = (m.dial_d / 2., m.dial_top() + m.dial_d / 2.);
        let turns = |x: f32, y: f32| {
            let a = (x - cx).atan2(-(y - cy)) / std::f32::consts::TAU;
            a - a.floor()
        };
        match ptr {
            Ptr::Move(x, y) => vec![DialInput::Drag(turns(x, y))],
            Ptr::Up => vec![DialInput::Release],
            Ptr::Down(x, y) => {
                let dist = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
                match () {
                    () if y < m.tile_h => vec![DialInput::Show(if x < m.dial_d / 2. {
                        Face::Hour
                    } else {
                        Face::Minute
                    })],
                    () if dist <= m.dial_d / 2. => vec![DialInput::Grab(turns(x, y))],
                    () if y > m.dial_top() + m.dial_d + m.gap => {
                        vec![DialInput::Period(x >= m.dial_d / 2.)]
                    }
                    () => Vec::new(),
                }
            }
        }
    }

    fn key(&self, key: &str, _shift: bool) -> Option<DialInput> {
        // Key → what it does. Add a key with a row.
        Some(match key {
            "up" | "right" => DialInput::Step(1),
            "down" | "left" => DialInput::Step(-1),
            "h" => DialInput::Show(Face::Hour),
            "m" => DialInput::Show(Face::Minute),
            "a" => DialInput::Period(false),
            "p" => DialInput::Period(true),
            _ => return None,
        })
    }

    fn resize(&self, _: &DialMetrics, _: f32) -> Option<DialInput> {
        None
    }

    fn rules(m: &DialMetrics, t: &DialTuning) -> Vec<Rule> {
        geometry(m, t).into_iter().map(|r| r.tol(0.5)).collect()
    }

    fn applies(&self, rule: &Rule) -> bool {
        match rule.when {
            When::Always => true,
            When::Rest | When::RestAtMin | When::RestAtMax => !self.moving(),
            When::Shown | When::Spec => false,
        }
    }

    fn value_text(&self) -> String {
        self.text()
    }
}
