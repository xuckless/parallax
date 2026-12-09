//! The generic list on the harness.

use parallax::widgets::containers::list::{self as l, ElasticList, ListIn, ListMetrics, ListModel, ListTuning};
use parallax::gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, ParentElement as _, Pixels, Point, SharedString, Styled as _, Window, div, px};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::containers::kit::{Act, ContainerState, Motion as _, Part, Rule, elastic_font};

use parallax::widgets::containers::kit::Row;
use super::container::{self, Spec, path};
use crate::subject::{DynSubject, PartsHook, Path};

const ITEMS: [(&str, &str); 5] = [("Inbox", "12"), ("Drafts", "3"), ("Sent", ""), ("Archive", "204"), ("Trash", "")];

pub struct List;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    container::boxed::<List>(cx)
}

impl Spec for List {
    type M = ListModel;
    const NAME: &'static str = "List";
    const SIZE: (f32, f32) = (320., 240.);
    const SCRIPTS: &'static [(&'static str, &'static str)] = &[("select", "Select row 3"), ("hover", "Hover across"), ("keys", "Arrow keys"), ("interrupt", "Interrupted")];
        const ROWS: &'static [Row<ListModel>] = &[
        ("select k", |m| m.tuning.select.0, |m, v| m.tuning.select.0 = v, 20.),
        ("select c", |m| m.tuning.select.1, |m, v| m.tuning.select.1 = v, 1.),
        ("hover k", |m| m.tuning.hover.0, |m, v| m.tuning.hover.0 = v, 20.),
        ("hover c", |m| m.tuning.hover.1, |m, v| m.tuning.hover.1 = v, 1.),
        ("presence k", |m| m.tuning.presence.0, |m, v| m.tuning.presence.0 = v, 20.),
    ];
    fn copy_tuning(from: &ListModel, to: &mut ListModel) {
        to.tuning = from.tuning;
    }
    const GRAPHED: (&'static str, &'static str) = ("highlight", "hover");
    fn model(_cx: &App) -> ListModel {
        ListModel::new(ITEMS.len(), 0, 0.)
    }
    fn element(state: &Entity<ContainerState<ListModel>>, hook: PartsHook, tuned: &ListModel, _cx: &mut App) -> AnyElement {
        let items = ITEMS.iter().map(|(a, b)| (SharedString::from(*a), SharedString::from(*b))).collect();
        ElasticList::new(state, items).tuning(tuned.tuning).on_parts(hook).into_any_element()
    }
    fn parts(m: &ListModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let metrics = cx.theme().parts.containers.list.metrics;
        let font = elastic_font(window, cx);
        let w = super::text_width(window, &font, ITEMS[0].0, metrics.font);
        let mut m = m.clone();
        m.metrics = metrics;
        l::list_parts(&m, (f32::from(origin.x), f32::from(origin.y)), 320., window.scale_factor(), w)
    }
    fn rules(cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let m = cx.theme().parts.containers.list.metrics;
        let d = ListMetrics::derive(m.base);
        (l::geometry(&m, &ListTuning::derive(&m)), l::geometry(&d, &ListTuning::derive(&d)))
    }
    fn script(name: &str, live: &ListModel) -> (ListModel, Path<Act<ListIn>>) {
        let mut start = ListModel::new(ITEMS.len(), 0, 0.);
        start.tuning = live.tuning;
        let row = |i: f32| 8. + i * 46. + 22.;
        let at = |t: f64, i: f32| (t, Act::Ptr(parallax::widgets::containers::kit::Ptr::Move(160., row(i))));
        let p = match name {
            "select" => path::tap(0.1, 0.2, (160., row(3.))),
            "hover" => vec![at(0.1, 1.), at(0.3, 1.), at(0.45, 2.), at(0.6, 4.), (0.9, Act::Ptr(parallax::widgets::containers::kit::Ptr::Leave))],
            "keys" => vec![(0.1, Act::Own(ListIn::Step(1))), (0.4, Act::Own(ListIn::Step(1))), (0.7, Act::Own(ListIn::Step(-1)))],
            "interrupt" => [path::tap(0.1, 0.15, (160., row(4.))), path::tap(0.25, 0.3, (160., row(1.)))].concat(),
            _ => Vec::new(),
        };
        (start, p)
    }
}
