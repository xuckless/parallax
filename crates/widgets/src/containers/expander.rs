// After the owner's accordion (a header row that opens a body) and Flutter's ExpansionTile, calmer: the body's height
// is one spring (the body moves first) and the chevron follows a beat later along its arc (Overlap); an interruption
// retargets from the current value.

//! The generic expander: a header on the touch target whose content opens by height, with a chevron that turns.

use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use super::kit::*;
use crate::ActiveTheme as _;
use crate::icons::containers::chevron;

/// The expander's sizes: every field derives from [`Base`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExpanderMetrics {
    /// The base numbers.
    pub base: Base,
    /// The header's height: T = 44.
    pub header: f32,
    /// The inset of header text and content: 8u = 16.
    pub pad: f32,
    /// The chevron's half-width: 3u = 6.
    pub chev_r: f32,
    /// The chevron's stroke: u = 2.
    pub stroke: f32,
    /// The corner radius: 8u = 16.
    pub radius: f32,
    /// The header's text size: base font.
    pub font: f32,
    /// Capitals' height share of the font size.
    pub cap_ratio: f32,
}

impl ExpanderMetrics {
    /// Every size from `b`.
    pub const fn derive(b: Base) -> Self {
        Self {
            base: b,
            header: b.target,
            pad: 8. * b.u,
            chev_r: 3. * b.u,
            stroke: b.u,
            radius: 8. * b.u,
            font: b.font,
            cap_ratio: 0.7,
        }
    }
    /// The owner's design, derived from [`Base::DEFAULT`].
    pub const DESIGN: Self = Self::derive(Base::DEFAULT);
}

impl Default for ExpanderMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The expander's feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExpanderTuning {
    /// The height's spring (ω², 2ζω): ζ = 1, 0.3 s.
    pub open: (f32, f32),
    /// The chevron's spring: a beat behind.
    pub turn: (f32, f32),
    /// The header's press spring.
    pub press: (f32, f32),
}

impl ExpanderTuning {
    /// The feel from `m`.
    pub fn derive(m: &ExpanderMetrics) -> Self {
        let b = m.base;
        Self {
            open: b.settle(),
            turn: b.detail(),
            press: spring_for(1., b.settle_time * 2. / 3.),
        }
    }
}

impl Default for ExpanderTuning {
    fn default() -> Self {
        Self::derive(&ExpanderMetrics::DESIGN)
    }
}

/// The expander's defaults in the theme (`theme.parts.containers.expander`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ExpanderTokens {
    /// Sizes.
    pub metrics: ExpanderMetrics,
    /// The feel.
    pub tuning: ExpanderTuning,
}

/// The expander's geometry table.
pub fn geometry(m: &ExpanderMetrics, t: &ExpanderTuning) -> Vec<Rule> {
    vec![
        rule(
            "base",
            "u (grid unit)",
            m.base.u,
            "u = 2",
            "Pixel grid: an even unit.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "header",
            "header height",
            m.header,
            "T = 44",
            "Fitts: the whole header is the touch target.",
            When::Always,
            Measure::Height("header"),
        ),
        rule(
            "chevron",
            "chevron box",
            2. * m.chev_r,
            "2 · 3u = 12",
            "Twice the half-width; an even box about a whole-pixel centre.",
            When::Always,
            Measure::Width("chevron"),
        ),
        rule(
            "chevron",
            "chevron centre from the right",
            m.header / 2.,
            "right − chevron_cx = T/2",
            "The chevron sits in a T × T square at the end, so it is centred in its own touch target.",
            When::Always,
            Measure::Distance(("chevron", Side::CentreX), ("header", Side::Right)),
        ),
        rule(
            "chevron",
            "chevron centred (y)",
            0.,
            "chevron_cy − header_cy = 0",
            "One centre line for the header.",
            When::Always,
            Measure::Distance(("header", Side::CentreY), ("chevron", Side::CentreY)),
        ),
        rule(
            "chevron",
            "stroke",
            m.stroke,
            "u = 2",
            "A 2 px line: legible at 1x, matching the focus ring's width.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "title",
            "title inset",
            m.pad,
            "pad = 8u",
            "Same 16 px inset as the card and the content below.",
            When::Always,
            Measure::Distance(("header", Side::Left), ("title", Side::Left)),
        ),
        rule(
            "title",
            "title centred (y)",
            0.,
            "title_cy − header_cy = 0",
            "Optical centring on the capitals.",
            When::Always,
            Measure::Distance(("header", Side::CentreY), ("title", Side::CentreY)),
        ),
        rule(
            "content",
            "content top",
            0.,
            "content_top − header_bottom = 0",
            "The content opens from the header's bottom edge: no gap, no overlap, every frame.",
            When::Always,
            Measure::Distance(("header", Side::Bottom), ("content", Side::Top)),
        ),
        rule(
            "motion",
            "open ω², 2ζω",
            t.open.0,
            "ζ = 1, t = 0.3 s",
            "The body (height) moves first, no bounce (Encouraged #13); an interruption retargets from the current height.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "chevron lag",
            t.turn.0,
            "detail spring, 0.1 s",
            "Overlap: the chevron settles a beat after the body, travelling along its arc (a half turn about its centre).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "close speed",
            1.,
            "same spring, exits ≈ 20% faster by the pull of a higher start velocity",
            "Encouraged #1: exits about 20% faster. Not applied: one critically damped spring both ways keeps interruptions smooth. The owner decides.",
            When::Spec,
            Measure::None,
        ),
    ]
}

