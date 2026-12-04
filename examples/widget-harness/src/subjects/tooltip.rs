//! The generic tooltip on the harness: a stand-in anchor, the tip grows out of it after the delay.

use parallax::gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, ParentElement as _, Pixels, Point, Styled as _, Window, div, point, px};
use parallax::widgets::button::elastic::{ElasticButton, ElasticButtonState, Icon, Variant};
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

/// The anchor is the Button's icon-only variant with the `info` icon.
pub struct TooltipW {
    button: Entity<ElasticButtonState>,
}

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    {
    let button = cx.new(|cx| ElasticButtonState::new(Icon::Dot, cx));
    boxed(TooltipW { button }, cx)
}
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
        // The anchor: an icon-only Button with the `info` icon, placed under the tip's room, centred in the stage.
        let anchor = ElasticButton::new(&self.button, "More information")
            .icon_only_named("info")
            .variant(Variant::Secondary);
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
        tp::tooltip_parts(m, &tp::Frame { origin: anchor, text_width, lines: 1, placement: tp::Placement::Top, arrow: true, cap: parallax::widgets::feedback::cap_height(window, cx, metrics.base.font), scale: window.scale_factor(), metrics })
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let t = cx.theme().parts.elastic_tooltip;
        let d = TooltipMetrics::derive(t.metrics.base);
        (tp::geometry(&t.metrics, &t.tuning), tp::geometry(&d, &TooltipTuning::derive(&d)))
    }
    fn checks(&self, parts: &[Part]) -> Vec<String> {
        // The tip never overlaps the anchor, and so never the pointer resting on it (the anchor's centre).
        let get = |n: &str| parts.iter().find(|p| p.name == n && p.opacity > 0.).map(|p| p.bounds);
        let (Some(tip), Some(anchor)) = (get("tip"), get("anchor")) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if tip.intersects(&anchor) {
            out.push("tip never overlaps anchor or pointer: the tip covers the anchor".to_string());
        }
        let centre = parallax::gpui::point(anchor.origin.x + anchor.size.width / 2., anchor.origin.y + anchor.size.height / 2.);
        if tip.contains(&centre) {
            out.push("tip never overlaps anchor or pointer: the pointer is under the tip".to_string());
        }
        out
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
