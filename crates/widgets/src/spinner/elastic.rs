// Ported from the owner's design: ultra.css `.ur-spin` and widgets.tsx `Spinner` (a ring with a 25% arc turning) and
// the owner's "morph icons on one skeleton (spinner → tick)". The arc's head, tail and turn are Flutter's
// `_CircularProgressIndicatorState` tweens (spinner.rs `circular_arc`), ported to this crate already.
// Changed ("calmer"): the arc becomes the tick by moving every point of one 48-point polyline from its place on the
// arc to its place on the tick, a critically damped spring, no bounce; the arc keeps turning while it morphs, so
// nothing stops or jumps; the colour follows a beat later (Overlap).

//! The generic spinner: an arc that turns, and becomes a tick when the work is done ([`SpinnerModel::set_done`]). The
//! morph is exposed for other widgets (a button's busy state): [`spinner_points`] and [`paint_spinner`].

use gpui::{
    App, Bounds, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Point, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, div, point,
    px,
};
use parallax_motion::touch_physics::{SpringState, spring_step};

use super::circular_arc;
use crate::ActiveTheme as _;
use crate::feedback::{
    Grid, Live, Measure, Motion, Part, Rule, Side, Timed, When, dev, dot, even, even_const,
    first_with_contrast, frame_of, keep_moving, mix, on_surface, polyline, rect, rule, spring_for,
    steps, tol_half,
};
use crate::icons::feedback::TICK;

/// The spinner's base numbers; every default in [`SpinnerMetrics`] and [`SpinnerTuning`] derives from these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpinnerBase {
    /// The shared grid (u, T, φ, √2, contrasts, durations).
    pub grid: Grid,
    /// Points on the polyline that is the arc and the tick.
    pub samples: u32,
    /// The morph's damping ratio (1: no bounce, Encouraged #13).
    pub morph_zeta: f32,
    /// The colour's lag behind the shape, s (Overlap: 70–120 ms staggers).
    pub lag_time: f32,
    /// One turn of the arc's path, ms (Flutter `_kIndeterminateCircularDuration`).
    pub path_ms: f64,
    /// Path cycles in one controller period (Flutter's 2222).
    pub path_count: f64,
}

impl SpinnerBase {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        grid: Grid::DEFAULT,
        samples: 48,
        morph_zeta: 1.,
        lag_time: 0.1,
        path_ms: 1333.,
        path_count: 2222.,
    };
}

impl Default for SpinnerBase {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Sizes, logical px; each default derives from [`SpinnerBase`] ([`SpinnerMetrics::derive`]), the formula and reason
/// of each is its row in [`geometry`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpinnerMetrics {
    /// The base numbers these were derived from.
    pub base: SpinnerBase,
    /// The square the arc turns in: even(T/φ) = 28.
    pub size: f32,
    /// Stroke weight: u = 2.
    pub stroke: f32,
    /// The tick's box as a fraction of the square: 1/2 (its width is that of the icon set's tick).
    pub tick_scale: f32,
}

impl SpinnerMetrics {
    /// Every size from `b`.
    pub const fn derive(b: SpinnerBase) -> Self {
        Self {
            base: b,
            size: even_const(b.grid.target / b.grid.phi),
            stroke: b.grid.u,
            tick_scale: 0.5,
        }
    }

    /// The owner's design, derived from [`SpinnerBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(SpinnerBase::DEFAULT);

    /// The arc's radius: (size − stroke) / 2, so the stroke's outer edge meets the square.
    pub fn radius(&self) -> f32 {
        (self.size - self.stroke) / 2.
    }
}

