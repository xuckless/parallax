//! The elastic button on the harness: every variant, and the owner's Publish flow on click (idle → loading → done
//! after 1.6 s → idle).

use std::cell::Cell;
use std::time::Duration;

use parallax::gpui::{
    AnyElement, App, AppContext as _, Entity, FontWeight, IntoElement as _, ParentElement as _, Pixels, Point,
    Styled as _, Window, div, px,
};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::button::elastic::{
    self as bt, ButtonClicked, ButtonInput, ButtonMetrics, ButtonModel, ButtonTuning, ElasticButton,
    ElasticButtonState, Icon, Layout, Phase, Variant,
};
use parallax::widgets::slider::elastic::{Clock, Part, Rule, Timed, elastic_font};

use crate::subject::{DynSubject, Path, PartsHook, Registered, Subject};

/// The stage box, logical px: wider than the widest phase ("Published" with its tick), so the button centres in it
/// as its width springs between phases.
const STAGE_W: f32 = 200.;

/// The labels per phase (the owner's Publish).
const LABELS: [&str; 3] = ["Publish", "Publishing", "Published"];

/// Variant → (name, fill, layout, icon). Add a row to show another.
const VARIANTS: [(&str, Variant, Layout, Option<Icon>); 7] = [
    ("Primary · label + arrow", Variant::Primary, Layout::Trailing, Some(Icon::ArrowRight)),
    ("Primary · label", Variant::Primary, Layout::Leading, None),
    ("Secondary · plus + label", Variant::Secondary, Layout::Leading, Some(Icon::Plus)),
    ("Ghost · label", Variant::Ghost, Layout::Leading, None),
    ("Primary · icon only", Variant::Primary, Layout::IconOnly, Some(Icon::Plus)),
    ("Secondary · icon only", Variant::Secondary, Layout::IconOnly, Some(Icon::ArrowUp)),
    ("Ghost · icon only", Variant::Ghost, Layout::IconOnly, Some(Icon::Close)),
];

pub struct ButtonSubject {
    state: Entity<ElasticButtonState>,
    variant: Cell<usize>,
    /// What every frame must keep, device px, from the last parts: (box width, icon slot centre from the box's
    /// origin). Set where the labels are measured; read by the report's checks.
    keep: Cell<Option<(f32, (f32, f32))>>,
}

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    let state = cx.new(|cx| ElasticButtonState::new(Icon::ArrowRight, cx));
    // The owner's Publish flow: a click starts loading, done 1.6 s later; a click when done goes back to idle.
    cx.subscribe(&state, |state, _: &ButtonClicked, cx| {
        let next = match state.read(cx).phase() {
            Phase::Idle => Phase::Loading,
            Phase::Loading => return,
            Phase::Done => Phase::Idle,
        };
        state.update(cx, |s, cx| s.set_phase(next, cx));
        if next == Phase::Loading {
            let state = state.clone();
            cx.spawn(async move |cx| {
                cx.background_executor().timer(Duration::from_millis(1600)).await;
                state.update(cx, |s, cx| {
                    if s.phase() == Phase::Loading {
                        s.set_phase(Phase::Done, cx);
                    }
                });
            })
            .detach();
        }
    })
    .detach();
    Registered::boxed(ButtonSubject {
        state,
        variant: Cell::new(0),
        keep: Cell::new(None),
    })
}

impl ButtonSubject {
    fn row(&self) -> (&'static str, Variant, Layout, Option<Icon>) {
        VARIANTS[self.variant.get().min(VARIANTS.len() - 1)]
    }
}

impl Subject for ButtonSubject {
    type Model = ButtonModel;
    type Input = ButtonInput;

