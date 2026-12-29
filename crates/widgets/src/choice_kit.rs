//! What the choice widgets (checkbox, radio, segmented control, button group, split button, spin button) share, so
//! each stays a model, a geometry table and a drawing table: the base numbers, the [`Motion`] trait over their
//! deterministic models, one state entity ([`ChoiceState`]) for the clock, journal, focus and disabled flag, and the
//! few drawing and pointer helpers every one of them calls. The template is [`crate::switch::elastic`].

use gpui::{
    App, Bounds, Context, Corners, Entity, EventEmitter, FocusHandle, Hitbox, HitboxBehavior, Hsla,
    LineCap, LineJoin, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder,
    PathStyle, Pixels, Point, SharedString, StrokeOptions, TextRun, Window, point, px, size,
};

use crate::overlays::{Curve, OverlayBase, Tween};
use crate::radio::elastic::MAX;
use crate::slider::elastic::{Clock, Rule, STEP, Timed, When};
use crate::switch::elastic::mix;
use crate::theme_tokens::{ColorTokens, RadiusTokens};

/// The base numbers of every choice widget. Each widget's metrics and tuning derive from these; change one and call
/// the widget's `derive`, and every size and time hanging off it follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChoiceBase {
    /// Grid unit, px: even, so half of any multiple lands on a whole pixel at 1x (shared with the switch).
    pub u: f32,
    /// Minimum touch target, px (Fitts; Apple HIG 44 pt, WCAG 2.5.8 24 px minimum).
    pub target: f32,
    /// The golden ratio.
    pub phi: f32,
    /// Line-height ratio for labels (√2, inside the 1.3–1.5 UI band).
    pub line: f32,
    /// Label font size, px (the owner's 14 px).
    pub font: f32,
    /// Damping ratio of every move between states (1: no bounce, owner's Encouraged #13).
    pub settle_zeta: f32,
    /// Settling time of a move, s (Material medium 300 ms).
    pub settle_time: f32,
    /// Exit time over entrance time (owner's Encouraged #1: exits about 20% faster).
    pub exit: f32,
    /// A detail's lag behind its body, s (Overlap: the owner's 70–120 ms staggers).
    pub detail_lag_time: f32,
    /// Press feedback settling time, s (Material short 100 ms).
    pub press_time: f32,
    /// Scale of a mark while pressed (owner's Encouraged #4).
    pub press_scale: f32,
    /// Most a moving indicator stretches with speed (owner's Encouraged #5).
    pub stretch_max: f32,
    /// Auto-repeat delay while a stepper is held, s (React Aria `useSpinButton`: 400 ms).
    pub repeat_delay: f32,
    /// Auto-repeat interval while a stepper is held, s (React Aria `useSpinButton`: 60 ms).
    pub repeat_every: f32,
    /// Least contrast for the state's parts (WCAG 1.4.11 non-text contrast 3:1).
    pub contrast: f32,
}

impl ChoiceBase {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        u: 2.,
        target: 44.,
        phi: std::f32::consts::GOLDEN_RATIO,
        line: std::f32::consts::SQRT_2,
        font: 14.,
        settle_zeta: 1.,
        settle_time: 0.3,
        exit: 0.8,
        detail_lag_time: 0.1,
        press_time: 0.1,
        press_scale: 0.97,
        stretch_max: 0.12,
        repeat_delay: 0.4,
        repeat_every: 0.06,
        contrast: 3.,
    };
}

