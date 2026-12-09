//! The generic progress bar on the harness; the ring is `progress_ring.rs` over the same model.

use parallax::gpui::{AnyElement, App, Entity, IntoElement as _, Pixels, Point, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::feedback::Live;
use parallax::widgets::progress::elastic::{
    self as pg, ElasticProgress, ProgressInput, ProgressMetrics, ProgressModel, ProgressTuning, Shape,
};
use parallax::widgets::slider::elastic::{Part, Rule};

use super::feedback::{Widget, boxed};
use crate::subject::{DynSubject, PartsHook, Path};

/// The bar's length on the stage, logical px.
const WIDTH: f32 = 240.;

/// A bar or a ring on the harness.
pub struct ProgressW(pub Shape);

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    boxed(ProgressW(Shape::Bar), cx)
}

/// The scripts both shapes share: name → (starting fraction, inputs). Add a row for another motion.
pub fn script(name: &str) -> (f32, Path<ProgressInput>) {
    match name {
        "to-70" => (0.1, vec![(0.2, ProgressInput::Set(0.7))]),
        "steps" => (0., vec![(0.2, ProgressInput::Set(0.25)), (0.7, ProgressInput::Set(0.5)), (1.2, ProgressInput::Set(0.75))]),
        "interrupt" => (0.1, vec![(0.2, ProgressInput::Set(0.9)), (0.4, ProgressInput::Set(0.3))]),
        "complete" => (0.6, vec![(0.2, ProgressInput::Set(1.))]),
        "reset" => (1., vec![(0.2, ProgressInput::Set(0.))]),
        _ => (0., Vec::new()),
    }
}

/// The scripts' names and buttons.
pub const SCRIPTS: &[(&str, &str)] = &[
    ("to-70", "10% to 70%"),
    ("steps", "Steps"),
    ("interrupt", "Interrupted"),
    ("complete", "Complete"),
    ("reset", "Back to 0"),
];

impl Widget for ProgressW {
    type M = ProgressModel;

    fn name(&self) -> &'static str {
        match self.0 {
            Shape::Bar => "Progress",
            Shape::Ring => "Progress ring",
        }
    }
    fn size(&self) -> (f32, f32) {
        match self.0 {
            Shape::Bar => (WIDTH, ProgressMetrics::DESIGN.thickness),
            Shape::Ring => (ProgressMetrics::DESIGN.ring, ProgressMetrics::DESIGN.ring),
        }
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        SCRIPTS
    }
    fn start(&self, t: f64) -> ProgressModel {
        ProgressModel::new(0.4, t)
    }
    fn element(&self, state: &Entity<Live<ProgressModel>>, hook: PartsHook, _cx: &mut App) -> AnyElement {
        match self.0 {
            Shape::Bar => ElasticProgress::bar(state, WIDTH),
            Shape::Ring => ElasticProgress::ring(state),
        }
        .on_parts(hook)
        .into_any_element()
    }
    fn parts(&self, m: &ProgressModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let metrics = cx.theme().parts.elastic_progress.metrics;
        pg::progress_parts(m, &pg::Frame { shape: self.0, origin, width: WIDTH, scale: window.scale_factor(), metrics })
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let t = cx.theme().parts.elastic_progress;
        let d = ProgressMetrics::derive(t.metrics.base);
        (pg::geometry(self.0, &t.metrics, &t.tuning), pg::geometry(self.0, &d, &ProgressTuning::derive(&d)))
    }
    fn applies(rule: &Rule, m: &ProgressModel) -> bool {
        pg::applies(rule, m)
    }
    fn script(&self, name: &str, _live: &ProgressModel) -> (ProgressModel, Path<ProgressInput>) {
        let (start, path) = script(name);
        (ProgressModel::new(start, 0.), path)
    }
    fn value(&self, m: &ProgressModel) -> String {
        format!("{:.0}%", m.target * 100.)
    }
}
