//! The generic virtual list on the harness.

use parallax::widgets::containers::kit::{Base, elastic_font};
use parallax::widgets::containers::scroll::{ScrollIn, ScrollModel, ScrollTuning};
use parallax::widgets::containers::virtual_list::{self as v, ElasticVirtualList, VirtualMetrics};
use parallax::gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, ParentElement as _, Pixels, Point, SharedString, Styled as _, Window, div, px};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::containers::kit::{Act, ContainerState, Motion as _, Part, Ptr, Rule, When};

use parallax::widgets::containers::kit::Row;
use super::container::{self, Spec, path};
use crate::subject::{DynSubject, PartsHook, Path};

const N: usize = 10_000;

pub struct VirtualList;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    container::boxed::<VirtualList>(cx)
}

fn metrics() -> VirtualMetrics {
    VirtualMetrics::derive(Base::DEFAULT, 240., N)
}

impl Spec for VirtualList {
    type M = ScrollModel;
    const NAME: &'static str = "Virtual list";
    const SIZE: (f32, f32) = (320., 240.);
    const SCRIPTS: &'static [(&'static str, &'static str)] = &[("fling", "Drag and fling"), ("over-top", "Overscroll at the top"), ("wheel", "Wheel")];
        const ROWS: &'static [Row<ScrollModel>] = super::scroll::Scroll::ROWS;
    fn copy_tuning(from: &ScrollModel, to: &mut ScrollModel) {
        to.tuning = from.tuning;
    }
    const GRAPHED: (&'static str, &'static str) = ("thumb", "row-a");
    fn model(_cx: &App) -> ScrollModel {
        ScrollModel::new(metrics().scroll, 0.)
    }
    fn element(state: &Entity<ContainerState<ScrollModel>>, hook: PartsHook, tuned: &ScrollModel, _cx: &mut App) -> AnyElement {
        ElasticVirtualList::new(state, metrics(), |i, cx| {
            let c = cx.theme().colors;
            div()
                .size_full()
                .rounded(px(8.))
                .bg(c.surface)
                .px(px(12.))
                .flex()
                .items_center()
                .text_color(c.foreground)
                .child(SharedString::from(format!("Row {i}")))
                .into_any_element()
        })
        .tuning(tuned.tuning).on_parts(hook)
        .into_any_element()
    }
    fn parts(m: &ScrollModel, origin: Point<Pixels>, window: &Window, _cx: &App) -> Vec<Part> {
        v::virtual_parts(m, &metrics(), (f32::from(origin.x), f32::from(origin.y)), window.scale_factor())
    }
    fn rules(cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let _ = elastic_font;
        let m = metrics();
        let d = VirtualMetrics::derive(m.scroll.base, m.scroll.view_h, N);
        let t = cx.theme().parts.containers.scroll.tuning;
        (v::geometry(&m, &t), v::geometry(&d, &ScrollTuning::derive(&d.scroll)))
    }
    fn applies(rule: &Rule, m: &ScrollModel) -> bool {
        super::scroll::Scroll::applies(rule, m)
    }
    fn script(name: &str, live: &ScrollModel) -> (ScrollModel, Path<Act<ScrollIn>>) {
        let mut start = ScrollModel::new(live.metrics, 0.);
        start.tuning = live.tuning;
        let p = match name {
            "fling" => path::drag(0.1, 0.2, (160., 220.), (160., 40.), 0.),
            "over-top" => path::drag(0.1, 0.4, (160., 60.), (160., 200.), 0.3),
            "wheel" => (0..4).map(|i| (0.1 + 0.1 * f64::from(i), Act::Ptr(Ptr::Wheel(0., -92.)))).collect(),
            _ => Vec::new(),
        };
        (start, p)
    }
}