impl Default for ChoiceBase {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// `rows!{ part, name, value, formula, reason, When, measure; … }`: a geometry table, one row per line. Braces keep
/// rustfmt from spreading each row over ten lines.
macro_rules! rows {
    ($($part:literal, $name:literal, $value:expr, $formula:literal, $reason:literal, $when:ident, $measure:expr;)*) => {
        vec![$($crate::slider::elastic::rule(
            $part, $name, $value, $formula, $reason, $crate::slider::elastic::When::$when, $measure,
        ).tol($crate::choice_kit::TOL)),*]
    };
}
pub(crate) use rows;

/// How far a measured row may be from its value before the report goes red: half a pixel (the owner's rule for the
/// passed Button; whole-pixel rows and text positions alike).
pub const TOL: f32 = 0.5;

/// A choice widget's motion: springs advanced in fixed steps up to a clock time, driven by timed inputs. Clone it to
/// replay from a point. The harness records the inputs and replays them through these methods.
pub trait Motion: Clone + PartialEq + std::fmt::Debug + 'static {
    /// One input.
    type Input: Copy + PartialEq + std::fmt::Debug + 'static;
    /// What the widget holds (emitted when it changes).
    type Value: Copy + PartialEq + std::fmt::Debug + 'static;
    /// Feel.
    type Tuning: Copy + std::fmt::Debug;
    /// The held value.
    fn value(&self) -> Self::Value;
    /// The clock time reached, s.
    fn time(&self) -> f64;
    /// Sets the clock time reached.
    fn set_time(&mut self, t: f64);
    /// One fixed step of `dt` seconds.
    fn step(&mut self, dt: f32);
    /// Applies `timed` (its time is already reached).
    fn apply_now(&mut self, input: Self::Input);
    /// Whether anything still moves.
    fn moving(&self) -> bool;
    /// Whether a pointer is down (the element then listens for moves and the release).
    fn held(&self) -> bool;
    /// The same model with no pointer down.
    fn released(self) -> Self;
    /// Replaces the feel.
    fn set_tuning(&mut self, tuning: Self::Tuning);
    /// Key → input; the table lives with the widget.
    fn key(&self, key: &str) -> Option<Self::Input>;
    /// Whether the value rests at its minimum (Some(false)), maximum (Some(true)) or neither (None), for rows that
    /// hold only there.
    fn end(&self) -> Option<bool>;
    /// The input that drops a held pointer without acting (None: the model never holds). A disabled widget still
    /// takes it, so a pointer held when the app disables the widget does not stay held for ever.
    const LET_GO: Option<Self::Input> = None;
    /// Whether `input` is a layout fact that still applies while disabled.
    fn passes_disabled(_input: &Self::Input) -> bool {
        false
    }

    /// Steps the springs up to `t` (whole steps; the rest waits for the next call).
    fn advance_to(&mut self, t: f64) {
        while self.time() + STEP <= t + 1e-9 {
            self.step(STEP as f32);
            self.set_time(self.time() + STEP);
        }
    }

    /// Advances to `timed.t`, then applies its input.
    fn apply(&mut self, timed: Timed<Self::Input>) {
        self.advance_to(timed.t);
        self.apply_now(timed.input);
    }

    /// Whether `rule` holds now.
    fn applies(&self, rule: &Rule) -> bool {
        let rest = !self.moving();
        match rule.when {
            When::Always => true,
            When::Rest => rest,
            When::RestAtMin => rest && self.end() == Some(false),
            When::RestAtMax => rest && self.end() == Some(true),
            When::Shown | When::Spec => false,
        }
    }
}

/// The value changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Changed<V>(pub V);

/// A choice widget's state: the motion model, its clock, journal, focus and whether it is disabled.
pub struct ChoiceState<M: Motion> {
    /// The motion.
    pub model: M,
    /// Where time comes from.
    pub clock: Clock,
    /// Every input since recording began, when recording.
    pub journal: Option<Vec<Timed<M::Input>>>,
    /// Disabled: no input, muted colours.
    pub disabled: bool,
    pub(crate) focus: FocusHandle,
    /// How far each button's hover fill is in, 0 to 1.
    over: [Tween; MAX],
}

impl<M: Motion> EventEmitter<Changed<M::Value>> for ChoiceState<M> {}

impl<M: Motion> ChoiceState<M> {
    /// On the live clock; `make` builds the model at the clock's time.
    pub fn new(make: impl FnOnce(f64) -> M, cx: &mut Context<Self>) -> Self {
        let clock = Clock::live(cx);
        Self {
            model: make(clock.now(cx)),
            clock,
            journal: None,
            disabled: false,
            focus: cx.focus_handle(),
            over: [Tween::rest(0.); MAX],
        }
    }

