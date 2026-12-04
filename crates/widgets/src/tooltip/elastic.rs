// Written for Parallax to the owner's baseline, reusing tooltip.rs's rules (hover and keyboard focus show it, a
// hover waits, focus does not; Escape dismisses until the pointer leaves, WCAG 1.4.13). Changed: the tooltip grows
// from the edge of its anchor (a box scaling from 1/φ about the anchor-facing edge, ease-out), its text settles a beat
// later, and the exit is 20% faster; the delay is a deterministic clock time, not a timer task.
// Dropped: tooltip.rs's layer, placement flipping and long-press (the app places it; this is the tip and its anchor).

//! The generic tooltip: a short inverse tip above its anchor. It opens after a short delay on hover (at once on
//! keyboard focus), grows out of the anchor and keeps one size once open ([`TooltipModel`]).

use gpui::{
    AnyElement, App, Bounds, ContentMask, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, ParentElement as _, Point, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, px,
};

use crate::ActiveTheme as _;
use crate::feedback::{
    EXIT_RATIO, Eased, Grid, Live, Measure, Motion, Part, Rule, Side, Timed, When, cap_box,
    contrast, dev, even, even_const, fill_part, frame_of, ink_on, keep_moving, paint_cap, rect,
    rule, shape, tol_half,
};

/// The base numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TooltipBase {
    /// The shared grid.
    pub grid: Grid,
    /// Text size, px (a caption: 12).
    pub font: f32,
    /// The hover delay, s.
    pub delay: f64,
    /// The text's lag behind the box on the way in, s (Overlap).
    pub lag: f64,
}

impl TooltipBase {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        grid: Grid::DEFAULT,
        font: 12.,
        delay: 0.5,
        lag: 0.06,
    };
}

impl Default for TooltipBase {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Sizes, logical px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TooltipMetrics {
    /// The base numbers.
    pub base: TooltipBase,
    /// The stand-in anchor's side: T = 44.
    pub anchor: f32,
    /// One text row: even(font · √2) = 16.
    pub row: f32,
    /// Vertical padding: 2u = 4.
    pub pad_y: f32,
    /// Horizontal padding: even(pad_y · φ) = 6.
    pub pad_x: f32,
    /// The gap between the tip and its anchor: 2u = 4.
    pub gap: f32,
    /// The corner radius: 2u = 4.
    pub radius: f32,
    /// The size the tip starts growing from, as a share of its own: 1/φ.
    pub from: f32,
}

impl TooltipMetrics {
    /// Every size from `b`.
    pub const fn derive(b: TooltipBase) -> Self {
        let g = b.grid;
        Self {
            base: b,
            anchor: g.target,
            row: even_const(b.font * g.line),
            pad_y: 2. * g.u,
            pad_x: even_const(2. * g.u * g.phi),
            gap: 2. * g.u,
            radius: 2. * g.u,
            from: 1. / g.phi,
        }
    }

    /// The owner's design.
    pub const DESIGN: Self = Self::derive(TooltipBase::DEFAULT);

    /// The tip's height: row + 2 · pad_y = 24.
    pub fn height(&self) -> f32 {
        self.row + 2. * self.pad_y
    }

    /// Room the tip takes above the anchor: height + gap.
    pub fn room(&self) -> f32 {
        self.height() + self.gap
    }
}

impl Default for TooltipMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TooltipTuning {
    /// The hover delay, s.
    pub delay: f64,
    /// Growing, s: Material short (200 ms), ease-out.
    pub enter: f64,
    /// Leaving, s: 20% faster.
    pub exit: f64,
    /// The text's lag, s.
    pub lag: f64,
}

impl TooltipTuning {
    /// The feel from `m`.
    pub fn derive(m: &TooltipMetrics) -> Self {
        let enter = 0.2;
        Self {
            delay: m.base.delay,
            enter,
            exit: enter * EXIT_RATIO,
            lag: m.base.lag,
        }
    }

    /// The calmer feel.
    pub fn calm() -> Self {
        Self::derive(&TooltipMetrics::DESIGN)
    }
}

impl Default for TooltipTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The theme's defaults (`theme.parts.elastic_tooltip`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticTooltipTokens {
    /// Sizes.
    pub metrics: TooltipMetrics,
    /// The feel.
    pub tuning: TooltipTuning,
}

