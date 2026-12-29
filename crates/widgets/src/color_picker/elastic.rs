// The generic colour picker: the saturation and brightness area, the hue slider and the hex of `color_picker.rs` (its
// `Hsb` colour maths and gradients) as one pure model. The owner's baseline (docs/widget-harness.md): the thumbs are
// knobs that follow the finger exactly, stretch up to 12% with speed along the way they move and spring back round
// (Encouraged #5, the elastic slider's stretch), and a key press slides the thumb to its new place instead of cutting.

//! The elastic colour picker: an area and a hue bar whose thumbs stretch with speed, and the picked colour.

use gpui::{Hsla, Role as AccessRole};
use parallax_motion::touch_physics::SpringState;

use super::Hsb;
use crate::pickers::{
    Colour, Draw, Frame, Look, PickerBase, PickerTokens, Ptr, Role, Round, Subject, go, rests,
};
use crate::sizing::step;
use crate::slider::elastic::{
    Measure, Rule, STEP, Side, Timed, When, dev, even, even_const, keep, kick_for, rect, rule,
    spring_for,
};

/// Sizes, logical px, derived from [`PickerBase`]; the formula and reason of each is its row in [`geometry`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColourMetrics {
    /// The base numbers these were derived from.
    pub base: PickerBase,
    /// The area's width: 128u = 256.
    pub area_w: f32,
    /// The area's height: even(width/φ) = 158.
    pub area_h: f32,
    /// The area's and the swatch's corner radius: 4u = 8.
    pub radius: f32,
    /// A thumb's diameter at rest: 12u = 24 (the slider's and the switch's knob).
    pub thumb: f32,
    /// The thumb's rim: u = 2 (a concentric disc behind it, not a border: Avoid #8).
    pub rim: f32,
    /// The gap between rows: 4u = 8.
    pub gap: f32,
    /// The hue row's height: T (the pointer area; the bar runs along its centre line).
    pub row: f32,
    /// The hue bar's thickness: even(thumb/φ) = 14.
    pub bar: f32,
    /// The swatch's side: T.
    pub swatch: f32,
    /// The hex font size: the base font = 14.
    pub font: f32,
    /// A text box's height: even(font·√2) = 20.
    pub text_row: f32,
}

impl ColourMetrics {
    /// Every size from `b`.
    pub const fn derive(b: PickerBase) -> Self {
        let area_w = 128. * b.u;
        let thumb = step(12., b.u, b.target);
        Self {
            base: b,
            area_w,
            area_h: even_const(area_w / b.phi),
            radius: 4. * b.u,
            thumb,
            rim: b.u,
            gap: 4. * b.u,
            row: b.target,
            bar: even_const(thumb / b.phi),
            swatch: b.target,
            font: b.font,
            text_row: even_const(b.font * b.line),
        }
    }

    /// The owner's design, derived from [`PickerBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(PickerBase::DEFAULT);

    /// The widget's height: area + gap + hue row + gap + swatch row.
    pub fn height(&self) -> f32 {
        self.area_h + self.gap + self.row + self.gap + self.swatch
    }
}

impl Default for ColourMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel, derived from the metrics and their base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColourTuning {
    /// A thumb's slide to a keyed value: (ω², 2ζω) from settle ζ and time.
    pub settle: (f32, f32),
    /// The stretch spring: (ω², 2ζω).
    pub stretch_spring: (f32, f32),
    /// Most a thumb stretches with speed: 12% (owner's Encouraged #5).
    pub stretch_max: f32,
    /// Speed (px/s) per unit of stretch: the elastic slider's 1500 (the owner's).
    pub stretch_speed: f32,
    /// Peak squash on release, as the switch (unused by the colour picker's thumbs: they stretch only).
    pub release_kick: f32,
}

impl ColourTuning {
    /// The feel from `m` and its base.
    pub fn derive(m: &ColourMetrics) -> Self {
        let b = m.base;
        let stretch_spring = spring_for(b.stretch_zeta, b.stretch_time);
        Self {
            settle: spring_for(b.settle_zeta, b.settle_time),
            stretch_spring,
            stretch_max: b.stretch_max,
            stretch_speed: 1500.,
            release_kick: kick_for(0.04, b.stretch_zeta, stretch_spring.0),
        }
    }
}

impl Default for ColourTuning {
    fn default() -> Self {
        Self::derive(&ColourMetrics::DESIGN)
    }
}