    /// The pointer is over button `over`, or over none.
    fn hover(&mut self, over: Option<usize>, cx: &mut Context<Self>) {
        let now = self.clock.now(cx);
        let over = over.filter(|_| !self.disabled);
        let was = self.over;
        for (i, tween) in self.over.iter_mut().enumerate() {
            let to = f32::from(u8::from(over == Some(i)));
            tween.go(now, to, 0., OverlayBase::DEFAULT.fade, Curve::Ease);
        }
        if self.over != was {
            cx.notify();
        }
    }

    /// How far each button's hover fill is in now, and whether one is still on its way.
    pub(crate) fn hovers(&self, cx: &App) -> ([f32; MAX], bool) {
        let now = self.clock.now(cx);
        (
            self.over.map(|tween| tween.at(now)),
            self.over.iter().any(|tween| !tween.done(now)),
        )
    }

    /// The value.
    pub fn value(&self) -> M::Value {
        self.model.value()
    }

    /// Applies `input` now: records it, advances the model, emits a change.
    pub fn input(&mut self, input: M::Input, cx: &mut Context<Self>) {
        let input = if !self.disabled || M::passes_disabled(&input) {
            input
        } else {
            match M::LET_GO.filter(|_| self.model.held()) {
                Some(let_go) => let_go,
                None => return,
            }
        };
        let timed = Timed {
            t: self.clock.now(cx),
            input,
        };
        if let Some(journal) = &mut self.journal {
            journal.push(timed);
        }
        let was = self.model.value();
        self.model.apply(timed);
        if self.model.value() != was {
            cx.emit(Changed(self.model.value()));
        }
        cx.notify();
    }

    /// Handles a key; true when it was the widget's.
    pub fn key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let input = self.model.key(key);
        if let Some(input) = input {
            self.input(input, cx);
        }
        input.is_some()
    }

    /// Brings the model to the clock and gives it the feel; call once per paint. A change the clock itself made
    /// (a held stepper repeating) is emitted here.
    pub fn prepare(&mut self, tuning: M::Tuning, cx: &mut Context<Self>) {
        let was = self.model.value();
        crate::slider::elastic::advance(
            &mut self.clock,
            &mut self.model,
            cx,
            |m, t| m.advance_to(t),
            |m| m.moving(),
        );
        self.model.set_tuning(tuning);
        if self.model.value() != was {
            cx.emit(Changed(self.model.value()));
        }
    }
}

/// Tells `state` which button the pointer is over: `at` finds it by px inside `bounds`. A finger hovers over none.
pub(crate) fn follow_hover<M: Motion>(
    window: &mut Window,
    hitbox: &Hitbox,
    state: &Entity<ChoiceState<M>>,
    at: impl Fn(Point<f32>) -> Option<usize> + 'static,
) {
    let (hitbox, state) = (hitbox.clone(), state.clone());
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase.bubble() {
            let on = hitbox.is_hovered(window) && !crate::pointer::hover_by_touch(window);
            let p = event.position - hitbox.bounds.origin;
            let over = on
                .then(|| at(point(f32::from(p.x), f32::from(p.y))))
                .flatten();
            state.update(cx, |s, cx| s.hover(over, cx));
        }
    });
}

/// Wires the pointer to a state: `down` maps a press (px inside `bounds`) to an input, `moved` and `up` map the
/// held pointer's moves and release (moves are listened for only while the model is held, the release always).
#[allow(clippy::too_many_arguments)]
pub fn wire<M: Motion>(
    window: &mut Window,
    hitbox: Hitbox,
    bounds: Bounds<Pixels>,
    state: &Entity<ChoiceState<M>>,
    cx: &App,
    down: impl Fn(Point<f32>) -> Option<M::Input> + 'static,
    moved: impl Fn(Point<f32>) -> Option<M::Input> + 'static,
    up: impl Fn(Point<f32>) -> Option<M::Input> + 'static,
) {
    let along = move |p: Point<Pixels>| {
        point(
            f32::from(p.x - bounds.origin.x),
            f32::from(p.y - bounds.origin.y),
        )
    };
    let press = state.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase.bubble() && event.button == MouseButton::Left && hitbox.is_hovered(window) {
            press.update(cx, |s, cx| {
                window.focus(&s.focus, cx);
                if let Some(input) = down(along(event.position)) {
                    s.input(input, cx);
                }
            });
        }
    });
    if state.read(cx).model.held() {
        let drag = state.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase.bubble()
                && let Some(input) = moved(along(event.position))
            {
                drag.update(cx, |s, cx| s.input(input, cx));
            }
        });
    }
    // Every frame: a touch tap's up comes in the same frame as its down.
    let release = state.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase.bubble()
            && event.button == MouseButton::Left
            && let Some(input) = up(along(event.position))
        {
            release.update(cx, |s, cx| {
                if s.model.held() {
                    s.input(input, cx)
                }
            });
        }
    });
}

