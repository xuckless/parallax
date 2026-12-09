//! The generic skeleton on the harness: the pulse, and the melt when the content arrives.

use parallax::gpui::{AnyElement, App, Entity, IntoElement as _, Pixels, Point, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::feedback::Live;
use parallax::widgets::skeleton::elastic::{
    self as sk, ElasticSkeleton, SkeletonInput, SkeletonMetrics, SkeletonModel, SkeletonTuning,
};
use parallax::widgets::slider::elastic::{Part, Rule};

use super::feedback::{Widget, boxed};
use crate::subject::{DynSubject, PartsHook, Path};

/// The row's width on the stage, logical px.
const WIDTH: f32 = 280.;

pub struct SkeletonW;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    boxed(SkeletonW, cx)
}

impl Widget for SkeletonW {
    type M = SkeletonModel;

    fn name(&self) -> &'static str {
        "Skeleton"
    }
    fn size(&self) -> (f32, f32) {
        (WIDTH, SkeletonMetrics::DESIGN.avatar)
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        &[("loaded", "Content arrives"), ("again", "Loading again"), ("interrupt", "Interrupted")]
    }
    fn start(&self, t: f64) -> SkeletonModel {
        SkeletonModel::new(t)
    }
    fn element(&self, state: &Entity<Live<SkeletonModel>>, hook: PartsHook, _cx: &mut App) -> AnyElement {
        ElasticSkeleton::new(state, WIDTH).on_parts(hook).into_any_element()
    }
    fn parts(&self, m: &SkeletonModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let metrics = cx.theme().parts.elastic_skeleton.metrics;
        sk::skeleton_parts(m, &sk::Frame { origin, width: WIDTH, scale: window.scale_factor(), metrics })
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let t = cx.theme().parts.elastic_skeleton;
        let d = SkeletonMetrics::derive(t.metrics.base);
        (sk::geometry(&t.metrics, &t.tuning), sk::geometry(&d, &SkeletonTuning::derive(&d)))
    }
    fn applies(rule: &Rule, m: &SkeletonModel) -> bool {
        sk::applies(rule, m)
    }
    fn script(&self, name: &str, _live: &SkeletonModel) -> (SkeletonModel, Path<SkeletonInput>) {
        match name {
            "loaded" => (SkeletonModel::at(false, 0.), vec![(1.2, SkeletonInput::Loaded(true))]),
            "again" => (SkeletonModel::at(true, 0.), vec![(0.2, SkeletonInput::Loaded(false))]),
            "interrupt" => (
                SkeletonModel::at(false, 0.),
                vec![(0.4, SkeletonInput::Loaded(true)), (0.52, SkeletonInput::Loaded(false))],
            ),
            _ => (SkeletonModel::at(false, 0.), Vec::new()),
        }
    }
}
