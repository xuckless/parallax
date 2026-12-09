//! The generic carousel on the harness.

use parallax::widgets::containers::carousel::{self as c, CarouselIn, CarouselMetrics, CarouselModel, CarouselTuning, ElasticCarousel};
use parallax::gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, ParentElement as _, Pixels, Point, SharedString, Styled as _, Window, div, px};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::containers::kit::{Act, ContainerState, Motion as _, Part, Ptr, Rule, When};

use parallax::widgets::containers::kit::Row;
use super::container::{self, Spec, path};
use crate::subject::{DynSubject, PartsHook, Path};

const PAGES: usize = 4;

pub struct Carousel;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    container::boxed::<Carousel>(cx)
}

impl Spec for Carousel {
    type M = CarouselModel;
    const NAME: &'static str = "Carousel";
    const SIZE: (f32, f32) = (320., 160. + 44.);
    const SCRIPTS: &'static [(&'static str, &'static str)] = &[
        ("swipe-next", "Quick swipe to next"),
        ("drag-back", "Short drag, snaps back"),
        ("drag-slow", "Slow drag past half"),
        ("past-start", "Past the first page"),
                        ("key", "Key to next"),
        ("fling-far", "Hard fling (one page only)"),
        ("fling-flick", "Short fast flick"),
        ("dot-1", "Click dot 2"),
        ("dot-3", "Click dot 4"),
    ];
        const ROWS: &'static [Row<CarouselModel>] = &[
        ("settle k", |m| m.tuning.axis.settle.0, |m, v| m.tuning.axis.settle.0 = v, 20.),
        ("settle c", |m| m.tuning.axis.settle.1, |m, v| m.tuning.axis.settle.1 = v, 1.),
        ("exit k", |m| m.tuning.axis.exit.0, |m, v| m.tuning.axis.exit.0 = v, 20.),
        ("exit c", |m| m.tuning.axis.exit.1, |m, v| m.tuning.axis.exit.1 = v, 1.),
        ("fling drag", |m| m.tuning.axis.drag, |m, v| m.tuning.axis.drag = v, 0.1),
        ("fling min", |m| m.tuning.fling_min, |m, v| m.tuning.fling_min = v, 25.),
        ("tail k", |m| m.tuning.tail.0, |m, v| m.tuning.tail.0 = v, 20.),
        ("rubber band", |m| m.tuning.axis.band, |m, v| m.tuning.axis.band = v, 4.),
    ];
    fn copy_tuning(from: &CarouselModel, to: &mut CarouselModel) {
        to.tuning = from.tuning;
    }
    const GRAPHED: (&'static str, &'static str) = ("page-a", "marker");
    fn model(_cx: &App) -> CarouselModel {
        CarouselModel::new(CarouselMetrics::DESIGN, PAGES, 0.)
    }
    fn element(state: &Entity<ContainerState<CarouselModel>>, hook: PartsHook, tuned: &CarouselModel, cx: &mut App) -> AnyElement {
        let col = cx.theme().colors;
        let mut e = ElasticCarousel::new(state).tuning(tuned.tuning).on_parts(hook);
        for fill in [col.primary, col.secondary, col.accent, col.muted] {
            e = e.child(div().size_full().rounded(px(16.)).bg(fill));
        }
        e.into_any_element()
    }
    fn parts(m: &CarouselModel, origin: Point<Pixels>, window: &Window, _cx: &App) -> Vec<Part> {
        c::carousel_parts(m, (f32::from(origin.x), f32::from(origin.y)), window.scale_factor())
    }
    fn rules(cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let m = cx.theme().parts.containers.carousel.metrics;
        let d = CarouselMetrics::derive(m.base, m.view_w, m.view_h);
        (c::geometry(&m, &CarouselTuning::derive(&m)), c::geometry(&d, &CarouselTuning::derive(&d)))
    }
    fn applies(rule: &Rule, m: &CarouselModel) -> bool {
        let rest = !m.moving();
        match rule.when {
            When::RestAtMin => rest && m.at() == 0.,
            When::Always => true,
            When::Rest | When::RestAtMax => rest,
            When::Shown | When::Spec => false,
        }
    }
    fn script(name: &str, live: &CarouselModel) -> (CarouselModel, Path<Act<CarouselIn>>) {
        let mut start = CarouselModel::new(live.metrics, PAGES, 0.);
        start.tuning = live.tuning;
        let p = match name {
            "swipe-next" => path::drag(0.1, 0.2, (280., 80.), (200., 80.), 0.),
            "drag-back" => path::drag(0.1, 0.4, (200., 80.), (170., 80.), 0.1),
            "drag-slow" => path::drag(0.1, 0.8, (260., 80.), (60., 80.), 0.1),
            "past-start" => path::drag(0.1, 0.4, (100., 80.), (260., 80.), 0.2),
                        "fling-far" => path::drag(0.1, 0.14, (300., 80.), (20., 80.), 0.),
            "fling-flick" => path::drag(0.1, 0.12, (200., 80.), (160., 80.), 0.),
            "key" => vec![(0.1, Act::Own(CarouselIn::Go(1)))],
            // Dot k's 44 px slot: its centre is (320 − 4·44)/2 + 44k + 22 along, 160 + 22 down.
            "dot-1" => path::tap(0.1, 0.18, (138., 182.)),
            "dot-3" => path::tap(0.1, 0.18, (226., 182.)),
            _ => Vec::new(),
        };
        (start, p)
    }
}