    fn name(&self) -> &'static str {
        "Button"
    }
    fn size(&self) -> (f32, f32) {
        (STAGE_W, ButtonMetrics::DESIGN.height)
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("hover", "Hover in, out"),
            ("tap", "Tap"),
            ("press-away", "Press, drag off"),
            ("publish", "Load → done"),
            ("reset", "Done → idle"),
            ("cancel", "Load, cancel"),
        ]
    }
    fn element(&self, hook: PartsHook, _cx: &mut App) -> AnyElement {
        let (_, variant, layout, icon) = self.row();
        let button = ElasticButton::new(&self.state, LABELS[0])
            .phase_labels(LABELS[1], LABELS[2])
            .variant(variant)
            .on_parts(hook);
        let button = match (layout, icon) {
            (Layout::Trailing, Some(icon)) => button.trailing_icon(icon),
            (Layout::Leading, Some(icon)) => button.icon(icon),
            (Layout::IconOnly, Some(icon)) => button.icon_only(icon),
            (_, None) => button,
        };
        div()
            .w(px(STAGE_W))
            .flex()
            .justify_center()
            .child(button)
            .into_any_element()
    }
    fn live(&self, cx: &App) -> ButtonModel {
        self.state.read(cx).model.clone()
    }
    fn set_live(&self, model: ButtonModel, clock: Clock, cx: &mut App) {
        self.state.update(cx, |s, cx| {
            s.model = model;
            s.clock = clock;
            cx.notify();
        });
    }
    fn clock(&self, cx: &App) -> Clock {
        self.state.read(cx).clock
    }
    fn journal(&self, start: bool, cx: &mut App) -> Vec<Timed<ButtonInput>> {
        self.state
            .update(cx, |s, _| std::mem::replace(&mut s.journal, start.then(Vec::new)))
            .unwrap_or_default()
    }
    fn time(m: &ButtonModel) -> f64 {
        m.time
    }
    fn set_time(m: &mut ButtonModel, t: f64) {
        m.time = t;
    }
    fn advance_to(m: &mut ButtonModel, t: f64) {
        m.advance_to(t);
    }
    fn apply(m: &mut ButtonModel, timed: Timed<ButtonInput>) {
        m.apply(timed);
    }
    fn moving(m: &ButtonModel) -> bool {
        m.moving()
    }
    fn applies(rule: &Rule, m: &ButtonModel) -> bool {
        bt::applies(rule, m)
    }
    fn parts(&self, m: &ButtonModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let metrics = cx.theme().parts.elastic_button.metrics;
        let (_, _, layout, _) = self.row();
        let mut font = elastic_font(window, cx);
        font.weight = FontWeight(metrics.base.weight);
        let font_id = window.text_system().resolve_font(&font);
        let cap = f32::from(window.text_system().cap_height(font_id, px(metrics.font)));
        let label_widths = LABELS.map(|l| match layout {
            Layout::IconOnly => 0.,
            Layout::Leading | Layout::Trailing => super::text_width(window, &font, l, metrics.font),
        });
        // Where the centring row puts the button: half the spare width in.
        let shown = m.width.x.max(metrics.height);
        let origin = Point {
            x: origin.x + px((STAGE_W - shown) / 2.),
            y: origin.y,
        };
        // The size every phase keeps: the widest label with the slot, and the slot's centre in the box.
        let s = window.scale_factor();
        let widest = label_widths.iter().fold(0f32, |a, b| a.max(*b));
        let w = (bt::rest_width(&metrics, layout, widest, true) * s / 2.).round() * 2.;
        let (h, icon) = (
            (metrics.height * s / 2.).round() * 2.,
            (metrics.icon * s / 2.).round() * 2.,
        );
        let pad = (metrics.pad * s).round();
        let slot_x = match layout {
            Layout::IconOnly => w / 2.,
            Layout::Leading => pad + icon / 2.,
            Layout::Trailing => w - pad - icon / 2.,
        };
        self.keep.set(Some((w, (slot_x, h / 2.))));
        bt::button_parts(
            m,
            &bt::Frame {
                origin,
                scale: window.scale_factor(),
                metrics,
                label_widths,
                cap,
                layout,
                ring: false,
            },
        )
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let m = cx.theme().parts.elastic_button.metrics;
        let d = ButtonMetrics::derive(m.base);
        (
            bt::geometry(&m, &cx.theme().parts.elastic_button.tuning),
            bt::geometry(&d, &ButtonTuning::derive(&d)),
        )
    }
    fn checks(&self, parts: &[Part]) -> Vec<String> {
        let find = |name: &str| parts.iter().find(|p| p.name == name && p.opacity > 0.);
        let mut out = Vec::new();
        // The owner's review: the box keeps one width in every phase and the icon slot one centre, to 0.5 px.
        if let (Some(keep), Some(layout_box)) = (self.keep.get(), parts.iter().find(|p| p.name == "box")) {
            let (w, (sx, sy)) = keep;
            let b = layout_box.bounds;
            if (b.size.width - w).abs() >= 0.5 {
                out.push(format!(
                    "button width not constant across phases: {:.1} px, keeps {w:.1}",
                    b.size.width
                ));
            }
            for icon in parts.iter().filter(|p| (p.name == "icon" || p.name == "spinner") && p.opacity > 0.) {
                let c = (
                    icon.bounds.origin.x + icon.bounds.size.width / 2. - b.origin.x,
                    icon.bounds.origin.y + icon.bounds.size.height / 2. - b.origin.y,
                );
                if (c.0 - sx).abs() >= 0.5 || (c.1 - sy).abs() >= 0.5 {
                    out.push(format!(
                        "icon slot centre not constant: {} at ({:.1}, {:.1}), keeps ({sx:.1}, {sy:.1})",
                        icon.name, c.0, c.1
                    ));
                }
            }
        }
        let Some(bg) = find("bg") else {
            return out;
        };
        let b = bg.bounds;
        let (cx, cy) = (b.origin.x + b.size.width / 2., b.origin.y + b.size.height / 2.);
        // Settled items (fully shown) sit on the button's centre lines: icons exactly, label caps within half a px.
        for part in parts.iter().filter(|p| p.opacity >= 1.) {
            let (px_, py) = (
                part.bounds.origin.x + part.bounds.size.width / 2.,
                part.bounds.origin.y + part.bounds.size.height / 2.,
            );
            let (tol, what) = match part.name {
                "icon" | "spinner" => (1e-3, "icon"),
                n if n.starts_with("label") => (0.5, "label cap"),
                _ => continue,
            };
            if (py - cy).abs() > tol {
                out.push(format!("{what} off the centre line by {:+.2} px (y)", py - cy));
            }
            let icon_only = self.row().2 == Layout::IconOnly;
            if icon_only && what == "icon" && (px_ - cx).abs() > tol {
                out.push(format!("icon off-centre by {:+.2} px (x)", px_ - cx));
            }
        }
        // Content inside the fill with at least the side padding: no item crosses the button's edge.
        for part in parts.iter().filter(|p| p.opacity > 0. && (p.name.starts_with("label") || p.name == "icon" || p.name == "spinner")) {
            let p = part.bounds;
            if p.origin.x < b.origin.x - 1e-3 || p.origin.x + p.size.width > b.origin.x + b.size.width + 1e-3 {
                out.push(format!("{} crosses the button's edge", part.name));
            }
        }
        out
    }
    fn script(&self, name: &str, live: &ButtonModel) -> (ButtonModel, Path<ButtonInput>) {
        let mut start = live.clone();
        start.time = 0.;
        start.pointer = bt::Pointer::Away;
        start.hover.x = 0.;
        start.hover.v = 0.;
        start.press.x = 0.;
        start.press.v = 0.;
        // Script name → (phase it starts in, path). Add a row for another motion.
        let (phase, path): (Phase, Path<ButtonInput>) = match name {
            "hover" => (Phase::Idle, vec![(0.1, ButtonInput::Hover(true)), (0.6, ButtonInput::Hover(false))]),
            "tap" => (
                Phase::Idle,
                vec![
                    (0.1, ButtonInput::Hover(true)),
                    (0.2, ButtonInput::Press),
                    (0.32, ButtonInput::Release),
                    (0.8, ButtonInput::Hover(false)),
                ],
            ),
            "press-away" => (
                Phase::Idle,
                vec![(0.1, ButtonInput::Hover(true)), (0.2, ButtonInput::Press), (0.35, ButtonInput::Hover(false))],
            ),
            "publish" => (
                Phase::Idle,
                vec![(0.1, ButtonInput::Phase(Phase::Loading)), (1.7, ButtonInput::Phase(Phase::Done))],
            ),
            "reset" => (Phase::Done, vec![(0.1, ButtonInput::Phase(Phase::Idle))]),
            "cancel" => (
                Phase::Idle,
                vec![(0.1, ButtonInput::Phase(Phase::Loading)), (0.5, ButtonInput::Phase(Phase::Idle))],
            ),
            _ => (Phase::Idle, Vec::new()),
        };
        // At rest in the start phase: settle the swaps by running the model well past them.
        if start.phase != phase {
            start.apply(Timed {
                t: 0.,
                input: ButtonInput::Phase(phase),
            });
            start.advance_to(3.);
        }
        start.time = 0.;
        start.since = 0.;
        start.morph.since = -1.;
        if let bt::Spin::Opening { since, r0, l0 } = start.spin {
            let _ = since;
            start.spin = bt::Spin::Opening { since: -3., r0, l0 };
        }
        (start, path)
    }
    fn value(&self, cx: &App) -> String {
        format!("{:?}", self.state.read(cx).phase())
    }
    fn graphed(&self) -> (&'static str, &'static str) {
        ("bg", "icon")
    }
    fn toggle_disabled(&self, cx: &mut App) {
        self.state.update(cx, |s, cx| {
            s.disabled = !s.disabled;
            cx.notify();
        });
    }
    fn disabled(&self, cx: &App) -> bool {
        self.state.read(cx).disabled
    }
    fn variants(&self) -> &'static [&'static str] {
        &[
            VARIANTS[0].0,
            VARIANTS[1].0,
            VARIANTS[2].0,
            VARIANTS[3].0,
            VARIANTS[4].0,
            VARIANTS[5].0,
            VARIANTS[6].0,
        ]
    }
    fn set_variant(&self, i: usize, cx: &mut App) {
        self.variant.set(i);
        self.state.update(cx, |_, cx| cx.notify());
    }
    fn variant(&self) -> usize {
        self.variant.get()
    }
}
