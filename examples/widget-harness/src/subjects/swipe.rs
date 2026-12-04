//! The generic swipe actions on the harness.

use parallax::widgets::containers::kit::elastic_font;
use parallax::widgets::containers::swipe::{self as sw, ElasticSwipe, SwipeIn, SwipeMetrics, SwipeModel, SwipeTuning};
use parallax::gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, ParentElement as _, Pixels, Point, SharedString, Styled as _, Window, div, px};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::containers::kit::{Act, ContainerState, Motion as _, Part, Ptr, Rule, When};

use parallax::widgets::containers::kit::Row;
use super::container::{self, Spec, path};
use crate::subject::{DynSubject, PartsHook, Path};

const TITLE: &str = "Message from Ada";

pub struct Swipe;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    container::boxed::<Swipe>(cx)
}

impl Spec for Swipe {
    type M = SwipeModel;
    const NAME: &'static str = "Swipe";
    const SIZE: (f32, f32) = (320., 44.);
    const SCRIPTS: &'static [(&'static str, &'static str)] = &[
        ("open", "Quick swipe open"),
        ("short", "Short drag, shuts"),
        ("slow", "Slow drag past half"),
        ("past", "Past the end"),
        ("close", "Close from open"),
    ];
        const ROWS: &'static [Row<SwipeModel>] = &[
        ("settle k", |m| m.tuning.axis.settle.0, |m, v| m.tuning.axis.settle.0 = v, 20.),
        ("settle c", |m| m.tuning.axis.settle.1, |m, v| m.tuning.axis.settle.1 = v, 1.),
        ("exit k", |m| m.tuning.axis.exit.0, |m, v| m.tuning.axis.exit.0 = v, 20.),
        ("exit c", |m| m.tuning.axis.exit.1, |m, v| m.tuning.axis.exit.1 = v, 1.),
        ("fling drag", |m| m.tuning.axis.drag, |m, v| m.tuning.axis.drag = v, 0.1),
        ("rubber band", |m| m.tuning.axis.band, |m, v| m.tuning.axis.band = v, 4.),
        ("label k", |m| m.tuning.reveal.0, |m, v| m.tuning.reveal.0 = v, 20.),
    ];
    fn copy_tuning(from: &SwipeModel, to: &mut SwipeModel) {
        to.tuning = from.tuning;
    }
    const GRAPHED: (&'static str, &'static str) = ("row", "action-b");
    fn model(_cx: &App) -> SwipeModel {
        SwipeModel::new(SwipeMetrics::DESIGN, 2, 0.)
    }
    fn element(state: &Entity<ContainerState<SwipeModel>>, hook: PartsHook, tuned: &SwipeModel, _cx: &mut App) -> AnyElement {
        ElasticSwipe::new(state, TITLE, [SharedString::from("Pin"), SharedString::from("Delete")]).tuning(tuned.tuning).on_parts(hook).into_any_element()
    }
    fn parts(m: &SwipeModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let metrics = cx.theme().parts.containers.swipe.metrics;
        let font = elastic_font(window, cx);
        let w = super::text_width(window, &font, TITLE, metrics.font);
        sw::swipe_parts(m, (f32::from(origin.x), f32::from(origin.y)), window.scale_factor(), w)
    }
    fn rules(cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let m = cx.theme().parts.containers.swipe.metrics;
        let d = SwipeMetrics::derive(m.base, m.width);
        (sw::geometry(&m, &SwipeTuning::derive(&m)), sw::geometry(&d, &SwipeTuning::derive(&d)))
    }
        fn applies(rule: &Rule, m: &SwipeModel) -> bool {
        let rest = !m.moving();
        match rule.when {
            When::RestAtMin => rest && m.axis.pos.x == 0.,
            When::RestAtMax => rest && m.axis.pos.x == -m.metrics.reach(m.n),
            When::Always => true,
            When::Rest => rest,
            When::Shown | When::Spec => false,
        }
    }
    fn script(name: &str, live: &SwipeModel) -> (SwipeModel, Path<Act<SwipeIn>>) {
        let mut start = SwipeModel::new(live.metrics, 2, 0.);
        start.tuning = live.tuning;
        if name == "close" {
            start.axis.pos.x = -start.metrics.reach(2);
            start.reveal.x = 1.;
        }
        let p = match name {
            "open" => path::drag(0.1, 0.2, (280., 22.), (160., 22.), 0.),
            "short" => path::drag(0.1, 0.4, (280., 22.), (250., 22.), 0.1),
            "slow" => path::drag(0.1, 0.8, (280., 22.), (180., 22.), 0.1),
            "past" => path::drag(0.1, 0.5, (300., 22.), (20., 22.), 0.2),
            "close" => path::drag(0.1, 0.25, (100., 22.), (240., 22.), 0.),
            _ => Vec::new(),
        };
        (start, p)
    }
}
