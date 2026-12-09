//! The generic level bar on the harness (continuous; `level_bar_blocks.rs` is the discrete one).

use parallax::gpui::{AnyElement, App, Entity, IntoElement as _, Pixels, Point, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::feedback::Live;
use parallax::widgets::level_bar::elastic::{
    self as lv, ElasticLevelBar, LevelInput, LevelMetrics, LevelModel, LevelTuning,
};
use parallax::widgets::slider::elastic::{Part, Rule};

use super::feedback::{Widget, boxed};
use crate::subject::{DynSubject, PartsHook, Path};

/// The bar's length on the stage, logical px.
const WIDTH: f32 = 240.;

/// Continuous (0) or that many blocks.
pub struct LevelW(pub usize);

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    boxed(LevelW(0), cx)
}

impl Widget for LevelW {
    type M = LevelModel;

    fn name(&self) -> &'static str {
        if self.0 == 0 { "Level bar" } else { "Level blocks" }
    }
    fn size(&self) -> (f32, f32) {
        (WIDTH, LevelMetrics::DESIGN.thickness)
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("drain", "Drain to 15%"),
            ("fill", "Fill to 100%"),
            ("cross", "Cross every level"),
            ("interrupt", "Interrupted"),
        ]
    }
    fn start(&self, t: f64) -> LevelModel {
        LevelModel::new(0.6, t)
    }
    fn element(&self, state: &Entity<Live<LevelModel>>, hook: PartsHook, _cx: &mut App) -> AnyElement {
        ElasticLevelBar::new(state, WIDTH).blocks(self.0).on_parts(hook).into_any_element()
    }
    fn parts(&self, m: &LevelModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let metrics = cx.theme().parts.elastic_level_bar.metrics;
        lv::level_parts(m, &lv::Frame { origin, width: WIDTH, blocks: self.0, scale: window.scale_factor(), metrics })
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let t = cx.theme().parts.elastic_level_bar;
        let d = LevelMetrics::derive(t.metrics.base);
        (lv::geometry(&t.metrics, &t.tuning, self.0), lv::geometry(&d, &LevelTuning::derive(&d), self.0))
    }
    fn applies(rule: &Rule, m: &LevelModel) -> bool {
        lv::applies(rule, m)
    }
    fn script(&self, name: &str, _live: &LevelModel) -> (LevelModel, Path<LevelInput>) {
        // Name → (start, inputs). Add a row for another motion.
        let (start, path) = match name {
            "drain" => (0.6, vec![(0.2, LevelInput::Set(0.15))]),
            "fill" => (0.3, vec![(0.2, LevelInput::Set(1.))]),
            "cross" => (0.05, vec![(0.2, LevelInput::Set(1.)), (1.2, LevelInput::Set(0.05))]),
            "interrupt" => (0.1, vec![(0.2, LevelInput::Set(0.9)), (0.4, LevelInput::Set(0.2))]),
            _ => (0.6, Vec::new()),
        };
        (LevelModel::new(start, 0.), path)
    }
    fn value(&self, m: &LevelModel) -> String {
        format!("{:.0}%", m.target * 100.)
    }
}
