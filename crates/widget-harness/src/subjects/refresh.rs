//! The generic pull-to-refresh on the harness.

use parallax::widgets::containers::refresh::{self as r, ElasticRefresh, RefreshIn, RefreshMetrics, RefreshModel, RefreshTuning};
use parallax::gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, ParentElement as _, Pixels, Point, SharedString, Styled as _, Window, div, px};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::containers::kit::{Act, ContainerState, Motion as _, Part, Ptr, Rule, When};

use parallax::widgets::containers::kit::Row;
use super::container::{self, Spec, path};
use crate::subject::{DynSubject, PartsHook, Path};

pub struct Refresh;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    container::boxed::<Refresh>(cx)
}

impl Spec for Refresh {
    type M = RefreshModel;
    const NAME: &'static str = "Refresh";
    const SIZE: (f32, f32) = (320., 240.);
    const SCRIPTS: &'static [(&'static str, &'static str)] = &[("pull", "Pull, refresh, done"), ("short", "Short pull, cancelled"), ("interrupt", "Re-pull while refreshing")];
        const ROWS: &'static [Row<RefreshModel>] = &[
        ("settle k", |m| m.tuning.axis.settle.0, |m, v| m.tuning.axis.settle.0 = v, 20.),
        ("settle c", |m| m.tuning.axis.settle.1, |m, v| m.tuning.axis.settle.1 = v, 1.),
        ("exit k", |m| m.tuning.axis.exit.0, |m, v| m.tuning.axis.exit.0 = v, 20.),
        ("exit c", |m| m.tuning.axis.exit.1, |m, v| m.tuning.axis.exit.1 = v, 1.),
        ("fling drag", |m| m.tuning.axis.drag, |m, v| m.tuning.axis.drag = v, 0.1),
        ("rubber band", |m| m.tuning.axis.band, |m, v| m.tuning.axis.band = v, 4.),
        ("tick k", |m| m.tuning.tick.0, |m, v| m.tuning.tick.0 = v, 20.),
        ("tick c", |m| m.tuning.tick.1, |m, v| m.tuning.tick.1 = v, 1.),
    ];
    fn copy_tuning(from: &RefreshModel, to: &mut RefreshModel) {
        to.tuning = from.tuning;
    }
    const GRAPHED: (&'static str, &'static str) = ("indicator", "content");
    fn model(_cx: &App) -> RefreshModel {
        RefreshModel::new(RefreshMetrics::DESIGN, 0.)
    }
    fn element(state: &Entity<ContainerState<RefreshModel>>, hook: PartsHook, tuned: &RefreshModel, cx: &mut App) -> AnyElement {
        let c = cx.theme().colors;
        ElasticRefresh::new(state)
            .tuning(tuned.tuning).on_parts(hook)
                        // The list to pull: a hint row, then rows, on a visible sheet.
            .child(
                div()
                    .size_full()
                    .rounded(px(16.))
                    .bg(c.muted)
                    .p(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().h(px(44.)).flex().items_center().px(px(12.)).text_size(px(14.)).text_color(c.muted_foreground).child("Pull down to refresh"))
                    .children((1..=4).map(|i| {
                        div()
                            .h(px(44.))
                            .flex()
                            .items_center()
                            .px(px(12.))
                            .rounded(px(8.))
                            .bg(c.surface)
                            .text_size(px(14.))
                            .text_color(c.foreground)
                            .child(format!("Item {i}"))
                    })),
            )
            .into_any_element()
    }
    fn parts(m: &RefreshModel, origin: Point<Pixels>, window: &Window, _cx: &App) -> Vec<Part> {
        r::refresh_parts(m, (f32::from(origin.x), f32::from(origin.y)), window.scale_factor())
    }
    fn rules(cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let m = cx.theme().parts.containers.refresh.metrics;
        let d = RefreshMetrics::derive(m.base, m.view_w, m.view_h);
        (r::geometry(&m, &RefreshTuning::derive(&m)), r::geometry(&d, &RefreshTuning::derive(&d)))
    }
    fn script(name: &str, live: &RefreshModel) -> (RefreshModel, Path<Act<RefreshIn>>) {
        let mut start = RefreshModel::new(live.metrics, 0.);
        start.tuning = live.tuning;
        let p = match name {
            "pull" => {
                let mut p = path::drag(0.1, 0.5, (160., 20.), (160., 160.), 0.2);
                p.push((2.0, Act::Own(RefreshIn::Finish)));
                p
            }
            "short" => path::drag(0.1, 0.4, (160., 20.), (160., 60.), 0.2),
            "interrupt" => {
                let mut p = path::drag(0.1, 0.5, (160., 20.), (160., 160.), 0.2);
                p.extend(path::drag(1.2, 1.4, (160., 20.), (160., 80.), 0.1));
                p.push((2.4, Act::Own(RefreshIn::Finish)));
                p
            }
            _ => Vec::new(),
        };
        (start, p)
    }
}
