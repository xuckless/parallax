//! The Glass screen: backdrop materials (docs/material.md) over a busy picture, one pane of each kind, and a pane
//! that slides while "Move" is on, so every frame captures again. While it moves, the screen logs the mean frame
//! time every `SAMPLE` frames (`motion: glass ...`), the number the renderer patches report per target.

use std::{cell::Cell, rc::Rc, time::Duration};

use parallax::gpui::{
    Animation, AnimationExt, AnyElement, BackdropMaterial, Context, Window, canvas, div, hsla,
    prelude::*, px,
};
use web_time::Instant;

use crate::Demo;

/// Frames per logged sample.
const SAMPLE: u32 = 240;

/// The screen's state: whether the pane slides, and the frames counted since the last sample.
#[derive(Default)]
pub struct Glass {
    moving: bool,
    sample: Rc<Cell<Option<(u32, Instant)>>>,
}

/// The panes over the picture: (label, material, left, top, width, height, radius). To add one: a row.
const PANES: [(&str, BackdropMaterial, f32, f32, f32, f32, f32); 4] = [
    (
        "glass",
        BackdropMaterial::glass(),
        16.,
        24.,
        200.,
        120.,
        28.,
    ),
    (
        "clear",
        BackdropMaterial::clear(),
        232.,
        24.,
        120.,
        120.,
        60.,
    ),
    (
        "frost",
        BackdropMaterial::frosted(14.),
        16.,
        160.,
        336.,
        72.,
        16.,
    ),
    (
        "lens",
        BackdropMaterial::clear()
            .bezel(40.)
            .soft(0.)
            .depth(14.)
            .dispersion(0.015)
            .edge(0.),
        110.,
        250.,
        150.,
        80.,
        40.,
    ),
];

pub fn glass(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let state = &demo.screens.glass;
    // The picture: coloured stripes with a dark bar across them.
    let stripes = (0..24).map(|stripe| {
        div()
            .absolute()
            .left(px(stripe as f32 * 16.))
            .top_0()
            .w(px(16.))
            .h(px(420.))
            .bg(hsla(stripe as f32 / 24., 0.8, 0.55, 1.))
    });
    let panes = PANES
        .into_iter()
        .map(|(label, material, left, top, width, height, radius)| {
            div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(width))
                .h(px(height))
                .rounded(px(radius))
                .backdrop(material)
                .flex()
                .items_center()
                .justify_center()
                .text_color(hsla(0., 0., 0.1, 1.))
                .child(label)
                .into_any_element()
        });
    let slider = div()
        .absolute()
        .top(px(340.))
        .w(px(120.))
        .h(px(60.))
        .rounded(px(30.))
        .backdrop(BackdropMaterial::glass());
    let slider = if state.moving {
        slider
            .with_animation(
                "glass-slide",
                Animation::new(Duration::from_secs(2)).repeat(),
                |pane, t| pane.left(px(16. + 232. * (1. - (2. * t - 1.).abs()))),
            )
            .into_any_element()
    } else {
        slider.left(px(16.)).into_any_element()
    };
    let sample = state.sample.clone();
    let moving = state.moving;
    // Counts painted frames while the pane slides; logs the mean frame time per sample.
    let meter = canvas(
        |_, _, _| {},
        move |_, _, _, _| {
            if !moving {
                sample.set(None);
                return;
            }
            let (frames, since) = sample.get().unwrap_or((0, Instant::now()));
            if frames + 1 == SAMPLE {
                let mean = since.elapsed().as_secs_f64() * 1000. / f64::from(SAMPLE);
                log::info!(
                    "motion: glass {} panes moving, {mean:.2} ms per frame",
                    PANES.len() + 1
                );
                sample.set(Some((0, Instant::now())));
            } else {
                sample.set(Some((frames + 1, since)));
            }
        },
    )
    .absolute()
    .size_0();
    div()
        .id("glass")
        .flex_1()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .id("move-glass")
                .px_3()
                .py_1()
                .rounded_md()
                .bg(hsla(0.63, 0.6, 0.5, 1.))
                .child(if moving { "Stop" } else { "Move" })
                .on_click(cx.listener(|demo, _, _, cx| {
                    demo.screens.glass.moving = !demo.screens.glass.moving;
                    cx.notify();
                })),
        )
        .child(
            div()
                .relative()
                .w(px(384.))
                .h(px(420.))
                .children(stripes)
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .top(px(200.))
                        .w(px(384.))
                        .h(px(24.))
                        .bg(hsla(0., 0., 0.05, 1.)),
                )
                .children(panes)
                .child(slider)
                .child(meter),
        )
        .into_any_element()
}