impl Default for SpinnerMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel; each default is derived ([`SpinnerTuning::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpinnerTuning {
    /// The shape's morph spring: (ω², 2ζω).
    pub morph: (f32, f32),
    /// The colour's follow spring, ζ = 1, ω = 2/lag.
    pub tint: (f32, f32),
}

impl SpinnerTuning {
    /// The feel from `m`.
    pub fn derive(m: &SpinnerMetrics) -> Self {
        let b = m.base;
        Self {
            morph: spring_for(b.morph_zeta, b.grid.medium),
            tint: spring_for(1., b.lag_time * 5.83 / 2.),
        }
    }

    /// The calmer feel, derived from [`SpinnerMetrics::DESIGN`].
    pub fn calm() -> Self {
        Self::derive(&SpinnerMetrics::DESIGN)
    }
}

impl Default for SpinnerTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The spinner's defaults in the theme (`theme.parts.elastic_spinner`); an instance's `.metrics(..)` / `.tuning(..)`
/// win over them.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticSpinnerTokens {
    /// Sizes.
    pub metrics: SpinnerMetrics,
    /// The feel.
    pub tuning: SpinnerTuning,
}

/// The spinner's geometry table: every size, position and timing, derived.
pub fn geometry(m: &SpinnerMetrics, t: &SpinnerTuning) -> Vec<Rule> {
    let b = &m.base;
    let g = &b.grid;
    tol_half(vec![
        rule(
            "base",
            "u (grid unit)",
            g.u,
            "u = 2",
            "Pixel grid: an even unit puts half of any multiple on a whole pixel at 1x.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "base",
            "target",
            g.target,
            "T = 44",
            "Fitts; Apple HIG 44 pt. The spinner is not a target (WCAG 2.5.8 exempts a non-interactive indicator), so it is smaller.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "ring",
            "square",
            m.size,
            "size = even(T / φ) = even(27.19)",
            "Golden ratio under the touch target, even so the centre is a whole pixel; the switch track's height: one control height.",
            When::Always,
            Measure::Width("ring"),
        ),
        rule(
            "ring",
            "square height",
            m.size,
            "height = width",
            "A square: the arc turns about its centre.",
            When::Always,
            Measure::Height("ring"),
        ),
        rule(
            "ring",
            "stroke",
            m.stroke,
            "stroke = u",
            "One grid unit: iOS's activity indicator is 2 pt; the tick keeps the same weight so the morph never thickens.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "ring",
            "arc radius",
            m.radius(),
            "r = (size − stroke) / 2",
            "The stroke's outer edge meets the square: concentric with it.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "glyph",
            "tick centred (across)",
            0.,
            "tick_cx − ring_cx = 0",
            "Optical centring: the tick's bounding box (not its corner) is centred in the square. Bounding box includes the caps.",
            When::RestAtMax,
            Measure::Distance(("ring", Side::CentreX), ("glyph", Side::CentreX)),
        ),
        rule(
            "glyph",
            "tick centred (down)",
            0.,
            "tick_cy − ring_cy = 0",
            "As across.",
            When::RestAtMax,
            Measure::Distance(("ring", Side::CentreY), ("glyph", Side::CentreY)),
        ),
        rule(
            "glyph",
            "tick box",
            m.tick_scale,
            "tick width = size / 2",
            "Half the square: legs at 45°, short leg 1/φ² of the width, so the box is 1/φ high — the golden tick the icon set uses.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "samples",
            b.samples as f32,
            "48 points",
            "One polyline is both the arc and the tick; point i travels from its place on the arc to its place on the tick (Morph icons on one skeleton).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "turn",
            (b.path_ms / 1000.) as f32,
            "1.333 s path, 2.222 s rotation",
            "Flutter's _kIndeterminateCircularDuration: the arc's head, tail and turn, as ported already; the arc keeps turning during the morph (nothing stops).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "morph ζ",
            b.morph_zeta,
            "ζ = 1",
            "Owner's Encouraged #13: no bounce on everyday UI.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "morph time",
            g.medium,
            "t = 0.3 s; ω = 5.83/t",
            "Material medium duration 300 ms, as the switch's knob.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "morph spring",
            t.morph.0,
            "k = ω²",
            "From ζ and time.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "morph damping",
            t.morph.1,
            "c = 2ζω",
            "From ζ and time.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "colour lag",
            b.lag_time,
            "2/ω = 0.1 s",
            "Overlap: the shape moves first, the colour (arc colour to done colour) follows a beat later; staggers 70–120 ms.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "colour follow",
            t.tint.0,
            "k = (2/lag)²",
            "From the colour lag.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "colour",
            "contrast",
            g.contrast,
            "arc: first of primary, foreground with ≥ 3:1 on the surface; tick: the success role, moved darker (light) or lighter (dark) in its own hue until ≥ 3:1 on the surface",
            "WCAG 1.4.11 non-text contrast 3:1. Solid roles only (Avoid #7); disabled uses the muted role.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "morph, never teleport",
            0.,
            "done is a spring target; Done(false) retargets back",
            "A state change reshapes from what is on screen; reduced motion may jump.",
            When::Spec,
            Measure::None,
        ),
    ])
}

/// Whether `rule` holds for `model` now.
pub fn applies(rule: &Rule, model: &SpinnerModel) -> bool {
    let rest = !model.moving();
    match rule.when {
        When::Always => true,
        When::Rest => rest,
        When::RestAtMin => rest && !model.done,
        When::RestAtMax => rest && model.done,
        When::Shown | When::Spec => false,
    }
}

/// One input to the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpinnerInput {
    /// The work is done (the arc becomes the tick) or busy again (the tick becomes the arc).
    Done(bool),
}

/// The spinner's motion: the shape and colour springs, advanced in fixed steps. The arc itself is a function of the
/// clock time (the turn needs no state).
#[derive(Clone, Debug, PartialEq)]
pub struct SpinnerModel {
    /// The feel.
    pub tuning: SpinnerTuning,
    /// The clock time reached, seconds.
    pub time: f64,
    /// Whether the work is done (the tick is the target).
    pub done: bool,
    /// The shape: 0 the arc, 1 the tick.
    pub morph: SpringState,
    /// The colour: 0 the arc's, 1 the tick's.
    pub tint: SpringState,
}

impl SpinnerModel {
    /// Turning at time `t`.
    pub fn new(t: f64) -> Self {
        Self::at(false, t)
    }

    /// At rest in `done` or busy at time `t`.
    pub fn at(done: bool, t: f64) -> Self {
        let at = f32::from(u8::from(done));
        Self {
            tuning: SpinnerTuning::calm(),
            time: t,
            done,
            morph: SpringState { x: at, v: 0. },
            tint: SpringState { x: at, v: 0. },
        }
    }

    /// Sets the target (call after [`Motion::advance_to`] to the same time).
    pub fn set_done(&mut self, done: bool) {
        self.done = done;
    }

    /// The shape's place, 0 the arc to 1 the tick.
    pub fn shape(&self) -> f32 {
        self.morph.x.clamp(0., 1.)
    }

    /// The colour's place, 0 to 1.
    pub fn colour(&self) -> f32 {
        self.tint.x.clamp(0., 1.)
    }

    /// The arc's (start, sweep) in radians at the model's time (Flutter's tweens).
    pub fn arc(&self, base: &SpinnerBase) -> (f32, f32) {
        let period = base.path_ms * base.path_count;
        circular_arc(((self.time * 1000.) % period / period) as f32)
    }
}

impl Motion for SpinnerModel {
    type Input = SpinnerInput;

    fn time(&self) -> f64 {
        self.time
    }

    fn set_time(&mut self, t: f64) {
        self.time = t;
    }

    fn advance_to(&mut self, t: f64) {
        let (done, tuning) = (f32::from(u8::from(self.done)), self.tuning);
        let (mut time, mut morph, mut tint) = (self.time, self.morph, self.tint);
        steps(&mut time, t, |dt| {
            spring_step(&mut morph, done, tuning.morph.0, tuning.morph.1, dt);
            spring_step(&mut tint, done, tuning.tint.0, tuning.tint.1, dt);
        });
        (self.time, self.morph, self.tint) = (time, morph, tint);
    }

    fn apply(&mut self, timed: Timed<SpinnerInput>) {
        self.advance_to(timed.t);
        match timed.input {
            SpinnerInput::Done(done) => self.set_done(done),
        }
    }

    fn moving(&self) -> bool {
        !(self.done
            && self.morph.x == 1.
            && self.morph.v == 0.
            && self.tint.x == 1.
            && self.tint.v == 0.)
    }
}

/// What [`spinner_parts`] needs besides the model.
#[derive(Clone, Copy)]
pub struct Frame {
    /// The square's top-left, logical px.
    pub origin: Point<gpui::Pixels>,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Sizes.
    pub metrics: SpinnerMetrics,
}

/// The polyline (device px) the spinner is now: every point between its place on the arc and on the tick. `centre`
/// is the square's centre and `side` its side, device px.
pub fn spinner_points(
    model: &SpinnerModel,
    m: &SpinnerMetrics,
    centre: Point<f32>,
    side: f32,
    s: f32,
) -> Vec<Point<f32>> {
    let n = m.base.samples as usize;
    let (start, sweep) = model.arc(&m.base);
    let r = side / 2. - dev(m.stroke * s) / 2.;
    // The tick's points by arc length, so point i keeps its order along it.
    let tick: Vec<Point<f32>> = TICK
        .iter()
        .map(|&(x, y)| {
            point(
                centre.x + (x - 0.5) * side * m.tick_scale * 2.,
                centre.y + (y - 0.5) * side * m.tick_scale * 2.,
            )
        })
        .collect();
    let legs = [dist(tick[0], tick[1]), dist(tick[1], tick[2])];
    let total = legs[0] + legs[1];
    let e = model.shape();
    (0..=n)
        .map(|i| {
            let f = i as f32 / n as f32;
            let a = start + sweep * f;
            let arc = point(centre.x + r * a.cos(), centre.y + r * a.sin());
            let along = f * total;
            let t = if along <= legs[0] {
                lerp(tick[0], tick[1], along / legs[0])
            } else {
                lerp(tick[1], tick[2], (along - legs[0]) / legs[1])
            };
            lerp(arc, t, e)
        })
        .collect()
}

fn dist(a: Point<f32>, b: Point<f32>) -> f32 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt()
}

fn lerp(a: Point<f32>, b: Point<f32>, t: f32) -> Point<f32> {
    point(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

/// The spinner's parts, device px: the square and the box of the drawn stroke (caps included).
pub fn spinner_parts(model: &SpinnerModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let m = frame.metrics;
    let (ox, oy) = (
        dev(f32::from(frame.origin.x) * s),
        dev(f32::from(frame.origin.y) * s),
    );
    let side = even(m.size * s);
    let centre = point(ox + side / 2., oy + side / 2.);
    let pts = spinner_points(model, &m, centre, side, s);
    let w = dev(m.stroke * s) / 2.;
    let (mut lo, mut hi) = (pts[0], pts[0]);
    for p in &pts {
        (lo.x, lo.y, hi.x, hi.y) = (lo.x.min(p.x), lo.y.min(p.y), hi.x.max(p.x), hi.y.max(p.y));
    }
    vec![
        Part {
            name: "ring",
            bounds: rect(ox, oy, side, side),
            opacity: 1.,
        },
        Part {
            name: "glyph",
            bounds: rect(
                lo.x - w,
                lo.y - w,
                hi.x - lo.x + 2. * w,
                hi.y - lo.y + 2. * w,
            ),
            opacity: 1.,
        },
    ]
}

/// The spinner's colours, from the theme's roles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paints {
    /// The arc.
    pub arc: Hsla,
    /// The tick.
    pub tick: Hsla,
}

impl Paints {
    /// From the theme, enabled or disabled.
    pub fn of(cx: &App, disabled: bool, min_contrast: f32) -> Self {
        let c = cx.theme().colors;
        let ok = cx.theme().feedback.status.success.fill;
        match disabled {
            false => Self {
                arc: first_with_contrast(&[c.primary, c.foreground], c.surface, min_contrast),
                tick: on_surface(ok, c.surface, min_contrast),
            },
            true => Self {
                arc: c.muted_foreground,
                tick: c.muted_foreground,
            },
        }
    }
}

/// Paints the spinner at `centre` (device px), `side` device px square: the stroke in the colour between the arc's
/// and the tick's. Other widgets (a button's busy state) call this.
pub fn paint_spinner(
    window: &mut Window,
    model: &SpinnerModel,
    m: &SpinnerMetrics,
    centre: Point<f32>,
    side: f32,
    s: f32,
    paints: &Paints,
) {
    let pts = spinner_points(model, m, centre, side, s);
    let colour = mix(paints.arc, paints.tick, model.colour());
    let w = dev(m.stroke * s);
    polyline(window, &pts, s, w, colour);
    if pts.len() > 1 {
        // Round caps are drawn by the stroke; a zero-length arc still shows its dot.
        let d = dist(pts[0], pts[pts.len() - 1]);
        if d < 0.01 {
            dot(window, pts[0], w / 2., s, colour);
        }
    }
}

/// The parts hook: called each paint with the drawn parts (debug harnesses).
type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The generic spinner element.
#[derive(IntoElement)]
pub struct ElasticSpinner {
    state: gpui::Entity<Live<SpinnerModel>>,
    label: SharedString,
    metrics: Option<SpinnerMetrics>,
    tuning: Option<SpinnerTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticSpinner {
    /// A spinner over `state`, labelled "Loading".
    pub fn new(state: &gpui::Entity<Live<SpinnerModel>>) -> Self {
        Self {
            state: state.clone(),
            label: "Loading".into(),
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: SpinnerMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: SpinnerTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// The accessible label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Debug hook: `hook` gets every drawn part each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticSpinner {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.elastic_spinner;
        let metrics = self.metrics.unwrap_or(tokens.metrics);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, _| s.model.tuning = tuning);
        let on_parts = self.on_parts;
        div()
            .id(("elastic-spinner", state.entity_id()))
            .role(Role::ProgressIndicator)
            .aria_label(self.label)
            .size(px(metrics.size))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds: Bounds<gpui::Pixels>, _, window, cx| {
                        let s = window.scale_factor();
                        let (model, disabled) = frame_of(&state, cx);
                        let paints = Paints::of(cx, disabled, metrics.base.grid.contrast);
                        let frame = Frame {
                            origin: bounds.origin,
                            scale: s,
                            metrics,
                        };
                        let parts = spinner_parts(&model, &frame);
                        let ring = parts[0].bounds;
                        let centre = point(
                            ring.origin.x + ring.size.width / 2.,
                            ring.origin.y + ring.size.height / 2.,
                        );
                        paint_spinner(
                            window,
                            &model,
                            &metrics,
                            centre,
                            ring.size.width,
                            s,
                            &paints,
                        );
                        if let Some(hook) = &on_parts {
                            hook(&parts, window, cx);
                        }
                        keep_moving(&model, state.read(cx).clock, window);
                    },
                )
                .size_full(),
            )
    }
}
