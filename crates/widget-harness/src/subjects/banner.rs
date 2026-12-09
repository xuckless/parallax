//! The generic banner on the harness: it grows in, its details a beat later; dismiss shrinks it.

use parallax::gpui::{AnyElement, App, Entity, IntoElement as _, Pixels, Point, Window};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::banner::elastic::{
    self as bn, BannerInput, BannerMetrics, BannerModel, BannerTuning, ElasticBanner,
};
use parallax::widgets::feedback::Live;
use parallax::widgets::slider::elastic::{Part, Rule, elastic_font};
use parallax::widgets::theme_feedback::Status;

use super::feedback::{Widget, boxed};
use crate::subject::{DynSubject, PartsHook, Path};

/// The strip's width on the stage, logical px.
const WIDTH: f32 = 360.;
/// The message on the harness.
const MESSAGE: &str = "Your changes were saved";

pub struct BannerW;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    boxed(BannerW, cx)
}

impl Widget for BannerW {
    type M = BannerModel;

    fn name(&self) -> &'static str {
        "Banner"
    }
    fn size(&self) -> (f32, f32) {
        (WIDTH, BannerMetrics::DESIGN.height)
    }
    fn scripts(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("show", "Show"),
            ("hide", "Hide"),
            ("press", "Press the cross"),
            ("interrupt", "Hide mid-grow"),
            ("status", "Status changes"),
        ]
    }
    fn start(&self, t: f64) -> BannerModel {
        BannerModel::new(true, t)
    }
    fn element(&self, state: &Entity<Live<BannerModel>>, hook: PartsHook, _cx: &mut App) -> AnyElement {
        ElasticBanner::new(state, WIDTH).message(MESSAGE).on_parts(hook).into_any_element()
    }
    fn parts(&self, m: &BannerModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let metrics = cx.theme().parts.elastic_banner.metrics;
        let font = elastic_font(window, cx);
        let text_width = super::text_width(window, &font, MESSAGE, metrics.font);
        bn::banner_parts(m, &bn::Frame { origin, width: WIDTH, text_width, ring: false, cap: parallax::widgets::feedback::cap_height(window, cx, metrics.font), scale: window.scale_factor(), metrics })
    }
    fn rules(&self, cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let t = cx.theme().parts.elastic_banner;
        let d = BannerMetrics::derive(t.metrics.base);
        (bn::geometry(&t.metrics, &t.tuning), bn::geometry(&d, &BannerTuning::derive(&d)))
    }
    fn applies(rule: &Rule, m: &BannerModel) -> bool {
        bn::applies(rule, m)
    }
    fn script(&self, name: &str, _live: &BannerModel) -> (BannerModel, Path<BannerInput>) {
        match name {
            "show" => (BannerModel::new(false, 0.), vec![(0.2, BannerInput::Show(true))]),
            "hide" => (BannerModel::new(true, 0.), vec![(0.2, BannerInput::Show(false))]),
            "press" => (
                BannerModel::new(true, 0.),
                vec![(0.2, BannerInput::Press(true)), (0.45, BannerInput::Press(false)), (0.45, BannerInput::Show(false))],
            ),
            "interrupt" => (
                BannerModel::new(false, 0.),
                vec![(0.2, BannerInput::Show(true)), (0.35, BannerInput::Show(false)), (0.5, BannerInput::Show(true))],
            ),
            "status" => (
                BannerModel::new(true, 0.),
                vec![(0.2, BannerInput::Status(Status::Success)), (0.8, BannerInput::Status(Status::Danger)), (1.4, BannerInput::Status(Status::Warning))],
            ),
            _ => (BannerModel::new(true, 0.), Vec::new()),
        }
    }
}
