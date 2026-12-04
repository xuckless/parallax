//! The generic tooltip on the harness: a stand-in anchor, the tip grows out of it after the delay.

use parallax::gpui::{AnyElement, App, Entity, IntoElement as _, ParentElement as _, Pixels, Point, Styled as _, Window, div, point, px};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::feedback::Live;
use parallax::widgets::slider::elastic::{Part, Rule, elastic_font};
use parallax::widgets::tooltip::elastic::{
    self as tp, ElasticTooltip, TooltipInput, TooltipMetrics, TooltipModel, TooltipTuning,
};

use super::feedback::{Widget, boxed};
use crate::subject::{DynSubject, PartsHook, Path};

/// The tip's text on the harness.
const TEXT: &str = "Save changes";

pub struct TooltipW;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    boxed(TooltipW, cx)
}

impl Widget for TooltipW {
    type M = TooltipModel;

    fn name(&self) -> &'static str {
        "Tooltip"
    }
    fn size(&self) -> (f32, f32) {
        // The tip's room above the anchor, then the anchor; wide enough for the tip.
        (120., TooltipMetrics::DESIGN.room() + TooltipMetrics::DESIGN.anchor)
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("hover", "Hover, wait, leave"),
            ("pass", "Pointer passes by (no tip)"),
            ("focus", "Keyboard focus"),
            ("escape", "Escape while open"),
            ("interrupt", "Leave mid-grow"),
        ]
    }
    fn start(&self, t: f64) -> TooltipModel {
        TooltipModel::new(t)
    }
    fn element(&self, state: &Entity<Live<TooltipModel>>, hook: PartsHook, cx: &mut App) -> AnyElement {
        let m = cx.theme().parts.elastic_tooltip.metrics;
        // The stand-in anchor, placed under the tip's room, centred in the stage.
        let anchor = div().size(px(m.anchor)).rounded(px(8.)).bg(cx.theme().colors.secondary);
        div()
            .w(px(120.))
            .pt(px(m.room()))
            .flex()
            .justify_center()
            .child(ElasticTooltip::new(state, anchor).text(TEXT).on_parts(hook))
            .into_any_element()
    }
    fn parts(&self, m: &TooltipModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let metrics = cx.theme().parts.elastic_tooltip.metrics;
        let font = elastic_font(window, cx);
        let text_width = super::text_width(window, &font, TEXT, metrics.base.font);
        // The anchor is centred in the 120 px stage, under the tip's room.
        let anchor = point(origin.x + px((120. - metrics.anchor) / 2.), origin.y + px(metrics.room()));
        tp::tooltip_parts(m, &tp::Frame { origin: anchor, text_width, cap: parallax::widgets::feedback::cap_height(window, cx, metrics.base.font), scale: window.scale_factor(), metrics })
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let t = cx.theme().parts.elastic_tooltip;
        let d = TooltipMetrics::derive(t.metrics.base);
        (tp::geometry(&t.metrics, &t.tuning), tp::geometry(&d, &TooltipTuning::derive(&d)))
    }
    fn applies(rule: &Rule, m: &TooltipModel) -> bool {
        tp::applies(rule, m)
    }
    fn script(&self, name: &str, _live: &TooltipModel) -> (TooltipModel, Path<TooltipInput>) {
        let path = match name {
            "hover" => vec![(0.2, TooltipInput::Hover(true)), (1.4, TooltipInput::Hover(false))],
            "pass" => vec![(0.2, TooltipInput::Hover(true)), (0.35, TooltipInput::Hover(false))],
            "focus" => vec![(0.2, TooltipInput::Focus(true)), (1., TooltipInput::Focus(false))],
            "escape" => vec![(0.2, TooltipInput::Hover(true)), (1., TooltipInput::Dismiss), (1.6, TooltipInput::Hover(false))],
            "interrupt" => vec![(0.2, TooltipInput::Hover(true)), (0.78, TooltipInput::Hover(false))],
            _ => Vec::new(),
        };
        (TooltipModel::new(0.), path)
    }
}