/// The colour picker's defaults in the theme (`theme.parts.pickers.colour`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ColourTokens {
    /// Sizes.
    pub metrics: ColourMetrics,
    /// The feel.
    pub tuning: ColourTuning,
}

/// The geometry table: every size, position, gap, radius and timing, derived.
pub fn geometry(m: &ColourMetrics, t: &ColourTuning) -> Vec<Rule> {
    let b = &m.base;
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
            m.area_w,
            "area width",
            "Owner rule (the Button): a widget never changes size when its state changes; no colour, hold or stretch moves the box.",
            When::Always,
            Measure::Width("frame"),
        ),
        rule(
            "frame",
            "size constant across phases (height)",
            m.height(),
            "area + gap + hue row + gap + swatch",
            "As the width.",
            When::Always,
            Measure::Height("frame"),
        ),
        rule(
            "area",
            "area width",
            m.area_w,
            "128u",
            "The dial's width (256): one column of controls in the picker family.",
            When::Always,
            Measure::Width("area"),
        ),
        rule(
            "area",
            "area height",
            m.area_h,
            "even(w / φ) = even(158.2)",
            "Golden ratio: wide, but tall enough that brightness has as many steps in reach as saturation.",
            When::Always,
            Measure::Height("area"),
        ),
        rule(
            "area",
            "area radius",
            m.radius,
            "4u",
            "A plain rounded rectangle (Avoid #16: no squircle; #8: no border). The gradients are the data itself, so Avoid #19 does not apply; each is two stops, no dithering (#14).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "thumb",
            "thumb diameter",
            m.thumb,
            "12u = 4 · slider track",
            "The elastic slider's and switch's knob: one knob size across the widgets.",
            When::Rest,
            Measure::Width("area-thumb"),
        ),
        rule(
            "thumb",
            "thumb height",
            m.thumb,
            "h = d at rest",
            "A circle at rest; with speed it stretches 12% along its way (Encouraged #5) and no more.",
            When::Rest,
            Measure::Height("area-thumb"),
        ),
        rule(
            "thumb",
            "thumb radius",
            m.thumb / 2.,
            "r = d / 2",
            "A circle at rest.",
            When::Rest,
            Measure::Radius("area-thumb"),
        ),
        rule(
            "thumb",
            "rim",
            m.rim,
            "u",
            "A disc of the higher-contrast of black and white behind the thumb, concentric, so the thumb separates from any colour (WCAG 1.4.11 3:1); not a border (Avoid #8).",
            When::Rest,
            Measure::Distance(("area-thumb-rim", Side::Left), ("area-thumb", Side::Left)),
        ),
        rule(
            "thumb",
            "hue thumb centred",
            0.,
            "thumb_cy − bar_cy = 0",
            "The hue thumb rides the bar's centre line (both even).",
            When::Always,
            Measure::Distance(("hue", Side::CentreY), ("hue-thumb", Side::CentreY)),
        ),
        rule(
            "thumb",
            "hue thumb height",
            m.thumb,
            "h = d, every frame",
            "The hue thumb stretches in width only, like the slider's thumb, so it stays centred on the bar.",
            When::Always,
            Measure::Height("hue-thumb"),
        ),
        rule(
            "hue",
            "hue bar",
            m.bar,
            "even(thumb / φ) = 14",
            "Golden ratio under the thumb: the thumb overhangs by 5 on each side so it reads as a handle. A real capsule (owner's Avoid #1 allows a rail).",
            When::Always,
            Measure::Height("hue"),
        ),
        rule(
            "hue",
            "hue row",
            m.row,
            "T",
            "The pointer area is a full target; the bar runs along its centre line.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "swatch",
            "swatch side",
            m.swatch,
            "T",
            "The picked colour, one target square; its radius matches the area's.",
            When::Always,
            Measure::Width("swatch"),
        ),
        rule(
            "swatch",
            "swatch height",
            m.swatch,
            "T",
            "Square.",
            When::Always,
            Measure::Height("swatch"),
        ),
        rule(
            "swatch",
            "hex row",
            m.text_row,
            "even(font · √2)",
            "Inside the 1.3–1.5 UI line-height band; the hex is tabular (Avoid #17), so it never shifts as it changes.",
            When::Always,
            Measure::Height("hex"),
        ),
        rule(
            "swatch",
            "hex centred",
            0.,
            "hex_cy − swatch_cy = 0",
            "One centre line for the row.",
            When::Always,
            Measure::Distance(("swatch", Side::CentreY), ("hex", Side::CentreY)),
        ),
        rule(
            "motion",
            "thumbs stretch 12%",
            t.stretch_max,
            "w, h = d · (1 + min(speed / 1500, 12%))",
            "Allowed by design (owner's Encouraged #5): the thumb is a knob that stretches with speed about its own centre, so it grows by at most 2 px each side; the box, the area and the bar never change.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "stretch max",
            t.stretch_max,
            "12%",
            "Owner's Encouraged #5: stretch knobs 12% with speed; area thumbs stretch along each axis they move on, the hue thumb along its bar.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "follows the finger",
            0.,
            "a drag moves the thumb as far as the finger, at once",
            "The owner's touch physics: no lag under the finger; a press away from the thumb or a key glides it there on a critically damped spring (ζ = 1, 300 ms), never cutting.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "stretch ζ",
            b.stretch_zeta,
            "ζ = 0.7",
            "As the slider: the stretch may overshoot slightly, damped.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "stretch time",
            b.stretch_time,
            "200 ms",
            "Material short duration.",
            When::Spec,
            Measure::None,
        ),
    ]
}