/// The hitbox a widget's canvas inserts in prepaint.
pub fn hitbox(bounds: Bounds<Pixels>, window: &mut Window) -> Hitbox {
    window.insert_hitbox(bounds, HitboxBehavior::Normal)
}

/// Device-pixel bounds as logical bounds at `scale`.
pub fn logical(b: &Bounds<f32>, scale: f32) -> Bounds<Pixels> {
    Bounds::new(
        point(px(b.origin.x / scale), px(b.origin.y / scale)),
        size(px(b.size.width / scale), px(b.size.height / scale)),
    )
}

/// Fills `b` (device px) with `color`, corners `radius` logical px.
pub fn paint_fill(window: &mut Window, b: &Bounds<f32>, scale: f32, radius: f32, color: Hsla) {
    paint_box(window, &RadiusTokens::CIRCULAR, b, scale, radius, color);
}

/// [`paint_fill`] with the corners of the theme's set.
pub(crate) fn paint_box(
    window: &mut Window,
    set: &RadiusTokens,
    b: &Bounds<f32>,
    scale: f32,
    radius: f32,
    color: Hsla,
) {
    paint_box_corners(window, set, b, scale, [radius.max(0.); 4], color);
}

/// Paints a checkbox's box or a radio's circle, `on` of the way from off to on: off it is an edge in the first of
/// `colors`, on a fill in the second. A disabled one is filled either way, its edge being too quiet to see alone.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_mark_box(
    window: &mut Window,
    set: &RadiusTokens,
    b: &Bounds<f32>,
    scale: f32,
    radius: f32,
    colors: (Hsla, Hsla),
    on: f32,
    disabled: bool,
) {
    let on = on.clamp(0., 1.);
    let clear = Hsla { a: 0., ..colors.1 };
    let fill = match disabled {
        true => colors.1,
        false => mix(clear, colors.1, on),
    };
    paint_box(window, set, b, scale, radius, fill);
    window.paint_quad(set.shaped(gpui::quad(
        logical(b, scale),
        Corners::all(px(radius.max(0.))),
        gpui::transparent_black(),
        gpui::Edges::all(px(EDGE)),
        mix(colors.0, colors.1, on),
        gpui::BorderStyle::Solid,
    )));
}

/// The edge of an off checkbox or radio, px: the themed ones'.
const EDGE: f32 = 1.;

/// Fills `b` (device px) with `color`, corner radii `[top-left, top-right, bottom-right, bottom-left]` logical px.
pub fn paint_corners(
    window: &mut Window,
    b: &Bounds<f32>,
    scale: f32,
    radii: [f32; 4],
    color: Hsla,
) {
    paint_box_corners(window, &RadiusTokens::CIRCULAR, b, scale, radii, color);
}

/// [`paint_corners`] with the corners of the theme's set.
pub(crate) fn paint_box_corners(
    window: &mut Window,
    set: &RadiusTokens,
    b: &Bounds<f32>,
    scale: f32,
    radii: [f32; 4],
    color: Hsla,
) {
    window.paint_quad(set.shaped(cornered(b, scale, radii, color)));
}

/// [`paint_box_corners`] for a button of a group or a track of segments, with the edge the theme may ask for.
pub(crate) fn paint_button(
    window: &mut Window,
    cx: &App,
    b: &Bounds<f32>,
    scale: f32,
    radii: [f32; 4],
    color: Hsla,
) {
    let quad = crate::theme_contrast::edged(cornered(b, scale, radii, color), cx);
    window.paint_quad(crate::ActiveTheme::theme(cx).radius.shaped(quad));
}