/// The geometry table.
pub fn geometry(m: &TooltipMetrics, t: &TooltipTuning) -> Vec<Rule> {
    let g = &m.base.grid;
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
            "anchor",
            "anchor",
            m.anchor,
            "T = 44",
            "A stand-in for the app's own control (Fitts: a 44 px target).",
            When::Always,
            Measure::Width("anchor"),
        ),
        rule(
            "tip",
            "height",
            m.height(),
            "row + 2 · pad_y = 16 + 8",
            "A text row inside a vertical padding of 2u. Constant once grown: the owner's rule that a widget never changes size with its state.",
            When::Shown,
            Measure::Height("tip"),
        ),
        rule(
            "tip",
            "radius",
            m.radius,
            "r = 2u = 4",
            "Material's tooltip corner is 4. Not a pill (Avoid #1); no border (Avoid #8).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "tip",
            "gap to the anchor",
            m.gap,
            "gap = 2u = 4",
            "Close enough to read as the anchor's, clear enough not to cover it (and WCAG 1.4.13: the pointer can move onto it).",
            When::Always,
            Measure::Distance(("tip", Side::Bottom), ("anchor", Side::Top)),
        ),
        rule(
            "tip",
            "centred on the anchor",
            0.,
            "tip_cx − anchor_cx = 0",
            "It grows about the anchor's centre line, every frame.",
            When::Always,
            Measure::Distance(("anchor", Side::CentreX), ("tip", Side::CentreX)),
        ),
        rule(
            "tip",
            "horizontal padding",
            m.pad_x,
            "even(pad_y · φ) = 6",
            "The golden ratio over the vertical padding: text boxes read balanced when the side is wider than the top.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "text",
            "text row",
            m.row,
            "even(12 · √2) = 16",
            "The line box the text is shaped in (1.3–1.5 band, an even pixel); the measured part is its cap box.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "text",
            "text centred",
            0.,
            "text_c − tip_c = 0",
            "Centred in the tip both ways, every frame while it grows.",
            When::Always,
            Measure::Distance(("tip", Side::CentreX), ("text", Side::CentreX)),
        ),
        rule(
            "text",
            "text centred down",
            0.,
            "cap_cy − tip_cy = 0 (±0.5)",
            "Optical centring on the cap height, not the line box (as the Button): the baseline lands on a whole pixel half a cap below the centre line.",
            When::Always,
            Measure::Distance(("tip", Side::CentreY), ("text", Side::CentreY)),
        ),
        rule(
            "motion",
            "delay",
            t.delay as f32,
            "0.5 s on hover; 0 on keyboard focus",
            "Long enough that a pointer crossing the page does not flash tips (crossing a 44 px target takes ~50 ms) yet short enough to answer a deliberate rest; Material and WPF's InitialShowDelay are 500 ms. Focus is deliberate already: WCAG 1.4.13, no wait.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "grow",
            t.enter as f32,
            "0.2 s, ease-out, from 1/φ of its size",
            "Owner's Encouraged #1 and 'grows from its anchor': Material short duration; the tip scales about its anchor-facing edge, so it leaves the anchor and never moves sideways.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "exit",
            t.exit as f32,
            "0.8 × enter = 0.16 s",
            "Exits about 20% faster (Encouraged #1); the text leaves first, in half that time.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "text lag",
            t.lag as f32,
            "60 ms",
            "Overlap: the body first, the text a beat later.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "dismiss",
            0.,
            "Escape closes it until the pointer leaves",
            "WCAG 1.4.13 dismissible.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "warm window",
            0.,
            "none",
            "Not built: a second tip opening at once after the first closed (Material's 'warm' tips). The owner decides.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "colour",
            "contrast",
            g.text_contrast,
            "fill: foreground; ink: background (else the higher of the two)",
            "WCAG 1.4.3 text 4.5:1; solid roles (Avoid #7).",
            When::Spec,
            Measure::None,
        ),
    ])
}

/// Whether `rule` holds now.
pub fn applies(rule: &Rule, model: &TooltipModel) -> bool {
    let t = model.time;
    match rule.when {
        When::Always => model.visible(),
        When::Shown => model.grow.frac(t) >= 1. && model.open,
        When::Rest | When::RestAtMin | When::RestAtMax | When::Spec => false,
    }
}

/// One input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TooltipInput {
    /// The pointer is over the anchor or left it.
    Hover(bool),
    /// Keyboard focus is on the anchor or left it.
    Focus(bool),
    /// Escape: close it until the pointer leaves.
    Dismiss,
}

/// The tooltip's motion. The delay is a clock time: it opens in `advance_to` at exactly its time.
#[derive(Clone, Debug, PartialEq)]
pub struct TooltipModel {
    /// The feel.
    pub tuning: TooltipTuning,
    /// The clock time reached.
    pub time: f64,
    /// The pointer is over the anchor.
    pub hovered: bool,
    /// Keyboard focus is on the anchor.
    pub focused: bool,
    /// Escape closed it; the pointer leaving clears this.
    pub dismissed: bool,
    /// When the hover delay ends, if one is running.
    pub armed: Option<f64>,
    /// Whether it is open (or opening).
    pub open: bool,
    /// The box's growth, 0..=1.
    pub grow: Eased,
    /// The text's presence, 0..=1.
    pub detail: Eased,
}