/// Who holds a thumb.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// Nobody.
    Free,
    /// A pointer holds the area's thumb.
    Area,
    /// A pointer holds the hue thumb.
    Hue,
}

/// One input to the colour picker.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColourInput {
    /// A pointer is on the area at saturation, brightness (each 0 to 1): it holds the thumb.
    Area(f32, f32),
    /// A pointer is on the hue bar at this hue (0 to 1): it holds the thumb.
    Hue(f32),
    /// The pointer let go.
    Release,
    /// Keys changed the value by (hue degrees, saturation, brightness).
    Nudge(f32, f32, f32),
}

/// The picker's motion and value: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct ColourModel {
    /// The feel.
    pub tuning: ColourTuning,
    /// The clock time reached, s.
    pub time: f64,
    /// Hue, degrees 0 to 360.
    pub hue: f32,
    /// Saturation, 0 to 1.
    pub saturation: f32,
    /// Brightness, 0 to 1.
    pub brightness: f32,
    /// Who holds a thumb.
    pub hold: Hold,
    /// The area thumb's place, 0 to 1 along x (saturation).
    pub ax: SpringState,
    /// The area thumb's place, 0 to 1 along y (1 − brightness).
    pub ay: SpringState,
    /// The hue thumb's place, 0 to 1.
    pub hx: SpringState,
    /// The area thumb's width and height scale (1 = round).
    pub sx: SpringState,
    /// See `sx`.
    pub sy: SpringState,
    /// The hue thumb's width scale.
    pub sh: SpringState,
    /// Filtered speeds, px/s: area x, area y, hue x.
    pub speed: [f32; 3],
    /// The thumb travel in px: (area x, area y, hue x). Set from the metrics (it only changes with them).
    pub travel: [f32; 3],
}

impl ColourModel {
    /// At rest on a mid blue, at time `t`.
    pub fn new(tuning: ColourTuning, t: f64) -> Self {
        let m = ColourMetrics::DESIGN;
        let rest = |x| SpringState { x, v: 0. };
        let (hue, saturation, brightness) = (215., 0.7, 0.9);
        Self {
            tuning,
            time: t,
            hue,
            saturation,
            brightness,
            hold: Hold::Free,
            ax: rest(saturation),
            ay: rest(1. - brightness),
            hx: rest(hue / 360.),
            sx: rest(1.),
            sy: rest(1.),
            sh: rest(1.),
            speed: [0.; 3],
            travel: Self::travel_of(&m),
        }
    }

    fn travel_of(m: &ColourMetrics) -> [f32; 3] {
        [m.area_w - m.thumb, m.area_h - m.thumb, m.area_w - m.thumb]
    }

    /// The picked colour.
    pub fn colour(&self) -> Hsla {
        self.hsb().hsla()
    }

    fn hsb(&self) -> Hsb {
        Hsb {
            hue: self.hue,
            saturation: self.saturation * 100.,
            brightness: self.brightness * 100.,
            alpha: 1.,
        }
    }

    /// The hex text of the picked colour.
    pub fn hex(&self) -> String {
        self.hsb().hex()
    }

