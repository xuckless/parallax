//! The demo's screens, one row of `SCREENS` each. Batch 1 builds them on GPUI's own animation element and spring
//! (`with_animation`, `with_animations`, `with_spring`), which parallax-motion builds on too; each `// lane: <name>`
//! marks the spot the lane's parallax-motion API takes over at the merge or in batch 2 (docs/examples-motion.md).

use std::time::Duration;

use parallax::gpui::{
    Animation, AnimationExt, AnyElement, Context, Div, MouseButton, MouseDownEvent, MouseMoveEvent,
    SharedString, SpringAnimation, SpringConfig, SpringPlayback, Stateful, Window, bounce, div,
    ease_in_out, ease_out_quint, linear, prelude::*, px, quadratic, rgb,
};

use crate::Demo;

/// A screen draws from the demo's state; its listeners change that state. Add a screen: a row and its function.
type Draw = fn(&Demo, &mut Window, &mut Context<Demo>) -> AnyElement;

/// The tabs, in order.
pub const SCREENS: [(&str, Draw); 6] = [
    ("Curves", curves),
    ("Springs", springs),
    ("Chains", chains),
    ("Implicit", implicit),
    ("Hero", hero),
    ("Pages", pages),
];

/// Each screen's state. Counters are bumped to replay an animation: they are part of its element id, and a new id
/// starts a new animation.
#[derive(Default)]
pub struct Screens {
    curves_played: usize,
    ball: Ball,
    chains_played: usize,
    wide: bool,
    hero: Option<usize>,
    /// The page stack's depths above the first page.
    pages: usize,
}

/// The springs screen's ball: free, it springs back to the middle of its track; held, it follows the pointer.
#[derive(Default, Clone, Copy)]
enum Ball {
    #[default]
    Free,
    Held {
        /// Where the press was, window x.
        from: f32,
        /// How far the pointer has moved since.
        dx: f32,
    },
}

/// A curve: normalized time in, progress out (may overshoot).
type Curve = fn(f32) -> f32;
/// lane: curves — every curves.dart curve from parallax-motion's curve table replaces these, GPUI's own easings.
const CURVES: [(&str, Curve); 5] = [
    ("linear", linear),
    ("quadratic", quadratic),
    ("ease in out", ease_in_out),
    ("ease out quint", |t| ease_out_quint()(t)),
    ("bounce", |t| bounce(ease_in_out)(t)),
];
/// How long a curve takes to cross its track, and how far it moves.
const CURVE_TIME: Duration = Duration::from_millis(1000);
const TRACK: f32 = 280.;

/// lane: motion — the platform's spring from the behaviour table replaces this one (react-spring's default).
const SPRING: SpringConfig = SpringConfig::new(170., 26., 1.);

fn button(id: &'static str, label: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(0x3a5bd0))
        .child(label)
}

fn dot(colour: u32) -> Div {
    div().size(px(20.)).rounded_full().bg(rgb(colour))
}

/// Every curve, one dot per row crossing the track once; "Play" replays them. The window opens on this screen, so
/// its first play is the animation the idle meter waits out.
fn curves(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let played = demo.screens.curves_played;
    let rows = CURVES.iter().map(|(name, curve)| {
        let id = (SharedString::from(*name), played);
        let moving = dot(0xe0a030).with_animation(
            id,
            Animation::new(CURVE_TIME).with_easing(*curve),
            |dot, t| dot.ml(px(t * TRACK)),
        );
        div()
            .flex()
            .flex_col()
            .child(*name)
            .child(div().w(px(TRACK + 20.)).bg(rgb(0x2a2a2a)).child(moving))
    });
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            button("play-curves", "Play").on_click(cx.listener(|demo, _, _, cx| {
                demo.screens.curves_played += 1;
                cx.notify();
            })),
        )
        .children(rows)
        .into_any_element()
}

