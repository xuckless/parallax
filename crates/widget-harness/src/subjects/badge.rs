//! The generic count badge on the harness: digits roll, the capsule follows.

use parallax::gpui::{AnyElement, App, Entity, IntoElement as _, Pixels, Point, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::badge::elastic::{
    self as bd, BadgeInput, BadgeMetrics, BadgeModel, BadgeTuning, ElasticBadge,
};
use parallax::widgets::feedback::Live;
use parallax::widgets::slider::elastic::{Part, Rule};

use super::feedback::{Widget, boxed};
use crate::subject::{DynSubject, PartsHook, Path};

/// The slot the badge is centred in, logical px (wide enough for "99+").
const SLOT: f32 = 44.;

pub struct BadgeW;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    boxed(BadgeW, cx)
}

impl Widget for BadgeW {
    type M = BadgeModel;

    fn name(&self) -> &'static str {
        "Badge"
    }
    fn size(&self) -> (f32, f32) {
        (SLOT, BadgeMetrics::DESIGN.height)
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("up", "3 to 4"),
            ("carry", "9 to 10"),
            ("down", "10 to 9"),
            ("cap", "98 to 120 (99+)"),
            ("run", "Counting up fast"),
            ("zero", "To 0 (shrinks out) and back"),
            ("interrupt", "Interrupted"),
        ]
    }
    fn start(&self, t: f64) -> BadgeModel {
        BadgeModel::new(3, t)
    }
    fn element(&self, state: &Entity<Live<BadgeModel>>, hook: PartsHook, _cx: &mut App) -> AnyElement {
        ElasticBadge::new(state, SLOT).on_parts(hook).into_any_element()
    }
    fn parts(&self, m: &BadgeModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let metrics = cx.theme().parts.elastic_badge.metrics;
        bd::badge_parts(m, &bd::Frame { origin, slot: SLOT, cap: parallax::widgets::feedback::cap_height(window, cx, metrics.font), scale: window.scale_factor(), metrics })
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let t = cx.theme().parts.elastic_badge;
        let d = BadgeMetrics::derive(t.metrics.base);
        (bd::geometry(&t.metrics, &t.tuning), bd::geometry(&d, &BadgeTuning::derive(&d)))
    }
    fn applies(rule: &Rule, m: &BadgeModel) -> bool {
        bd::applies(rule, m)
    }
    fn script(&self, name: &str, _live: &BadgeModel) -> (BadgeModel, Path<BadgeInput>) {
        let set = |t: f64, n: u32| (t, BadgeInput::Set(n));
        // Name → (start count, inputs). Add a row for another motion.
        let (start, path) = match name {
            "up" => (3, vec![set(0.2, 4)]),
            "carry" => (9, vec![set(0.2, 10)]),
            "down" => (10, vec![set(0.2, 9)]),
            "cap" => (98, vec![set(0.2, 120), set(1., 98)]),
            "run" => (1, (0..12).map(|i| set(0.2 + 0.08 * i as f64, 2 + i)).collect()),
            "zero" => (2, vec![set(0.2, 0), set(1., 5)]),
            "interrupt" => (3, vec![set(0.2, 12), set(0.3, 5)]),
            _ => (3, Vec::new()),
        };
        (BadgeModel::new(start, 0.), path)
    }
    fn value(&self, m: &BadgeModel) -> String {
        m.count.to_string()
    }
}
