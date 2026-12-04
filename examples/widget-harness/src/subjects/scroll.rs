//! The generic scroll view and scrollbar on the harness.

use parallax::widgets::containers::scroll::{self as s, ElasticScroll, ScrollIn, ScrollMetrics, ScrollModel, ScrollTuning};
use parallax::gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, ParentElement as _, Pixels, Point, SharedString, Styled as _, Window, div, px};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::containers::kit::{Act, ContainerState, Motion as _, Part, Ptr, Rule, When};

use parallax::widgets::containers::kit::Row;
use super::container::{self, Spec, path};
use crate::subject::{DynSubject, PartsHook, Path};

pub struct Scroll;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    container::boxed::<Scroll>(cx)
}

impl Spec for Scroll {
    type M = ScrollModel;
    const NAME: &'static str = "Scroll";
    const SIZE: (f32, f32) = (320., 240.);
    const SCRIPTS: &'static [(&'static str, &'static str)] = &[
        ("fling", "Drag and fling"),
        ("over-top", "Overscroll at the top"),
        ("over-end", "Overscroll at the end"),
        ("wheel", "Wheel"),
        ("thumb-hover", "Hover the thumb"),
        ("thumb-drag", "Drag the thumb"),
        ("interrupt", "Fling, caught"),
    ];
        const ROWS: &'static [Row<ScrollModel>] = &[
        ("settle k", |m| m.tuning.axis.settle.0, |m, v| m.tuning.axis.settle.0 = v, 20.),
        ("settle c", |m| m.tuning.axis.settle.1, |m, v| m.tuning.axis.settle.1 = v, 1.),
        ("exit k", |m| m.tuning.axis.exit.0, |m, v| m.tuning.axis.exit.0 = v, 20.),
        ("exit c", |m| m.tuning.axis.exit.1, |m, v| m.tuning.axis.exit.1 = v, 1.),
        ("fling drag", |m| m.tuning.axis.drag, |m, v| m.tuning.axis.drag = v, 0.1),
        ("rubber band", |m| m.tuning.axis.band, |m, v| m.tuning.axis.band = v, 4.),
        ("grow k", |m| m.tuning.grow.0, |m, v| m.tuning.grow.0 = v, 20.),
        ("fade k", |m| m.tuning.fade.0, |m, v| m.tuning.fade.0 = v, 20.),
    ];
    fn copy_tuning(from: &ScrollModel, to: &mut ScrollModel) {
        to.tuning = from.tuning;
    }
    const GRAPHED: (&'static str, &'static str) = ("thumb", "content");
    fn model(_cx: &App) -> ScrollModel {
        ScrollModel::new(ScrollMetrics::DESIGN, 0.)
    }
    fn element(state: &Entity<ContainerState<ScrollModel>>, hook: PartsHook, tuned: &ScrollModel, cx: &mut App) -> AnyElement {
        let c = cx.theme().colors;
        let blocks: Vec<AnyElement> = (0..10)
            .map(|i| {
                let fill = if i % 2 == 0 { c.secondary } else { c.muted };
                div().absolute().left(px(16.)).top(px(8. + i as f32 * 80.)).w(px(280.)).h(px(72.)).rounded(px(8.)).bg(fill).into_any_element()
            })
            .collect();
        let mut e = ElasticScroll::new(state).tuning(tuned.tuning).on_parts(hook);
        for b in blocks {
            e = e.child(b);
        }
        e.into_any_element()
    }
    fn parts(m: &ScrollModel, origin: Point<Pixels>, window: &Window, _cx: &App) -> Vec<Part> {
        s::scroll_parts(m, (f32::from(origin.x), f32::from(origin.y)), window.scale_factor())
    }
    fn rules(cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let m = cx.theme().parts.containers.scroll.metrics;
        let d = ScrollMetrics::derive(m.base, m.view_h, m.content_h);
        (s::geometry(&m, &ScrollTuning::derive(&m)), s::geometry(&d, &ScrollTuning::derive(&d)))
    }
    fn applies(rule: &Rule, m: &ScrollModel) -> bool {
        let rest = !m.moving();
        match rule.when {
            When::RestAtMin => rest && m.offset() == 0.,
            When::RestAtMax => rest && m.offset() == m.metrics.range(),
            When::Always => true,
            // The thumb's rest width and radius hold while it is thin (not grown by the pointer).
            When::Rest => rest && m.grow.x == 0.,
            When::Shown | When::Spec => false,
        }
    }
    fn script(name: &str, live: &ScrollModel) -> (ScrollModel, Path<Act<ScrollIn>>) {
        let mut start = ScrollModel::new(live.metrics, 0.);
        start.tuning = live.tuning;
        let wheel = |t: f64, d: f32| (t, Act::Ptr(Ptr::Wheel(0., d)));
        let p = match name {
            "fling" => path::drag(0.1, 0.25, (160., 200.), (160., 60.), 0.),
            "over-top" => path::drag(0.1, 0.4, (160., 60.), (160., 200.), 0.3),
            "over-end" => {
                start.axis.pos.x = -start.metrics.range();
                path::drag(0.1, 0.4, (160., 200.), (160., 60.), 0.3)
            }
            "wheel" => vec![wheel(0.1, -48.), wheel(0.2, -48.), wheel(0.3, -48.)],
            "thumb-hover" => vec![(0.1, Act::Ptr(Ptr::Move(314., 100.))), (0.6, Act::Ptr(Ptr::Leave))],
            "thumb-drag" => {
                let mut p = vec![(0.05, Act::Ptr(Ptr::Move(314., 20.)))];
                p.extend(path::drag(0.2, 0.6, (314., 20.), (314., 140.), 0.1));
                p
            }
            "interrupt" => {
                let mut p = path::drag(0.1, 0.2, (160., 200.), (160., 60.), 0.);
                p.extend(path::tap(0.35, 0.5, (160., 120.)));
                p
            }
            _ => Vec::new(),
        };
        (start, p)
    }
}