/// Drag the ball along its track; let go and a spring takes it back to the middle, from wherever it is.
/// lane: motion — the ball becomes a parallax-motion value: the drag's release velocity (the velocity tracker)
/// handed to the spring, and a decay driver ("fling") beside it.
fn springs(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let (playback, target) = match demo.screens.ball {
        Ball::Free => (SpringPlayback::Running, 0.),
        Ball::Held { dx, .. } => (SpringPlayback::Completed, dx.clamp(-TRACK / 2., TRACK / 2.)),
    };
    let ball = dot(0x40c080)
        .size(px(40.))
        .id("ball")
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|demo, event: &MouseDownEvent, _, cx| {
                let from = f32::from(event.position.x);
                demo.screens.ball = Ball::Held { from, dx: 0. };
                cx.notify();
            }),
        )
        .with_spring(
            "ball",
            SpringAnimation::new(SPRING)
                .to(px(target))
                .playback(playback),
            |ball, x| ball.ml(x),
        );
    div()
        .id("springs")
        .flex_1()
        .flex()
        .flex_col()
        .gap_2()
        .child("Drag the ball and let go.")
        .child(
            div()
                .w(px(TRACK + 40.))
                .pl(px(TRACK / 2.))
                .bg(rgb(0x2a2a2a))
                .child(ball),
        )
        .on_mouse_move(cx.listener(|demo, event: &MouseMoveEvent, _, cx| {
            if let Ball::Held { from, .. } = demo.screens.ball {
                let dx = f32::from(event.position.x) - from;
                demo.screens.ball = Ball::Held { from, dx };
                cx.notify();
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|demo, _, _, cx| {
                demo.screens.ball = Ball::Free;
                cx.notify();
            }),
        )
        .into_any_element()
}

/// A chain: fade in, slide right, grow, played one after another.
/// batch 2: chains — flutter_animate's `.fade_in().slide_x().then().scale()` as data replaces this hand-made one.
fn chains(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let chain = vec![
        Animation::new(Duration::from_millis(300)),
        Animation::new(Duration::from_millis(400)).with_easing(ease_in_out),
        Animation::new(Duration::from_millis(300)).with_easing(ease_out_quint()),
    ];
    let boxed = div()
        .size(px(60.))
        .rounded_md()
        .bg(rgb(0xd05080))
        .with_animations(
            ("chain", demo.screens.chains_played),
            chain,
            |boxed, step, t| match step {
                0 => boxed.opacity(t),
                1 => boxed.ml(px(t * 160.)),
                _ => boxed.ml(px(160.)).size(px(60. + t * 40.)),
            },
        );
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            button("play-chain", "Play").on_click(cx.listener(|demo, _, _, cx| {
                demo.screens.chains_played += 1;
                cx.notify();
            })),
        )
        .child(boxed)
        .into_any_element()
}

/// Change a value and it animates there, from wherever it is now, keeping its speed.
/// batch 2: implicit and layout transitions — parallax-motion's implicit values here, and a layout transition
/// (lane: layout's previous and current bounds) on the box's siblings when it changes size.
fn implicit(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let width = if demo.screens.wide { 300. } else { 80. };
    let boxed = div().h(px(60.)).rounded_md().bg(rgb(0x5080d0)).with_spring(
        "implicit",
        SpringAnimation::new(SPRING).to(px(width)),
        |boxed, width| boxed.w(width),
    );
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            button("toggle-width", "Toggle width").on_click(cx.listener(|demo, _, _, cx| {
                demo.screens.wide = !demo.screens.wide;
                cx.notify();
            })),
        )
        .child(boxed)
        .into_any_element()
}

/// Tap a tile and it opens large; tap again to close.
/// batch 2: hero — a shared-element transition flying the tile from its place to the large one, drawn above the
/// tree (lane: layout's bounds and overlay layer); for now the large one only grows in place.
fn hero(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    const TILES: [u32; 3] = [0xe0a030, 0x40c080, 0xd05080];
    let tiles = TILES.iter().enumerate().map(|(index, colour)| {
        div()
            .id(("tile", index))
            .size(px(80.))
            .rounded_md()
            .bg(rgb(*colour))
            .on_click(cx.listener(move |demo, _, _, cx| {
                demo.screens.hero = Some(index);
                cx.notify();
            }))
    });
    let opened = demo.screens.hero.map(|index| {
        div()
            .id(("opened", index))
            .w(px(240.))
            .rounded_md()
            .bg(rgb(TILES[index]))
            .on_click(cx.listener(|demo, _, _, cx| {
                demo.screens.hero = None;
                cx.notify();
            }))
            .with_spring(
                ("opened", index),
                SpringAnimation::new(SPRING).to(px(240.)).from(px(80.)),
                |opened, height| opened.h(height),
            )
    });
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().flex().gap_2().children(tiles))
        .children(opened)
        .into_any_element()
}

/// A page stack: "Push" slides a new page in from the right, "Back" drops the top one.
/// lane: navigator — parallax-motion's page stack (push, pop, routes, back button and gesture) replaces this one;
/// batch 2: page transitions — the platform's transition (iOS slide and swipe back, Android zoom and predictive
/// back, desktop and web fade) from the behaviour table replaces the slide.
fn pages(demo: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let depth = demo.screens.pages;
    let width = f32::from(window.viewport_size().width);
    let page = div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .h(px(300.))
        .rounded_md()
        .bg(rgb(if depth.is_multiple_of(2) {
            0x2a3a5a
        } else {
            0x3a2a5a
        }))
        .child(format!("Page {}", depth + 1))
        .child(
            div()
                .flex()
                .gap_2()
                .child(
                    button("push", "Push").on_click(cx.listener(|demo, _, _, cx| {
                        demo.screens.pages += 1;
                        cx.notify();
                    })),
                )
                .children((depth > 0).then(|| {
                    button("back", "Back").on_click(cx.listener(|demo, _, _, cx| {
                        demo.screens.pages -= 1;
                        cx.notify();
                    }))
                })),
        )
        .with_animation(
            ("page", depth),
            Animation::new(Duration::from_millis(300)).with_easing(ease_out_quint()),
            move |page, t| page.ml(px((1. - t) * width)),
        );
    div().overflow_hidden().child(page).into_any_element()
}