impl TooltipModel {
    /// Closed at time `t`.
    pub fn new(t: f64) -> Self {
        Self {
            tuning: TooltipTuning::calm(),
            time: t,
            hovered: false,
            focused: false,
            dismissed: false,
            armed: None,
            open: false,
            grow: Eased::rest(0.),
            detail: Eased::rest(0.),
        }
    }

    /// Whether any of it is on screen.
    pub fn visible(&self) -> bool {
        self.grow.frac(self.time) > 0.
    }

    fn open_at(&mut self, t: f64) {
        self.open = true;
        self.armed = None;
        let tuning = self.tuning;
        self.grow.retarget(t, 1., tuning.enter);
        self.detail.retarget(t, 1., tuning.enter);
        // The text waits a beat behind the box.
        self.detail.delay_until(t + tuning.lag);
    }

    fn close_at(&mut self, t: f64) {
        self.open = false;
        self.armed = None;
        let tuning = self.tuning;
        self.grow.retarget(t, 0., tuning.exit);
        self.detail.retarget(t, 0., tuning.exit / 2.);
    }
}

impl Motion for TooltipModel {
    type Input = TooltipInput;

    fn time(&self) -> f64 {
        self.time
    }

    fn set_time(&mut self, t: f64) {
        self.time = t;
    }

    fn advance_to(&mut self, t: f64) {
        if let Some(at) = self.armed.filter(|at| *at <= t) {
            self.time = at;
            self.open_at(at);
        }
        self.time = t.max(self.time);
    }

    fn apply(&mut self, timed: Timed<TooltipInput>) {
        self.advance_to(timed.t);
        let t = self.time;
        // (input) → next: hover arms the delay (focus does not wait); leaving closes unless the other still holds it.
        match timed.input {
            TooltipInput::Hover(true) => {
                self.hovered = true;
                if !self.open && !self.dismissed {
                    match self.focused {
                        true => self.open_at(t),
                        false => self.armed = self.armed.or(Some(t + self.tuning.delay)),
                    }
                }
            }
            TooltipInput::Hover(false) => {
                self.hovered = false;
                self.dismissed = false;
                self.armed = None;
                if self.open && !self.focused {
                    self.close_at(t);
                }
            }
            TooltipInput::Focus(true) => {
                self.focused = true;
                if !self.open && !self.dismissed {
                    self.open_at(t);
                }
            }
            TooltipInput::Focus(false) => {
                self.focused = false;
                if self.open && !self.hovered {
                    self.close_at(t);
                }
            }
            TooltipInput::Dismiss => {
                self.dismissed = true;
                self.armed = None;
                if self.open {
                    self.close_at(t);
                }
            }
        }
    }

    fn moving(&self) -> bool {
        self.armed.is_some() || !(self.grow.done(self.time) && self.detail.done(self.time))
    }
}

/// What [`tooltip_parts`] needs.
#[derive(Clone, Copy)]
pub struct Frame {
    /// The anchor's top-left, logical px.
    pub origin: Point<gpui::Pixels>,
    /// The tip's text width, logical px.
    pub text_width: f32,
    /// The font's cap height at the tip's text size, logical px.
    pub cap: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Sizes.
    pub metrics: TooltipMetrics,
}

/// The parts, device px. The tip is its full size scaled about the middle of its anchor-facing (bottom) edge, which
/// stays `gap` above the anchor; the text keeps its full size, centred in the tip.
pub fn tooltip_parts(model: &TooltipModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let m = frame.metrics;
    let t = model.time;
    let (ox, oy) = (
        dev(f32::from(frame.origin.x) * s),
        dev(f32::from(frame.origin.y) * s),
    );
    let a = even(m.anchor * s);
    let grow = model.grow.frac(t);
    let k = m.from + (1. - m.from) * grow;
    let (fw, fh) = (
        even((frame.text_width + 2. * m.pad_x) * s),
        even(m.height() * s),
    );
    // Even sizes about the anchor's whole-pixel centre line keep both edges whole.
    let (w, h) = (even(fw * k), even(fh * k));
    let bottom = oy - dev(m.gap * s);
    let cx = ox + a / 2.;
    let (cap_top, cap_h) = cap_box(bottom - h / 2., frame.cap, s);
    let tip = rect(cx - w / 2., bottom - h, w, h);
    let text_w = dev(frame.text_width * s);
    let on = f32::from(u8::from(grow > 0.));
    vec![
        Part {
            name: "anchor",
            bounds: rect(ox, oy, a, a),
            opacity: 1.,
        },
        Part {
            name: "tip",
            bounds: tip,
            opacity: on,
        },
        Part {
            name: "text",
            bounds: rect(cx - text_w / 2., cap_top, text_w, cap_h),
            opacity: model.detail.frac(t) * on,
        },
    ]
}