fn cornered(b: &Bounds<f32>, scale: f32, radii: [f32; 4], color: Hsla) -> gpui::PaintQuad {
    let [top_left, top_right, bottom_right, bottom_left] = radii.map(px);
    gpui::fill(logical(b, scale), color).corner_radii(Corners {
        top_left,
        top_right,
        bottom_right,
        bottom_left,
    })
}

/// `fill` of item `i` with its hover tint toward `label` while the keyboard is on it (`keyed`): `at` is where the
/// keyboard's spring is, in items from the first, so the tint moves from item to item with it.
pub(crate) fn key_tint(fill: Hsla, label: Hsla, keyed: bool, at: f32, i: usize) -> Hsla {
    let near = (1. - (at - i as f32).abs()).max(0.);
    mix(
        fill,
        label,
        crate::overlays::HOVER_MIX * near * f32::from(u8::from(keyed)),
    )
}

/// The colours of buttons that touch (the button group's, the split button's, the spin button's): the secondary
/// button's fills, and the primary one's for a button that is on.
#[derive(Clone, Copy)]
pub(crate) struct ButtonFills {
    /// Off: at rest, under the pointer or the arrow keys, pressed.
    off: [Hsla; 3],
    /// On: at rest, under the pointer or the arrow keys.
    on: [Hsla; 2],
    /// The words on each.
    ink: [Hsla; 2],
}

impl ButtonFills {
    /// From the theme's roles; disabled, the muted ones.
    pub(crate) fn of(c: &ColorTokens, disabled: bool) -> Self {
        match disabled {
            false => Self {
                off: [c.secondary, c.secondary_hover, c.secondary_active],
                on: [c.primary, c.primary_hover],
                ink: [c.secondary_foreground, c.primary_foreground],
            },
            true => Self {
                off: [c.muted; 3],
                on: [c.muted; 2],
                ink: [c.muted_foreground; 2],
            },
        }
    }

    /// The fill of a button `x` of the way to on, 0 to 1, where a press stands at `press`: rest, pressed, on. `hover`
    /// is how much of the pointer's or the arrow keys' fill it has.
    pub(crate) fn fill(&self, x: f32, press: f32, hover: f32) -> Hsla {
        let (x, hover) = (x.clamp(0., 1.), hover.clamp(0., 1.));
        let press = press.clamp(0.01, 0.99);
        let [rest, over, active] = self.off;
        match x <= press {
            true => mix(mix(rest, over, hover), active, x / press),
            false => mix(
                active,
                mix(self.on[0], self.on[1], hover),
                (x - press) / (1. - press),
            ),
        }
    }

    /// The words on `fill`: the one of the two inks that reads best there. A mix of the inks is unreadable half way.
    pub(crate) fn ink(&self, fill: Hsla) -> Hsla {
        crate::surface::best_on(self.ink[0], self.ink[1], fill)
    }
}

/// The focus ring: `width` px (device) round `b`, corners `radius` logical px, on whole pixels.
pub fn paint_ring(
    window: &mut Window,
    b: &Bounds<f32>,
    scale: f32,
    radius: f32,
    width: f32,
    color: Hsla,
) {
    paint_ring_corners(window, b, scale, [radius; 4], width, color);
}

/// The focus ring with a radius per corner `[top-left, top-right, bottom-right, bottom-left]`: concentric with a
/// shape whose corners differ (a button in a group).
pub fn paint_ring_corners(
    window: &mut Window,
    b: &Bounds<f32>,
    scale: f32,
    radii: [f32; 4],
    width: f32,
    color: Hsla,
) {
    paint_box_ring(
        window,
        &RadiusTokens::CIRCULAR,
        b,
        scale,
        radii,
        width,
        color,
    );
}

