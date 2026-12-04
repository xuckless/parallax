//! The generic card on the harness.

use parallax::widgets::containers::card::{self as c, CardMetrics, CardModel, CardTuning, ElasticCard};
use parallax::widgets::containers::kit::elastic_font as _;
use parallax::gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, ParentElement as _, Pixels, Point, Styled as _, Window, div, px};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::containers::kit::{Act, ContainerState, Motion as _, Part, Ptr, Rule};

use parallax::widgets::containers::kit::Row;
use super::container::{self, Spec, path};
use crate::subject::{DynSubject, PartsHook, Path};

pub struct Card;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    container::boxed::<Card>(cx)
}

impl Spec for Card {
    type M = CardModel;
    const NAME: &'static str = "Card";
    const SIZE: (f32, f32) = (320., 128.);
    const SCRIPTS: &'static [(&'static str, &'static str)] = &[("press", "Press"), ("interrupt", "Press, interrupted")];
        const ROWS: &'static [Row<CardModel>] = &[
        ("press k", |m| m.tuning.press.0, |m, v| m.tuning.press.0 = v, 20.),
        ("press c", |m| m.tuning.press.1, |m, v| m.tuning.press.1 = v, 1.),
        ("sink", |m| m.tuning.sink, |m, v| m.tuning.sink = v, 0.05),
    ];
    fn copy_tuning(from: &CardModel, to: &mut CardModel) {
        to.tuning = from.tuning;
    }
    const GRAPHED: (&'static str, &'static str) = ("card", "inner");
    fn model(_cx: &App) -> CardModel {
        CardModel::new(0.)
    }
    fn element(state: &Entity<ContainerState<CardModel>>, hook: PartsHook, tuned: &CardModel, cx: &mut App) -> AnyElement {
        let well = cx.theme().colors.secondary;
        ElasticCard::new(state)
            .pressable(true)
            .tuning(tuned.tuning).on_parts(hook)
            .child(div().h(px(96.)).rounded(px(CardMetrics::DESIGN.inner_r)).bg(well))
            .into_any_element()
    }
    fn parts(m: &CardModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let _ = m;
        let metrics = cx.theme().parts.containers.card.metrics;
        c::card_parts(parallax::gpui::Bounds::new(origin, parallax::gpui::size(px(320.), px(96. + 2. * metrics.pad))), window.scale_factor(), &metrics)
    }
    fn rules(cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let m = cx.theme().parts.containers.card.metrics;
        let d = CardMetrics::derive(m.base);
        (c::geometry(&m, &CardTuning::derive(&m)), c::geometry(&d, &CardTuning::derive(&d)))
    }
    fn script(name: &str, live: &CardModel) -> (CardModel, Path<Act<bool>>) {
        let mut start = CardModel::new(0.);
        start.tuning = live.tuning;
        let p = match name {
            "press" => path::tap(0.1, 0.5, (160., 64.)),
            "interrupt" => [path::tap(0.1, 0.2, (160., 64.)), path::tap(0.25, 0.6, (160., 64.))].concat(),
            _ => Vec::new(),
        };
        (start, p)
    }
}