    fn targets(&self) -> [f32; 3] {
        [self.saturation, 1. - self.brightness, self.hue / 360.]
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
        let goal = self.targets();
        let before = [self.ax.x, self.ay.x, self.hx.x];
        // A press or a key away from a thumb: it glides there. A drag moves it at once (see `carry`).
        for (lane, to) in [&mut self.ax, &mut self.ay, &mut self.hx]
            .into_iter()
            .zip(goal)
        {
            go(lane, to, tu.settle, dt);
        }
        let now = [self.ax.x, self.ay.x, self.hx.x];
        // The slider's velocity filter: vel = vel·0.6 + inst·0.4 per 60 Hz frame, for any step.
        let keep = keep(dt);
        for i in 0..3 {
            let inst = (now[i] - before[i]) * self.travel[i] / dt;
            self.speed[i] = self.speed[i] * keep + inst * (1. - keep);
            if self.speed[i].abs() < 0.5 {
                self.speed[i] = 0.;
            }
        }
        let grow = |v: f32| 1. + (v.abs() / tu.stretch_speed).min(tu.stretch_max);
        go(&mut self.sx, grow(self.speed[0]), tu.stretch_spring, dt);
        go(&mut self.sy, grow(self.speed[1]), tu.stretch_spring, dt);
        go(&mut self.sh, grow(self.speed[2]), tu.stretch_spring, dt);
    }

    /// A drag moved the value from `was`: the thumbs go as far at once, whatever they still have to glide.
    fn carry(&mut self, was: [f32; 3]) {
        let (goal, dt) = (self.targets(), STEP as f32);
        for (i, lane) in [&mut self.ax, &mut self.ay, &mut self.hx]
            .into_iter()
            .enumerate()
        {
            let gone = goal[i] - was[i];
            self.speed[i] += gone * self.travel[i] / dt * (1. - keep(dt));
            lane.x = match rests(lane, was[i]) {
                true => goal[i],
                false => (lane.x + gone).clamp(0., 1.),
            };
        }
    }

    /// Whether anything still moves.
    pub fn moving(&self) -> bool {
        let goal = self.targets();
        !(rests(&self.ax, goal[0])
            && rests(&self.ay, goal[1])
            && rests(&self.hx, goal[2])
            && rests(&self.sx, 1.)
            && rests(&self.sy, 1.)
            && rests(&self.sh, 1.)
            && self.speed == [0.; 3])
    }

    /// Advances to `timed.t`, then applies its input. Every input retargets the springs from where they are.
    pub fn apply(&mut self, timed: Timed<ColourInput>) {
        self.advance_to(timed.t);
        match timed.input {
            ColourInput::Area(s, b) => {
                let (was, dragged) = (self.targets(), self.hold == Hold::Area);
                self.hold = Hold::Area;
                (self.saturation, self.brightness) = (s.clamp(0., 1.), b.clamp(0., 1.));
                if dragged {
                    self.carry(was);
                }
            }
            ColourInput::Hue(h) => {
                let (was, dragged) = (self.targets(), self.hold == Hold::Hue);
                self.hold = Hold::Hue;
                self.hue = (h.clamp(0., 1.) * 360.).min(359.99);
                if dragged {
                    self.carry(was);
                }
            }
            ColourInput::Release => self.hold = Hold::Free,
            ColourInput::Nudge(h, s, b) => {
                self.hue = (self.hue + h).rem_euclid(360.);
                self.saturation = (self.saturation + s).clamp(0., 1.);
                self.brightness = (self.brightness + b).clamp(0., 1.);
            }
        }
    }
}

/// The higher-contrast of black and white on `c`: the thumb's rim.
fn rim_of(c: Hsla) -> Hsla {
    crate::surface::best_on(gpui::white(), gpui::black(), c)
}

impl Subject for ColourModel {
    type Metrics = ColourMetrics;
    type Tuning = ColourTuning;
    type Input = ColourInput;
    const ROLE: AccessRole = AccessRole::Group;
    // The area's cursor follows the finger on both axes (the hue row's along one, inside the same pan).
    const TOUCH_DRAG: Option<gpui::TouchDragKind> = Some(gpui::TouchDragKind::Pan);

