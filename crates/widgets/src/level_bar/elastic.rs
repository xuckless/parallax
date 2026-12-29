// Behaviour from GTK's public `GtkLevelBar` documentation (as level_bar.rs): offsets low 0.25, high 0.75, full 1.0, the
// offset whose interval tops the value names the fill's colour, continuous and discrete (one block per unit).
// Written for Parallax to the owner's baseline. Changed from level_bar.rs: the fill glides and its colour morphs
// between levels (a spring on the level's index, a beat behind the fill: Overlap), instead of switching.

//! The generic level bar: a value in a range as a fill or as blocks, coloured by the level it falls under.

use gpui::{
    App, Bounds, Entity, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Point,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas,
    div, px,
};
use parallax_motion::touch_physics::{SpringState, spring_step};

use super::DEFAULT_OFFSETS;
use crate::ActiveTheme as _;
use crate::feedback::{
    Grid, Live, Measure, Motion, Part, Rule, Side, Timed, When, dev, even, even_const, fill_box,
    frame_of, keep_moving, mix, on_surface, rect, rule, spring_for, steps, tol_half,
};
use crate::progress::elastic::Paints as ProgressPaints;

/// Most blocks drawn (names of their parts); a wider range is drawn continuous.
pub const BLOCK_NAMES: [&str; 16] = [
    "block0", "block1", "block2", "block3", "block4", "block5", "block6", "block7", "block8",
    "block9", "block10", "block11", "block12", "block13", "block14", "block15",
];

/// The base numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LevelBase {
    /// The shared grid.
    pub grid: Grid,
    /// The glide's damping ratio.
    pub glide_zeta: f32,
    /// The colour's lag behind the fill, s (Overlap).
    pub lag_time: f32,
}

impl LevelBase {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        grid: Grid::DEFAULT,
        glide_zeta: 1.,
        lag_time: 0.1,
    };
}

impl Default for LevelBase {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Sizes, logical px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LevelMetrics {
    /// The base numbers.
    pub base: LevelBase,
    /// The bar's thickness: even(2u·φ) = 6.
    pub thickness: f32,
    /// The gap between blocks: u = 2.
    pub gap: f32,
    /// A block's corner radius: u = 2.
    pub block_radius: f32,
}

impl LevelMetrics {
    /// Every size from `b`.
    pub const fn derive(b: LevelBase) -> Self {
        Self {
            base: b,
            thickness: even_const(2. * b.grid.u * b.grid.phi),
            gap: b.grid.u,
            block_radius: b.grid.u,
        }
    }

    /// The owner's design.
    pub const DESIGN: Self = Self::derive(LevelBase::DEFAULT);
}

impl Default for LevelMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LevelTuning {
    /// The fill's glide: (ω², 2ζω).
    pub glide: (f32, f32),
    /// The colour's follow spring, ζ = 1, ω = 2/lag.
    pub tint: (f32, f32),
}

impl LevelTuning {
    /// The feel from `m`.
    pub fn derive(m: &LevelMetrics) -> Self {
        let b = m.base;
        Self {
            glide: spring_for(b.glide_zeta, b.grid.medium),
            tint: spring_for(1., b.lag_time * 5.83 / 2.),
        }
    }

    /// The calmer feel.
    pub fn calm() -> Self {
        Self::derive(&LevelMetrics::DESIGN)
    }
}

impl Default for LevelTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The theme's defaults (`theme.parts.elastic_level_bar`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticLevelBarTokens {
    /// Sizes.
    pub metrics: LevelMetrics,
    /// The feel.
    pub tuning: LevelTuning,
}

