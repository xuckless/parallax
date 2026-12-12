//! The shapes page: inlays cut to a circle, to uneven corners and to continuous corners, with a GPUI card sliding
//! over them. The card is painted later, so it covers the OS views; the cut is where they stop and GPUI shows.

use std::time::Duration;

use parallax::gpui::{
    AnyElement, Context, CornerShape, Corners, IntoElement, ParentElement as _, Pixels,
    Styled as _, Window, div, hsla, px,
};
use parallax_inlay::Inlay;
use parallax_inlay_controls as c;
use web_time::Instant;

use crate::Demo;

/// A shape's side, and how far the card travels.
const SIDE: f32 = 200.;
const TRAVEL: f32 = 260.;
const PERIOD: Duration = Duration::from_secs(4);

/// When the card started sliding.
pub struct State {
    start: Instant,
}

impl State {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

/// A shape: its label, its corner radii, its corner shape. To add one: a row.
fn shapes() -> [(&'static str, Corners<Pixels>, CornerShape); 3] {
    [
        ("Circle", Corners::all(px(SIDE / 2.)), CornerShape::Circular),
        (
            "Uneven",
            Corners {
                top_left: px(80.),
                top_right: px(8.),
                bottom_right: px(80.),
                bottom_left: px(8.),
            },
            CornerShape::Circular,
        ),
        ("Continuous", Corners::all(px(56.)), CornerShape::Continuous),
    ]
}

pub fn draw(demo: &mut Demo, window: &mut Window, _: &mut Context<Demo>) -> AnyElement {
    // The card moves every frame.
    window.request_animation_frame();
    let turn = demo.shapes.start.elapsed().as_secs_f32() / PERIOD.as_secs_f32();
    let slide = (turn * std::f32::consts::TAU).sin() * 0.5 + 0.5;
    let cuts = shapes().map(|(label, corners, shape)| {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .child(
                Inlay::new(
                    label,
                    c::DatePicker::new(0.).style(c::DatePickerStyle::Inline),
                )
                .corner_radii(corners)
                .corner_shape(shape)
                .w(px(SIDE))
                .h(px(SIDE)),
            )
            .child(label)
    });
    div()
        .size_full()
        .relative()
        .bg(hsla(0.58, 0.5, 0.85, 1.))
        .child(
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(16.))
                .p(px(16.))
                .children(cuts),
        )
        .child(
            div()
                .absolute()
                .top(px(120.))
                .left(px(20. + slide * TRAVEL))
                .w(px(140.))
                .h(px(360.))
                .rounded(px(12.))
                .p(px(12.))
                .bg(hsla(0.95, 0.8, 0.6, 0.95))
                .text_color(hsla(0., 0., 1., 1.))
                .child("A GPUI card, over the views"),
        )
        .into_any_element()
}
