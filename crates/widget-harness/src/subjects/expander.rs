//! The generic expander on the harness.

use parallax::widgets::containers::expander::{self as e, ElasticExpander, ExpanderIn, ExpanderMetrics, ExpanderModel, ExpanderTuning};
use parallax::gpui::{AnyElement, App, Entity, IntoElement as _, ParentElement as _, Pixels, Point, Styled as _, Window, div, px};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::containers::kit::{Act, ContainerState, Part, Rule, elastic_font};

use parallax::widgets::containers::kit::Row;
use super::container::{self, Spec, path};
use crate::subject::{DynSubject, PartsHook, Path};

const TITLE: &str = "Details";
const CONTENT: f32 = 96.;

pub struct Expander;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    container::boxed::<Expander>(cx)
}

impl Spec for Expander {
    type M = ExpanderModel;
    const NAME: &'static str = "Expander";
    const SIZE: (f32, f32) = (320., 44. + CONTENT);
    const SCRIPTS: &'static [(&'static str, &'static str)] = &[("open", "Open"), ("close", "Close"), ("interrupt", "Interrupted"), ("press", "Press header")];
        const ROWS: &'static [Row<ExpanderModel>] = &[
        ("open k", |m| m.tuning.open.0, |m, v| m.tuning.open.0 = v, 20.),
        ("open c", |m| m.tuning.open.1, |m, v| m.tuning.open.1 = v, 1.),
        ("close k", |m| m.tuning.close.0, |m, v| m.tuning.close.0 = v, 20.),
        ("close c", |m| m.tuning.close.1, |m, v| m.tuning.close.1 = v, 1.),
        ("chevron k", |m| m.tuning.turn.0, |m, v| m.tuning.turn.0 = v, 20.),
        ("chevron close k", |m| m.tuning.turn_close.0, |m, v| m.tuning.turn_close.0 = v, 20.),
        ("press k", |m| m.tuning.press.0, |m, v| m.tuning.press.0 = v, 20.),
    ];
    fn copy_tuning(from: &ExpanderModel, to: &mut ExpanderModel) {
        to.tuning = from.tuning;
    }
    const GRAPHED: (&'static str, &'static str) = ("content", "chevron");
    fn model(_cx: &App) -> ExpanderModel {
        ExpanderModel::new(false, 0.)
    }
    fn element(state: &Entity<ContainerState<ExpanderModel>>, hook: PartsHook, tuned: &ExpanderModel, cx: &mut App) -> AnyElement {
        let well = cx.theme().colors.secondary;
        let (corners, m) = (cx.theme().radius, cx.theme().parts.containers.expander.metrics);
        let inner = corners.within(corners.softened(px(m.radius)), px(m.pad));
        ElasticExpander::new(state, TITLE, CONTENT)
            .tuning(tuned.tuning).on_parts(hook)
            .child(div().size_full().rounded(inner).corner_shape(corners.shape).bg(well))
            .into_any_element()
    }
    fn parts(m: &ExpanderModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let metrics = cx.theme().parts.containers.expander.metrics;
        let font = elastic_font(window, cx);
        let w = super::text_width(window, &font, TITLE, metrics.font);
        let mut m = m.clone();
        m.metrics = metrics;
        e::expander_parts(&m, (f32::from(origin.x), f32::from(origin.y)), 320., CONTENT, w, window.scale_factor())
    }
    fn rules(cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let m = cx.theme().parts.containers.expander.metrics;
        let d = ExpanderMetrics::derive(m.base);
        (e::geometry(&m, &ExpanderTuning::derive(&m)), e::geometry(&d, &ExpanderTuning::derive(&d)))
    }
    fn script(name: &str, live: &ExpanderModel) -> (ExpanderModel, Path<Act<ExpanderIn>>) {
        let mut start = ExpanderModel::new(name == "close", 0.);
        start.tuning = live.tuning;
        let p = match name {
            "open" | "close" => vec![(0.1, Act::Own(ExpanderIn::Toggle))],
            "interrupt" => vec![(0.1, Act::Own(ExpanderIn::Toggle)), (0.22, Act::Own(ExpanderIn::Toggle))],
            "press" => path::tap(0.1, 0.25, (160., 22.)),
            _ => Vec::new(),
        };
        (start, p)
    }
}