/// The expander's own inputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExpanderIn {
    /// Open or close.
    Set(bool),
    /// Flip.
    Toggle,
}

/// The expander's motion.
#[derive(Clone, Debug, PartialEq)]
pub struct ExpanderModel {
    /// The feel.
    pub tuning: ExpanderTuning,
    /// The sizes (the pointer needs the header's height).
    pub metrics: ExpanderMetrics,
    /// The clock time reached.
    pub time: f64,
    /// Open.
    pub open: bool,
    /// A press on the header.
    pub down: bool,
    /// 0 closed, 1 open: the body.
    pub body: SpringState,
    /// 0 down, 1 up: the chevron.
    pub turn: SpringState,
    /// The header's press, 0 to 1.
    pub press: SpringState,
}

impl ExpanderModel {
    /// Closed or open, at time `t`.
    pub fn new(open: bool, t: f64) -> Self {
        let at = |x| SpringState { x, v: 0. };
        let p = f32::from(u8::from(open));
        Self {
            tuning: ExpanderTuning::default(),
            metrics: ExpanderMetrics::default(),
            time: t,
            open,
            down: false,
            body: at(p),
            turn: at(p),
            press: at(0.),
        }
    }
}

impl Motion for ExpanderModel {
    type Own = ExpanderIn;
    fn time(&self) -> f64 {
        self.time
    }
    fn set_time(&mut self, t: f64) {
        self.time = t;
    }
    fn step(&mut self, dt: f32) {
        let (t, p) = (self.tuning, f32::from(u8::from(self.open)));
        spring_step(&mut self.body, p, t.open.0, t.open.1, dt);
        spring_step(&mut self.turn, p, t.turn.0, t.turn.1, dt);
        spring_step(
            &mut self.press,
            f32::from(u8::from(self.down)),
            t.press.0,
            t.press.1,
            dt,
        );
    }
    fn input(&mut self, input: Act<ExpanderIn>) {
        match input {
            Act::Own(ExpanderIn::Set(o)) => self.open = o,
            Act::Own(ExpanderIn::Toggle) => self.open = !self.open,
            Act::Ptr(Ptr::Down(_, y)) => self.down = y < self.metrics.header,
            Act::Ptr(Ptr::Up) => {
                if std::mem::take(&mut self.down) {
                    self.open = !self.open;
                }
            }
            Act::Ptr(Ptr::Leave) => self.down = false,
            Act::Ptr(Ptr::Move(..) | Ptr::Wheel(..)) => {}
        }
    }
    fn moving(&self) -> bool {
        let rest = |s: &SpringState, at: f32| s.v == 0. && s.x == at;
        let p = f32::from(u8::from(self.open));
        !(rest(&self.body, p)
            && rest(&self.turn, p)
            && rest(&self.press, f32::from(u8::from(self.down))))
    }
    fn held(&self) -> bool {
        self.down
    }
    fn released(&mut self) {
        self.down = false;
    }
    fn key(&self, key: &str) -> Option<ExpanderIn> {
        matches!(key, "space" | "enter").then_some(ExpanderIn::Toggle)
    }
}