    fn text_scaled(metrics: ColourMetrics, k: f32) -> ColourMetrics {
        crate::text_scale::AtTextScale::at(metrics, k)
    }
    fn tokens(t: &PickerTokens) -> (ColourMetrics, ColourTuning) {
        (t.colour.metrics, t.colour.tuning)
    }
    fn time(&self) -> f64 {
        self.time
    }
    fn set_time(&mut self, t: f64) {
        self.time = t;
    }
    fn advance_to(&mut self, t: f64) {
        ColourModel::advance_to(self, t)
    }
    fn apply(&mut self, timed: Timed<ColourInput>) {
        ColourModel::apply(self, timed)
    }
    fn moving(&self) -> bool {
        ColourModel::moving(self)
    }
    fn held(&self) -> bool {
        self.hold != Hold::Free
    }
    fn set_tuning(&mut self, t: ColourTuning) {
        self.tuning = t;
    }
    fn released(mut self) -> Self {
        self.hold = Hold::Free;
        self
    }
    fn size(m: &ColourMetrics, _: f32) -> (f32, f32) {
        (m.area_w, m.height())
    }

    fn draws(&self, m: &ColourMetrics, f: &Frame) -> Vec<Draw> {
        let s = f.scale;
        let (ox, oy) = (
            dev(f32::from(f.origin.x) * s),
            dev(f32::from(f.origin.y) * s),
        );
        let (w, h) = (even(m.area_w * s), even(m.area_h * s));
        let (d, rim) = (even(m.thumb * s), dev(m.rim * s));
        let radius = dev(m.radius * s);
        // The box is sized once (owner rule, the Button): no colour changes it.
        let mut out = vec![Draw::new(
            "frame",
            rect(ox, oy, w, even(m.height() * s)),
            0.,
            Look::Bare,
        )];
        let pure = Hsb::pure_hue(self.hue);
        out.push(Draw::new(
            "area",
            rect(ox, oy, w, h),
            radius,
            Look::Fill(Colour::Raw(pure)),
        ));
        out.push(Draw::new(
            "area-light",
            rect(ox, oy, w, h),
            radius,
            Look::Gradient {
                angle: 90.,
                from: gpui::white(),
                to: Hsla {
                    a: 0.,
                    ..gpui::white()
                },
            },
        ));
        out.push(Draw::new(
            "area-dark",
            rect(ox, oy, w, h),
            radius,
            Look::Gradient {
                angle: 0.,
                from: gpui::black(),
                to: gpui::transparent_black(),
            },
        ));
        // The area thumb: its centre travels the area less one thumb; it stretches along the axes it moves on.
        let (tw, th) = (d, d);
        let (cx, cy) = (
            ox + dev(d / 2. + self.ax.x * (w - d)),
            oy + dev(d / 2. + self.ay.x * (h - d)),
        );
        let (sw, sh) = (even(tw * self.sx.x), even(th * self.sy.x));
        let colour = self.colour();
        let rim_colour = rim_of(colour);
        out.push(Draw::new(
            "area-thumb-rim",
            rect(
                cx - sw / 2. - rim,
                cy - sh / 2. - rim,
                sw + 2. * rim,
                sh + 2. * rim,
            ),
            (sw.min(sh) + 2. * rim) / 2.,
            Look::Fill(Colour::Raw(rim_colour)),
        ));
        out.push(Draw::new(
            "area-thumb",
            rect(cx - sw / 2., cy - sh / 2., sw, sh),
            sw.min(sh) / 2.,
            Look::Fill(Colour::Raw(colour)),
        ));
        // The hue bar: six two-stop gradients, one per 60 degrees, meeting on whole pixels.
        let row = even(m.row * s);
        let bar = even(m.bar * s);
        let row_top = oy + h + dev(m.gap * s);
        let bar_top = row_top + (row - bar) / 2.;
        let edges: Vec<f32> = (0..=6).map(|i| ox + dev(i as f32 * w / 6.)).collect();
        for i in 0..6 {
            out.push(Draw::new(
                "hue",
                rect(edges[i], bar_top, edges[i + 1] - edges[i], bar),
                0.,
                Look::Gradient {
                    angle: 90.,
                    from: Hsb::pure_hue(60. * i as f32),
                    to: Hsb::pure_hue(60. * (i + 1) as f32),
                },
            ));
        }
        // The caps: only the bar's outer corners round, so the six segments meet on square edges, no hairline.
        if let Some(first) = out.iter_mut().find(|d| d.part.name == "hue") {
            *first = first.clone().rounded(Round::Left);
            first.radius = bar / 2.;
        }
        if let Some(last) = out.iter_mut().rev().find(|d| d.part.name == "hue") {
            *last = last.clone().rounded(Round::Right);
            last.radius = bar / 2.;
        }
        let hue_colour = pure;
        let hw = even(d * self.sh.x);
        let hcx = ox + dev(d / 2. + self.hx.x * (w - d));
        let hcy = row_top + row / 2.;
        out.push(Draw::new(
            "hue-thumb-rim",
            rect(
                hcx - hw / 2. - rim,
                hcy - d / 2. - rim,
                hw + 2. * rim,
                d + 2. * rim,
            ),
            (hw.min(d) + 2. * rim) / 2.,
            Look::Fill(Colour::Raw(rim_of(hue_colour))),
        ));
        out.push(Draw::new(
            "hue-thumb",
            rect(hcx - hw / 2., hcy - d / 2., hw, d),
            hw.min(d) / 2.,
            Look::Fill(Colour::Raw(hue_colour)),
        ));
        // The picked colour and its hex.
        let sw_top = row_top + row + dev(m.gap * s);
        let side = even(m.swatch * s);
        out.push(Draw::new(
            "swatch",
            rect(ox, sw_top, side, side),
            radius,
            Look::Fill(Colour::Raw(colour)),
        ));
        let text_row = even(m.text_row * s);
        out.push(Draw::new(
            "hex",
            rect(
                ox + side + dev(m.gap * s),
                sw_top + (side - text_row) / 2.,
                w - side - dev(m.gap * s),
                text_row,
            ),
            0.,
            Look::Text {
                text: self.hex(),
                size: m.font,
                colour: Colour::Role(Role::Foreground),
                centred: false,
            },
        ));
        let ring = dev((m.base.u + m.rim) * s);
        out.push(
            Draw::new(
                "ring",
                rect(
                    cx - sw / 2. - ring,
                    cy - sh / 2. - ring,
                    sw + 2. * ring,
                    sh + 2. * ring,
                ),
                (sw.min(sh) + 2. * ring) / 2.,
                Look::Ring(Colour::Role(Role::Ring), dev(m.base.u * s)),
            )
            .when(f.ring),
        );
        out
    }