/// [`paint_ring_corners`] with the corners of the theme's set.
pub(crate) fn paint_box_ring(
    window: &mut Window,
    set: &RadiusTokens,
    b: &Bounds<f32>,
    scale: f32,
    radii: [f32; 4],
    width: f32,
    color: Hsla,
) {
    let [top_left, top_right, bottom_right, bottom_left] = radii.map(px);
    window.paint_quad(set.shaped(gpui::quad(
        logical(b, scale),
        Corners {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        },
        gpui::transparent_black(),
        gpui::Edges::all(px((width * scale).round() / scale)),
        color,
        gpui::BorderStyle::Solid,
    )));
}

/// A smooth anti-aliased disc: centre and diameter in logical px, any diameter (no snapping, so a growing dot
/// never steps). At a whole-pixel diameter about a whole-pixel centre it lands on whole pixels.
pub fn paint_disc(window: &mut Window, centre: Point<Pixels>, diameter: f32, color: Hsla) {
    let r = diameter / 2.;
    if r <= 0. {
        return;
    }
    let mut path = PathBuilder::fill();
    let n = 64;
    let at = |i: usize| {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        point(centre.x + px(r * a.cos()), centre.y + px(r * a.sin()))
    };
    path.move_to(at(0));
    for i in 1..n {
        path.line_to(at(i));
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// Draws icon `paths` (the 24 grid, from `parallax-icons`) in the `slot` square: `size` px, its stroke `stroke` px
/// whatever the size (the icon crate scales a grid stroke by size/24).
pub fn paint_icon(
    window: &mut Window,
    paths: &[Vec<parallax_icons::Seg>],
    slot: Bounds<Pixels>,
    size: f32,
    stroke: f32,
    color: Hsla,
) {
    let style = parallax_icons::IconStyle {
        size: px(size),
        stroke: stroke * 24. / size,
        ..Default::default()
    };
    parallax_icons::paint_paths(paths, slot, &style, color, window);
}

/// Strokes `points` (logical px) as one polyline with round caps and joins: the marks and glyphs, drawn as paths.
pub fn stroke_round(window: &mut Window, points: &[Point<Pixels>], width: f32, color: Hsla) {
    let mut path = PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }));
    for (index, at) in points.iter().enumerate() {
        match index {
            0 => path.move_to(*at),
            _ => path.line_to(*at),
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// The first `fraction` (0..1) of a polyline's length, as points: a stroke drawing itself in.
pub fn trim(points: &[(f32, f32)], fraction: f32) -> Vec<(f32, f32)> {
    let length = |a: (f32, f32), b: (f32, f32)| ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let total: f32 = points.windows(2).map(|w| length(w[0], w[1])).sum();
    let mut left = total * fraction.clamp(0., 1.);
    let mut out = points.first().copied().into_iter().collect::<Vec<_>>();
    for w in points.windows(2) {
        let run = length(w[0], w[1]);
        let k = if run > 0. { (left / run).min(1.) } else { 1. };
        out.push((
            w[0].0 + (w[1].0 - w[0].0) * k,
            w[0].1 + (w[1].1 - w[0].1) * k,
        ));
        left -= run * k;
        if left <= 0. {
            break;
        }
    }
    out
}

/// The label text shaped in the elastic font (tabular digits), for measuring and painting.
pub fn shape(
    window: &Window,
    text: &SharedString,
    size: f32,
    color: Hsla,
    font: &gpui::Font,
) -> gpui::ShapedLine {
    let run = TextRun {
        len: text.len(),
        font: font.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text.clone(), px(size), &[run], None)
}

/// Paints `line` with its box at `b` (logical px).
pub fn paint_text(
    line: &gpui::ShapedLine,
    b: &Bounds<Pixels>,
    align: gpui::TextAlign,
    window: &mut Window,
    cx: &mut App,
) {
    if let Err(error) = line.paint(b.origin, b.size.height, align, None, window, cx) {
        log::warn!("choice widget text: {error}");
    }
}

/// The (stiffness, damping) of the base's settle spring, entering and leaving: `(enter, exit)`.
pub fn settle_pair(b: &ChoiceBase) -> ((f32, f32), (f32, f32)) {
    use crate::slider::elastic::spring_for;
    (
        spring_for(b.settle_zeta, b.settle_time),
        spring_for(b.settle_zeta, b.settle_time * b.exit),
    )
}
