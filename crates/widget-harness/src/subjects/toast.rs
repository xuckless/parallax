//! The generic toast on the harness: rises from the edge, swipes away with a rubber band, keeps one size.

use parallax::gpui::{AnyElement, App, Entity, IntoElement as _, Pixels, Point, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::feedback::Live;
use parallax::widgets::slider::elastic::{Part, Rule, elastic_font};
use parallax::widgets::theme_feedback::Status;
use parallax::widgets::toast::elastic::{
    self as ts, ElasticToast, ToastInput, ToastMetrics, ToastModel, ToastTuning,
};

use super::feedback::{Widget, boxed};
use crate::subject::{DynSubject, PartsHook, Path};

/// The message on the harness.
const MESSAGE: &str = "Message sent";

pub struct ToastW;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    boxed(ToastW, cx)
}

/// A pointer drag along the card: presses at `x0`, moves at 120 Hz to `x1` by `t1`, lets go.
fn drag(t0: f64, t1: f64, x0: f32, x1: f32, release: bool) -> Path<ToastInput> {
    let steps = ((t1 - t0) * 120.).round().max(1.) as usize;
    let mut out = vec![(t0, ToastInput::Press(x0))];
    for i in 1..=steps {
        let k = i as f64 / steps as f64;
        out.push((t0 + (t1 - t0) * k, ToastInput::Move(x0 + (x1 - x0) * k as f32)));
    }
    if release {
        out.push((t1, ToastInput::Release));
    }
    out
}

impl Widget for ToastW {
    type M = ToastModel;

    fn name(&self) -> &'static str {
        "Toast"
    }
    fn size(&self) -> (f32, f32) {
        (ToastMetrics::DESIGN.width, ToastMetrics::DESIGN.height)
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("rise", "Rise from the edge"),
            ("hide", "Leave (20% faster)"),
            ("swipe", "Swipe away"),
            ("flick", "Flick away"),
            ("short", "Short swipe, springs home"),
            ("against", "Pull against (rubber band)"),
            ("status", "Status changes"),
            ("interrupt", "Hide mid-rise"),
        ]
    }
    fn start(&self, t: f64) -> ToastModel {
        ToastModel::new(true, t)
    }
    fn element(&self, state: &Entity<Live<ToastModel>>, hook: PartsHook, _cx: &mut App) -> AnyElement {
        ElasticToast::new(state).message(MESSAGE).on_parts(hook).into_any_element()
    }
    fn parts(&self, m: &ToastModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let metrics = cx.theme().parts.elastic_toast.metrics;
        let font = elastic_font(window, cx);
        let text_width = super::text_width(window, &font, MESSAGE, metrics.base.font);
        ts::toast_parts(m, &ts::Frame { origin, text_width, ring: false, cap: parallax::widgets::feedback::cap_height(window, cx, metrics.base.font), scale: window.scale_factor(), metrics: metrics.hugging(text_width) })
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let t = cx.theme().parts.elastic_toast;
        let d = ToastMetrics::derive(t.metrics.base);
        (ts::geometry(&t.metrics, &t.tuning), ts::geometry(&d, &ToastTuning::derive(&d)))
    }
    fn applies(rule: &Rule, m: &ToastModel) -> bool {
        ts::applies(rule, m)
    }
    fn script(&self, name: &str, _live: &ToastModel) -> (ToastModel, Path<ToastInput>) {
        // Name → (starts shown, inputs); x is px across the card (344 wide, so 200 is past the 0.4 threshold).
        let (shown, path) = match name {
            "rise" => (false, vec![(0.2, ToastInput::Show)]),
            "hide" => (true, vec![(0.2, ToastInput::Hide)]),
            "swipe" => (true, drag(0.2, 0.6, 20., 220., true)),
            "flick" => (true, drag(0.2, 0.26, 20., 90., true)),
            "short" => (true, drag(0.2, 0.7, 20., 100., true)),
            "against" => (true, drag(0.2, 0.7, 200., 20., true)),
            "status" => (
                true,
                vec![(0.2, ToastInput::Status(Status::Success)), (0.8, ToastInput::Status(Status::Danger)), (1.4, ToastInput::Status(Status::Info))],
            ),
            "interrupt" => (false, vec![(0.2, ToastInput::Show), (0.3, ToastInput::Hide), (0.4, ToastInput::Show)]),
            _ => (true, Vec::new()),
        };
        (ToastModel::new(shown, 0.), path)
    }
    fn released(m: ToastModel) -> ToastModel {
        let mut m = m;
        if matches!(m.phase, ts::Phase::Held { .. }) {
            m.phase = ts::Phase::Rest;
        }
        m
    }
}
