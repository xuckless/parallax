//! The generic card on the harness.

use parallax::widgets::containers::card::{self as c, CardMetrics, CardModel, CardTuning, ElasticCard};
use parallax::gpui::{AnyElement, App, Entity, IntoElement as _, ParentElement as _, Pixels, Point, Styled as _, Window, div, px};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::containers::kit::{Act, ContainerState, Part, Rule};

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
    const SIZE: (f32, f32) = (320., 204.);
    const SCRIPTS: &'static [(&'static str, &'static str)] = &[("press", "Press"), ("interrupt", "Press, interrupted")];
        const ROWS: &'static [Row<CardModel>] = &[
        ("press k", |m| m.tuning.press.0, |m, v| m.tuning.press.0 = v, 20.),
        ("press c", |m| m.tuning.press.1, |m, v| m.tuning.press.1 = v, 1.),
                ("sink", |m| m.tuning.sink, |m, v| m.tuning.sink = v, 0.05),
        ("darken", |m| m.tuning.darken, |m, v| m.tuning.darken = v, 0.05),
    ];
    fn copy_tuning(from: &CardModel, to: &mut CardModel) {
        to.tuning = from.tuning;
    }
    const GRAPHED: (&'static str, &'static str) = ("card", "inner");
    fn model(_cx: &App) -> CardModel {
        CardModel::new(0.)
    }
    fn element(state: &Entity<ContainerState<CardModel>>, hook: PartsHook, tuned: &CardModel, cx: &mut App) -> AnyElement {
        let c = cx.theme().colors;
        let well = c.secondary;
        // The well's curve, parallel to the card's as it is drawn.
        let (corners, m) = (cx.theme().radius, cx.theme().parts.containers.card.metrics);
        let inner = corners.within(corners.softened(px(m.radius())), px(m.pad));
        ElasticCard::new(state)
            .pressable(true)
            .tuning(tuned.tuning).on_parts(hook)
                        // A content card on the grid: media 96 (the card's concentric radius), 8 gap, a 16/24 title, 4 gap, 14/20 body ×2.
            .child(div().h(px(96.)).rounded(inner).corner_shape(corners.shape).bg(well))
            .child(div().mt(px(8.)).h(px(24.)).text_size(px(16.)).line_height(px(24.)).text_color(c.foreground).child("Quiet hours"))
            .child(
                div()
                    .mt(px(4.))
                    .h(px(40.))
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(c.muted_foreground)
                    .child("Notifications pause overnight and resume when your alarm rings."),
            )
            .into_any_element()
    }
    fn parts(m: &CardModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let _ = m;
        let metrics = cx.theme().parts.containers.card.metrics;
        c::card_parts(parallax::gpui::Bounds::new(origin, parallax::gpui::size(px(320.), px(172. + 2. * metrics.pad))), window.scale_factor(), &metrics)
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
