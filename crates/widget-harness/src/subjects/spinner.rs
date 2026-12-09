//! The generic spinner on the harness: busy, then the tick, and back.

use parallax::gpui::{AnyElement, App, IntoElement as _, Pixels, Point, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::feedback::Live;
use parallax::widgets::slider::elastic::{Part, Rule};
use parallax::widgets::spinner::elastic::{
    self as sp, ElasticSpinner, SpinnerInput, SpinnerMetrics, SpinnerModel, SpinnerTuning,
};

use super::feedback::{Widget, boxed};
use crate::subject::{DynSubject, PartsHook, Path};

pub struct SpinnerW;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    boxed(SpinnerW, cx)
}

impl Widget for SpinnerW {
    type M = SpinnerModel;

    fn name(&self) -> &'static str {
        "Spinner"
    }
    fn size(&self) -> (f32, f32) {
        (SpinnerMetrics::DESIGN.size, SpinnerMetrics::DESIGN.size)
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("done", "Done: arc to tick"),
            ("again", "Busy again: tick to arc"),
            ("interrupt", "Interrupted"),
        ]
    }
    fn start(&self, t: f64) -> SpinnerModel {
        SpinnerModel::new(t)
    }
    fn element(&self, state: &parallax::gpui::Entity<Live<SpinnerModel>>, hook: PartsHook, _cx: &mut App) -> AnyElement {
        ElasticSpinner::new(state).on_parts(hook).into_any_element()
    }
    fn parts(&self, m: &SpinnerModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let metrics = cx.theme().parts.elastic_spinner.metrics;
        sp::spinner_parts(m, &sp::Frame { origin, scale: window.scale_factor(), metrics })
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let m = cx.theme().parts.elastic_spinner.metrics;
        let d = SpinnerMetrics::derive(m.base);
        (sp::geometry(&m, &cx.theme().parts.elastic_spinner.tuning), sp::geometry(&d, &SpinnerTuning::derive(&d)))
    }
    fn applies(rule: &Rule, m: &SpinnerModel) -> bool {
        sp::applies(rule, m)
    }
    fn script(&self, name: &str, _live: &SpinnerModel) -> (SpinnerModel, Path<SpinnerInput>) {
        // Name → (starts done, inputs). Add a row for another motion.
        match name {
            "done" => (SpinnerModel::at(false, 0.), vec![(0.6, SpinnerInput::Done(true))]),
            "again" => (SpinnerModel::at(true, 0.), vec![(0.2, SpinnerInput::Done(false))]),
            "interrupt" => (
                SpinnerModel::at(false, 0.),
                vec![(0.4, SpinnerInput::Done(true)), (0.52, SpinnerInput::Done(false)), (0.9, SpinnerInput::Done(true))],
            ),
            _ => (SpinnerModel::at(false, 0.), Vec::new()),
        }
    }
}