/// The geometry table (`blocks` > 0 draws that many blocks).
pub fn geometry(m: &LevelMetrics, t: &LevelTuning, blocks: usize) -> Vec<Rule> {
    let g = &m.base.grid;
    let mut rows = vec![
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
            "trough",
            "thickness",
            m.thickness,
            "even(2u · φ) = even(6.47)",
            "A meter reads heavier than a progress bar (4): the golden ratio over it, even so it centres on a whole pixel.",
            When::Always,
            Measure::Height("trough"),
        ),
    ];
    if blocks == 0 {
        rows.extend([
            rule(
                "trough",
                "trough radius",
                m.thickness / 2.,
                "r = h / 2",
                "A real capsule (owner's Avoid #1 allows it); no border (Avoid #8).",
                When::Always,
                Measure::Radius("trough"),
            ),
            rule(
                "fill",
                "fill height",
                m.thickness,
                "fill_h = trough_h",
                "Flush, concentric with the trough.",
                When::Always,
                Measure::Height("fill"),
            ),
            rule(
                "fill",
                "fill at the start",
                0.,
                "fill_left − trough_left = 0",
                "Grows from the start edge.",
                When::Always,
                Measure::Distance(("trough", Side::Left), ("fill", Side::Left)),
            ),
        ]);
    } else {
        rows.extend([
            rule("block", "gap", m.gap, "gap = u", "One grid unit between blocks, equal for every pair (the group is centred, the remainder split at its ends).", When::Always, Measure::Distance(("block0", Side::Right), ("block1", Side::Left))),
            rule("block", "gap (2)", m.gap, "gap = u", "As the first pair.", When::Always, Measure::Distance(("block1", Side::Right), ("block2", Side::Left))),
            rule("block", "block height", m.thickness, "h = thickness", "Same as the continuous bar.", When::Always, Measure::Height("block0")),
            rule("block", "block radius", m.block_radius, "r = u", "Small and equal: blocks are not capsules (Avoid #1).", When::Spec, Measure::None),
        ]);
    }
    rows.extend([
        rule("motion", "glide", g.medium, "ζ = 1, t = 0.3 s", "Material medium duration, critically damped (no bounce, #13): the value never jumps.", When::Spec, Measure::None),
        rule("motion", "glide spring", t.glide.0, "k = ω²", "From ζ and time.", When::Spec, Measure::None),
        rule("motion", "colour lag", m.base.lag_time, "2/ω = 0.1 s", "Overlap: the fill moves first, its colour follows a beat later; 70–120 ms.", When::Spec, Measure::None),
        rule("motion", "colour follow", t.tint.0, "k = (2/lag)²", "From the colour lag.", When::Spec, Measure::None),
        rule("colour", "levels", 3., "GTK offsets: low 0.25 warning, high 0.75 accent, full 1.0 success", "The offset whose interval tops the value names the colour; the colour is a solid role (Avoid #7). Each fill keeps ≥ 3:1 on the surface (WCAG 1.4.11) by moving in its own hue, never by turning grey.", When::Spec, Measure::None),
    ]);
    tol_half(rows)
}

/// Whether `rule` holds now.
pub fn applies(rule: &Rule, model: &LevelModel) -> bool {
    let rest = !model.moving();
    match rule.when {
        When::Always => true,
        When::Rest => rest,
        When::RestAtMin => rest && model.target <= 0.,
        When::RestAtMax => rest && model.target >= 1.,
        When::Shown | When::Spec => false,
    }
}

/// The level (index into [`DEFAULT_OFFSETS`]) a fraction falls under: the first whose top is not below it.
pub fn level_index(at: f32) -> usize {
    DEFAULT_OFFSETS
        .iter()
        .position(|(top, _)| at <= *top)
        .unwrap_or(DEFAULT_OFFSETS.len() - 1)
}

/// One input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LevelInput {
    /// A new value, a fraction 0..=1.
    Set(f32),
}

/// The level bar's motion.
#[derive(Clone, Debug, PartialEq)]
pub struct LevelModel {
    /// The feel.
    pub tuning: LevelTuning,
    /// The clock time reached.
    pub time: f64,
    /// The value, 0..=1.
    pub target: f32,
    /// The shown fraction.
    pub shown: SpringState,
    /// The colour's place along the levels (an index, fractional while it morphs).
    pub tint: SpringState,
}

impl LevelModel {
    /// At rest showing `value` at time `t`.
    pub fn new(value: f32, t: f64) -> Self {
        let value = value.clamp(0., 1.);
        Self {
            tuning: LevelTuning::calm(),
            time: t,
            target: value,
            shown: SpringState { x: value, v: 0. },
            tint: SpringState {
                x: level_index(value) as f32,
                v: 0.,
            },
        }
    }

    /// The shown fraction.
    pub fn fraction(&self) -> f32 {
        self.shown.x.clamp(0., 1.)
    }
}

impl Motion for LevelModel {
    type Input = LevelInput;

    fn time(&self) -> f64 {
        self.time
    }

    fn set_time(&mut self, t: f64) {
        self.time = t;
    }

    fn advance_to(&mut self, t: f64) {
        let (target, tuning) = (self.target, self.tuning);
        let level = level_index(target) as f32;
        let (mut time, mut shown, mut tint) = (self.time, self.shown, self.tint);
        steps(&mut time, t, |dt| {
            spring_step(&mut shown, target, tuning.glide.0, tuning.glide.1, dt);
            spring_step(&mut tint, level, tuning.tint.0, tuning.tint.1, dt);
        });
        (self.time, self.shown, self.tint) = (time, shown, tint);
    }

    fn apply(&mut self, timed: Timed<LevelInput>) {
        self.advance_to(timed.t);
        match timed.input {
            LevelInput::Set(v) => self.target = v.clamp(0., 1.),
        }
    }

    fn moving(&self) -> bool {
        let level = level_index(self.target) as f32;
        !(self.shown.v == 0.
            && self.shown.x == self.target
            && self.tint.v == 0.
            && self.tint.x == level)
    }
}

/// What [`level_parts`] needs besides the model.
#[derive(Clone, Copy)]
pub struct Frame {
    /// The top-left, logical px.
    pub origin: Point<gpui::Pixels>,
    /// Length, logical px.
    pub width: f32,
    /// Blocks (0: continuous; at most 16).
    pub blocks: usize,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Sizes.
    pub metrics: LevelMetrics,
}