    fn pointer(&self, m: &ColourMetrics, _: &Frame, ptr: Ptr) -> Vec<ColourInput> {
        let (r, span_x, span_y) = (m.thumb / 2., m.area_w - m.thumb, m.area_h - m.thumb);
        let area = |x: f32, y: f32| {
            ColourInput::Area(
                ((x - r) / span_x).clamp(0., 1.),
                1. - ((y - r) / span_y).clamp(0., 1.),
            )
        };
        let hue = |x: f32| ColourInput::Hue(((x - r) / span_x).clamp(0., 1.));
        match (ptr, self.hold) {
            (Ptr::Down(x, y), _) if y < m.area_h => vec![area(x, y)],
            (Ptr::Down(x, y), _) if y < m.area_h + m.gap + m.row && y >= m.area_h + m.gap => {
                vec![hue(x)]
            }
            (Ptr::Down(..), _) => Vec::new(),
            (Ptr::Move(x, y), Hold::Area) => vec![area(x, y)],
            (Ptr::Move(x, _), Hold::Hue) => vec![hue(x)],
            (Ptr::Move(..), Hold::Free) => Vec::new(),
            (Ptr::Up, Hold::Free) => Vec::new(),
            (Ptr::Up, Hold::Area | Hold::Hue) => vec![ColourInput::Release],
        }
    }

    fn key(&self, key: &str, shift: bool) -> Option<ColourInput> {
        // Key → (hue °, saturation, brightness) nudge; shift is ten times as far. Add a key with a row.
        let k = if shift { 10. } else { 1. };
        let (h, s, b) = match key {
            "left" => (0., -0.01, 0.),
            "right" => (0., 0.01, 0.),
            "up" => (0., 0., 0.01),
            "down" => (0., 0., -0.01),
            "pageup" => (1., 0., 0.),
            "pagedown" => (-1., 0., 0.),
            _ => return None,
        };
        Some(ColourInput::Nudge(h * k, s * k, b * k))
    }

    fn resize(&self, _: &ColourMetrics, _: f32) -> Option<ColourInput> {
        None
    }

    fn fit(&mut self, m: &ColourMetrics) {
        self.travel = Self::travel_of(m);
    }

    fn rules(m: &ColourMetrics, t: &ColourTuning) -> Vec<Rule> {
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
        self.hex()
    }
}