/// The expander's parts, whole device pixels. `content_h` is the open content's height, `title_w` the title's width.
pub fn expander_parts(
    model: &ExpanderModel,
    origin: (f32, f32),
    width: f32,
    content_h: f32,
    title_w: f32,
    scale: f32,
) -> Vec<Part> {
    let m = model.metrics;
    let (x, y) = (dev(origin.0 * scale), dev(origin.1 * scale));
    let (w, head) = (dev(width * scale), even(m.header * scale));
    let body = dev(content_h * scale * model.body.x.max(0.));
    let (cx, cy) = (x + w - head / 2., y + head / 2.);
    let c = even(2. * m.chev_r * scale);
    let (cap, tw) = (even(m.font * m.cap_ratio * scale), even(title_w * scale));
    let pad = dev(m.pad * scale);
    vec![
        Part {
            name: "expander",
            bounds: rect(x, y, w, head + body),
            opacity: 1.,
        },
        Part {
            name: "header",
            bounds: rect(x, y, w, head),
            opacity: 1.,
        },
        Part {
            name: "chevron",
            bounds: rect(cx - c / 2., cy - c / 2., c, c),
            opacity: 1.,
        },
        Part {
            name: "title",
            bounds: rect(x + pad, cy - cap / 2., tw, cap),
            opacity: 1.,
        },
        Part {
            name: "content",
            bounds: rect(x + pad, y + head, w - 2. * pad, body),
            opacity: f32::from(u8::from(body > 0.)),
        },
    ]
}

/// The generic expander element.
#[derive(IntoElement)]
pub struct ElasticExpander {
    state: Entity<ContainerState<ExpanderModel>>,
    title: SharedString,
    width: f32,
    content_h: f32,
    metrics: Option<ExpanderMetrics>,
    tuning: Option<ExpanderTuning>,
    on_parts: Option<PartsHook>,
    children: Vec<AnyElement>,
}

impl ElasticExpander {
    /// An expander over `state`; its content is `content_h` px tall when open.
    pub fn new(
        state: &Entity<ContainerState<ExpanderModel>>,
        title: impl Into<SharedString>,
        content_h: f32,
    ) -> Self {
        Self {
            state: state.clone(),
            title: title.into(),
            width: 320.,
            content_h,
            metrics: None,
            tuning: None,
            on_parts: None,
            children: Vec::new(),
        }
    }
    /// The width, logical px.
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, m: ExpanderMetrics) -> Self {
        self.metrics = Some(m);
        self
    }
    /// Debug hook: every drawn part each paint, device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl ParentElement for ElasticExpander {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ElasticExpander {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.containers.expander;
        let m = self.metrics.unwrap_or(tokens.metrics);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, _| {
            let now = s.clock.now();
            s.model.advance_to(now);
            s.model.tuning = tuning;
            s.model.metrics = m;
        });
        let model = state.read(cx).model.clone();
        let c = cx.theme().colors;
        let font = elastic_font(window, cx);
        let (width, content_h, hook) = (self.width, self.content_h, self.on_parts);
        let title_line = shape(window, &self.title, m.font, c.foreground, &font);
        let title_w = f32::from(title_line.width);
        let focus = state.read(cx).focus.clone();
        let key_state = state.clone();
        let body_px = (content_h * model.body.x.max(0.)).round();
        div()
            .id(("elastic-expander", state.entity_id()))
            .track_focus(&focus)
            .role(Role::Group)
            .aria_label(self.title.clone())
            .aria_expanded(model.open)
            .relative()
            .w(px(width))
            .h(px(m.header + body_px))
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                let own = key_state.read(cx).model.key(event.keystroke.key.as_str());
                if let Some(own) = own {
                    key_state.update(cx, |s, cx| s.send(Act::Own(own), cx));
                    cx.stop_propagation();
                }
            })
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .child(canvas_surface(
                        &state,
                        hook,
                        move |model, bounds, s, window, cx| {
                            let origin = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
                            let parts = expander_parts(model, origin, width, content_h, title_w, s);
                            let (all, head, chev) =
                                (parts[0].bounds, parts[1].bounds, parts[2].bounds);
                            fill_part(window, &all, m.radius * s, s, c.surface);
                            fill_part(
                                window,
                                &head,
                                m.radius * s,
                                s,
                                mix(c.surface, c.secondary, model.press.x),
                            );
                            let t = parts[3].bounds;
                            paint_cap_centred(
                                window,
                                cx,
                                &title_line,
                                (
                                    (t.origin.x + t.size.width / 2.) / s,
                                    (t.origin.y + t.size.height / 2.) / s,
                                ),
                                m.font * m.cap_ratio,
                                m.font * 1.25,
                            );
                            let (ccx, ccy) = (
                                (chev.origin.x + chev.size.width / 2.) / s,
                                (chev.origin.y + chev.size.height / 2.) / s,
                            );
                            stroke_polyline(
                                window,
                                &chevron(ccx, ccy, m.chev_r, model.turn.x * 0.5),
                                m.stroke,
                                c.muted_foreground,
                            );
                            parts
                        },
                    )),
            )
            .child(
                div()
                    .absolute()
                    .top(px(m.header))
                    .left(px(m.pad))
                    .w(px(width - 2. * m.pad))
                    .h(px(body_px))
                    .overflow_hidden()
                    .child(div().h(px(content_h)).children(self.children)),
            )
    }
}