type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The generic tooltip element: wraps `anchor`, whose box the tip grows from.
#[derive(IntoElement)]
pub struct ElasticTooltip {
    state: Entity<Live<TooltipModel>>,
    anchor: AnyElement,
    text: SharedString,
    metrics: Option<TooltipMetrics>,
    tuning: Option<TooltipTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticTooltip {
    /// A tooltip over `state` on `anchor`.
    pub fn new(state: &Entity<Live<TooltipModel>>, anchor: impl IntoElement) -> Self {
        Self {
            state: state.clone(),
            anchor: anchor.into_any_element(),
            text: "Save changes".into(),
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// The tip's text (short, sentence case, no period).
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = text.into();
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: TooltipMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: TooltipTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// Debug hook: every drawn part each paint.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticTooltip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.elastic_tooltip;
        let metrics = self.metrics.unwrap_or(tokens.metrics);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, _| s.model.tuning = tuning);
        let (text, on_parts) = (self.text.clone(), self.on_parts);
        let id = state.entity_id();
        let focus: FocusHandle = window
            .use_keyed_state(("elastic-tooltip-focus", id), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let (hover_state, key_state, paint_focus) = (state.clone(), state.clone(), focus.clone());
        div()
            .id(("elastic-tooltip", id))
            .track_focus(&focus)
            // The tip describes the anchor: screen readers hear it as the anchor's description.
            .aria_description(self.text.clone())
            .relative()
            .size(px(metrics.anchor))
            .on_hover(move |hovered, _, cx| {
                hover_state.update(cx, |s, cx| s.input(TooltipInput::Hover(*hovered), cx));
            })
            .on_key_down(move |event, _, cx| {
                if event.keystroke.key == "escape" {
                    key_state.update(cx, |s, cx| s.input(TooltipInput::Dismiss, cx));
                }
            })
            .child(self.anchor)
            .child(gpui::deferred(
                canvas(
                    |_, _, _| (),
                    move |bounds: Bounds<gpui::Pixels>, _, window, cx| {
                        let s = window.scale_factor();
                        // Keyboard focus shows the tip; the paint reports focus changes (a mouse focus does not).
                        let focused =
                            paint_focus.is_focused(window) && window.last_input_was_keyboard();
                        if state.read(cx).model.focused != focused {
                            state.update(cx, |st, cx| st.input(TooltipInput::Focus(focused), cx));
                        }
                        let (model, disabled) = frame_of(&state, cx);
                        let c = cx.theme().colors;
                        let (fill, ink) = if disabled {
                            (c.muted, c.muted_foreground)
                        } else {
                            let ink = if contrast(c.background, c.foreground)
                                >= metrics.base.grid.text_contrast
                            {
                                c.background
                            } else {
                                ink_on(cx, c.foreground)
                            };
                            (c.foreground, ink)
                        };
                        let line = shape(window, cx, &text, metrics.base.font, ink);
                        let frame = Frame {
                            origin: bounds.origin,
                            text_width: f32::from(line.width),
                            cap: crate::feedback::cap_height(window, cx, metrics.base.font),
                            scale: s,
                            metrics,
                        };
                        let parts = tooltip_parts(&model, &frame);
                        let get = |name: &str| {
                            parts
                                .iter()
                                .find(|p| p.name == name && p.opacity > 0.)
                                .map(|p| (p.bounds, p.opacity))
                        };
                        if let Some((tip, _)) = get("tip") {
                            fill_part(window, &tip, s, dev(metrics.radius * s), fill);
                            let mask = ContentMask {
                                bounds: crate::feedback::logical(&tip, s),
                            };
                            window.with_content_mask(Some(mask), |window| {
                                if let Some((b, a)) = get("text") {
                                    let mut faded = ink;
                                    faded.a *= a;
                                    let line = shape(window, cx, &text, metrics.base.font, faded);
                                    paint_cap(window, cx, &line, &b, s);
                                }
                            });
                        }
                        if let Some(hook) = &on_parts {
                            hook(&parts, window, cx);
                        }
                        keep_moving(&model, state.read(cx).clock, window);
                    },
                )
                .absolute()
                .size_full(),
            ))
    }
}