/// The parts, device px. Blocks all have one whole-pixel width and equal gaps; the group is centred in the trough.
pub fn level_parts(model: &LevelModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let m = frame.metrics;
    let (ox, oy) = (
        dev(f32::from(frame.origin.x) * s),
        dev(f32::from(frame.origin.y) * s),
    );
    let (w, h) = (dev(frame.width * s), even(m.thickness * s));
    let mut parts = vec![Part {
        name: "trough",
        bounds: rect(ox, oy, w, h),
        opacity: 1.,
    }];
    let n = frame.blocks.min(BLOCK_NAMES.len());
    if n == 0 {
        parts.push(Part {
            name: "fill",
            bounds: rect(ox, oy, dev(model.fraction() * w), h),
            opacity: 1.,
        });
    } else {
        let gap = dev(m.gap * s);
        let bw = ((w - (n as f32 - 1.) * gap) / n as f32).floor();
        let left = ox + ((w - (n as f32 * bw + (n as f32 - 1.) * gap)) / 2.).floor();
        for (i, name) in BLOCK_NAMES.iter().take(n).enumerate() {
            parts.push(Part {
                name,
                bounds: rect(left + i as f32 * (bw + gap), oy, bw, h),
                opacity: 1.,
            });
        }
    }
    parts
}

/// The fill's colour for `tint` (an index between levels), from the theme.
pub fn level_colour(cx: &App, tint: f32, min_contrast: f32) -> Hsla {
    let c = cx.theme().colors;
    let status = cx.theme().feedback.status;
    let of = |i: usize| {
        let fill = match DEFAULT_OFFSETS[i.min(DEFAULT_OFFSETS.len() - 1)] {
            (_, Some(s)) => status.of(s).fill,
            (_, None) => c.primary,
        };
        // The role's own hue, moved darker (light) or lighter (dark) until it has 3:1 on the surface: a yellow warning
        // stays yellow-family, it does not turn into the foreground.
        on_surface(fill, c.surface, min_contrast)
    };
    let (lo, f) = (tint.floor().max(0.) as usize, tint.fract());
    mix(of(lo), of(lo + 1), f)
}

type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The generic level bar element.
#[derive(IntoElement)]
pub struct ElasticLevelBar {
    state: Entity<Live<LevelModel>>,
    width: f32,
    blocks: usize,
    label: SharedString,
    metrics: Option<LevelMetrics>,
    tuning: Option<LevelTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticLevelBar {
    /// A continuous bar `width` px long over `state`.
    pub fn new(state: &Entity<Live<LevelModel>>, width: f32) -> Self {
        Self {
            state: state.clone(),
            width,
            blocks: 0,
            label: "Level".into(),
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// Draws `n` blocks (at most 16) instead of one fill.
    pub fn blocks(mut self, n: usize) -> Self {
        self.blocks = n;
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: LevelMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: LevelTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// The accessible label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Debug hook: every drawn part each paint.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticLevelBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.elastic_level_bar;
        let metrics = self.metrics.unwrap_or(tokens.metrics);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, _| s.model.tuning = tuning);
        let (width, blocks, on_parts) = (self.width, self.blocks, self.on_parts);
        let target = f64::from(state.read(cx).model.target);
        div()
            .id(("elastic-level-bar", state.entity_id()))
            .role(Role::Meter)
            .aria_label(self.label)
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(1.)
            .aria_numeric_value(target)
            .w(px(width))
            .h(px(metrics.thickness))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds: Bounds<gpui::Pixels>, _, window, cx| {
                        let s = window.scale_factor();
                        let (model, disabled) = frame_of(&state, cx);
                        let grid = metrics.base.grid;
                        let paints = ProgressPaints::of(cx, disabled, grid.contrast);
                        let colour = if disabled {
                            paints.fill
                        } else {
                            level_colour(
                                cx,
                                model.tint.x.clamp(0., (DEFAULT_OFFSETS.len() - 1) as f32),
                                grid.contrast,
                            )
                        };
                        let frame = Frame {
                            origin: bounds.origin,
                            width,
                            blocks,
                            scale: s,
                            metrics,
                        };
                        let parts = level_parts(&model, &frame);
                        let trough = parts[0].bounds;
                        if blocks == 0 {
                            fill_box(
                                window,
                                &cx.theme().radius,
                                &trough,
                                s,
                                trough.size.height / 2.,
                                paints.track,
                            );
                            let fill = parts[1].bounds;
                            if fill.size.width > 0. {
                                fill_box(
                                    window,
                                    &cx.theme().radius,
                                    &fill,
                                    s,
                                    fill.size.width.min(fill.size.height) / 2.,
                                    colour,
                                );
                            }
                        } else {
                            let n = (parts.len() - 1) as f32;
                            for (i, part) in parts.iter().skip(1).enumerate() {
                                let lit = (model.fraction() * n - i as f32).clamp(0., 1.);
                                let r = dev(metrics.block_radius * s);
                                fill_box(
                                    window,
                                    &cx.theme().radius,
                                    &part.bounds,
                                    s,
                                    r,
                                    mix(paints.track, colour, lit),
                                );
                            }
                        }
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
