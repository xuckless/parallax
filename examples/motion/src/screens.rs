//! The demo's screens, one row of `SCREENS` each, on parallax-motion: its curves, `Motion` values with springs and
//! decay, chains as data with entering and exiting presets, and the navigator. GPUI's own animation element still
//! plays the curves. Each `// batch 2:` marks the spot a Phase 7 batch 2 API takes over (docs/examples-motion.md).

use std::{rc::Rc, time::Duration};

use parallax::gpui::{
    Animation, AnimationExt, AnyElement, App, Context, Div, ElementId, Entity, MouseButton,
    MouseDownEvent, MouseMoveEvent, Pixels, SharedString, Stateful, Window, div, prelude::*, px,
    rgb,
};
use parallax::parallax_motion::{
    AnimateExt, AnimateListExt, Chain, Curve, Curves, Decay, Motion, MotionExt, Presence, Release,
    Spring,
    chain::{AnimationBuilder, Builder, Preset::*},
    navigator::{EdgeSwipe, Navigator, Route},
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
pub struct Screens {
    curves_played: usize,
    /// The springs screen's ball: its offset from the middle of the track.
    ball: Entity<Motion<Pixels>>,
    grab: Grab,
    /// Which row of `RELEASES` letting go of the ball runs.
    release: usize,
    chains_played: usize,
    /// The chains screen's presence items, by number, and the next number.
    items: Vec<usize>,
    next_item: usize,
    wide: bool,
    width: Entity<Motion<Pixels>>,
    hero: Option<usize>,
    hero_height: Entity<Motion<Pixels>>,
    navigator: Entity<Navigator>,
}

impl Screens {
    pub fn new(cx: &mut App) -> Self {
        Self {
            curves_played: 0,
            ball: cx.new(|_| Motion::new(px(0.))),
            grab: Grab::Free,
            release: 0,
            chains_played: 0,
            items: vec![1, 2],
            next_item: 3,
            wide: false,
            width: cx.new(|_| Motion::new(px(NARROW))),
            hero: None,
            hero_height: cx.new(|_| Motion::new(px(TILE))),
            navigator: cx.new(|cx| {
                let mut navigator = Navigator::new([page(0)], cx);
                navigator.set_edge_swipe(EdgeSwipe::Cupertino, cx);
                navigator
            }),
        }
    }
}

/// The ball: free (a driver may move it) or held, following the pointer.
#[derive(Clone, Copy)]
enum Grab {
    Free,
    /// Held; `from` is the pointer's window x minus the ball's offset at the press.
    Held {
        from: f32,
    },
}

/// Every curve of Flutter's `Curves`, crossing its track once. To add one: a row.
const CURVES: [(&str, &dyn Curve); 43] = [
    ("linear", &Curves::LINEAR),
    ("decelerate", &Curves::DECELERATE),
    (
        "fastLinearToSlowEaseIn",
        &Curves::FAST_LINEAR_TO_SLOW_EASE_IN,
    ),
    (
        "fastEaseInToSlowEaseOut",
        &Curves::FAST_EASE_IN_TO_SLOW_EASE_OUT,
    ),
    ("ease", &Curves::EASE),
    ("easeIn", &Curves::EASE_IN),
    ("easeInToLinear", &Curves::EASE_IN_TO_LINEAR),
    ("easeInSine", &Curves::EASE_IN_SINE),
    ("easeInQuad", &Curves::EASE_IN_QUAD),
    ("easeInCubic", &Curves::EASE_IN_CUBIC),
    ("easeInQuart", &Curves::EASE_IN_QUART),
    ("easeInQuint", &Curves::EASE_IN_QUINT),
    ("easeInExpo", &Curves::EASE_IN_EXPO),
    ("easeInCirc", &Curves::EASE_IN_CIRC),
    ("easeInBack", &Curves::EASE_IN_BACK),
    ("easeOut", &Curves::EASE_OUT),
    ("linearToEaseOut", &Curves::LINEAR_TO_EASE_OUT),
    ("easeOutSine", &Curves::EASE_OUT_SINE),
    ("easeOutQuad", &Curves::EASE_OUT_QUAD),
    ("easeOutCubic", &Curves::EASE_OUT_CUBIC),
    ("easeOutQuart", &Curves::EASE_OUT_QUART),
    ("easeOutQuint", &Curves::EASE_OUT_QUINT),
    ("easeOutExpo", &Curves::EASE_OUT_EXPO),
    ("easeOutCirc", &Curves::EASE_OUT_CIRC),
    ("easeOutBack", &Curves::EASE_OUT_BACK),
    ("easeInOut", &Curves::EASE_IN_OUT),
    ("easeInOutSine", &Curves::EASE_IN_OUT_SINE),
    ("easeInOutQuad", &Curves::EASE_IN_OUT_QUAD),
    ("easeInOutCubic", &Curves::EASE_IN_OUT_CUBIC),
    (
        "easeInOutCubicEmphasized",
        &Curves::EASE_IN_OUT_CUBIC_EMPHASIZED,
    ),
    ("easeInOutQuart", &Curves::EASE_IN_OUT_QUART),
    ("easeInOutQuint", &Curves::EASE_IN_OUT_QUINT),
    ("easeInOutExpo", &Curves::EASE_IN_OUT_EXPO),
    ("easeInOutCirc", &Curves::EASE_IN_OUT_CIRC),
    ("easeInOutBack", &Curves::EASE_IN_OUT_BACK),
    ("fastOutSlowIn", &Curves::FAST_OUT_SLOW_IN),
    ("slowMiddle", &Curves::SLOW_MIDDLE),
    ("bounceIn", &Curves::BOUNCE_IN),
    ("bounceOut", &Curves::BOUNCE_OUT),
    ("bounceInOut", &Curves::BOUNCE_IN_OUT),
    ("elasticIn", &Curves::ELASTIC_IN),
    ("elasticOut", &Curves::ELASTIC_OUT),
    ("elasticInOut", &Curves::ELASTIC_IN_OUT),
];
/// How long a curve takes to cross its track: long enough that slow CI runners draw many frames of the opening
/// animation before the idle meter starts (docs/motion-idle-check.md).
const CURVE_TIME: Duration = Duration::from_millis(4000);
const TRACK: f32 = 280.;

/// The demo's spring: Reanimated's wiggly preset, so the bounce shows.
const SPRING: Spring = Spring::WIGGLY;
/// What a release hands the drag's velocity to.
type OnRelease = fn() -> Release<Pixels>;
/// What letting go of the ball runs, with the drag's velocity (GPUI's velocity tracker). To add one: a row.
const RELEASES: [(&str, OnRelease); 2] = [
    ("spring back", || Release::To(px(0.), SPRING.into())),
    ("fling", || {
        Release::Decay(Decay::new().rubber_band(px(-TRACK / 2.), px(TRACK / 2.)))
    }),
];

/// Rows of the chains screen's staggered list.
const ROWS: usize = 5;
const NARROW: f32 = 80.;
const WIDE: f32 = 300.;
const TILE: f32 = 80.;
const OPENED: f32 = 240.;

fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(0x3a5bd0))
        .child(label.into())
}

fn dot(colour: u32) -> Div {
    div().size(px(12.)).rounded_full().bg(rgb(colour))
}

/// Every curve, one dot per row crossing the track once; "Play" replays them. The window opens on this screen, so
/// its first play is the animation the idle meter waits out.
fn curves(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let played = demo.screens.curves_played;
    let rows = CURVES.into_iter().map(|(name, curve)| {
        let id = (SharedString::from(name), played);
        let moving = dot(0xe0a030).with_animation(
            id,
            Animation::new(CURVE_TIME).with_easing(move |t| curve.transform(t)),
            |dot, t| dot.ml(px(t * TRACK)),
        );
        div()
            .flex()
            .gap_2()
            .items_center()
            .child(div().w(px(TRACK + 12.)).bg(rgb(0x2a2a2a)).child(moving))
            .child(div().text_xs().child(name))
    });
    div()
        .id("curves")
        .flex_1()
        .flex()
        .flex_col()
        .gap_1()
        .overflow_y_scroll()
        .child(
            button("play-curves", "Play").on_click(cx.listener(|demo, _, _, cx| {
                demo.screens.curves_played += 1;
                cx.notify();
            })),
        )
        .children(rows)
        .into_any_element()
}

/// Drag the ball along its track and let go: the drag's velocity goes to a spring back to the middle, or to a
/// decay that coasts and rubber-bands at the track's ends.
fn springs(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let (release, _) = RELEASES[demo.screens.release];
    let ball = dot(0x40c080)
        .size(px(40.))
        .id("ball")
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|demo, event: &MouseDownEvent, _, cx| {
                let offset = f32::from(demo.screens.ball.read(cx).value());
                demo.screens.grab = Grab::Held {
                    from: f32::from(event.position.x) - offset,
                };
                let now = cx.background_executor().now();
                demo.screens
                    .ball
                    .update(cx, |ball, _| ball.track(px(offset), now));
            }),
        )
        .with_motion(&demo.screens.ball, |ball, x| ball.ml(x));
    div()
        .id("springs")
        .flex_1()
        .flex()
        .flex_col()
        .gap_2()
        .child("Drag the ball and let go.")
        .child(
            button("release", format!("On release: {release}")).on_click(cx.listener(
                |demo, _, _, cx| {
                    demo.screens.release = (demo.screens.release + 1) % RELEASES.len();
                    cx.notify();
                },
            )),
        )
        .child(
            div()
                .w(px(TRACK + 40.))
                .pl(px(TRACK / 2.))
                .bg(rgb(0x2a2a2a))
                .child(ball),
        )
        .on_mouse_move(cx.listener(|demo, event: &MouseMoveEvent, _, cx| {
            if let Grab::Held { from } = demo.screens.grab {
                let x = (f32::from(event.position.x) - from).clamp(-TRACK / 2., TRACK / 2.);
                let now = cx.background_executor().now();
                demo.screens.ball.update(cx, |ball, cx| {
                    ball.track(px(x), now);
                    cx.notify();
                });
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|demo, _, _, cx| {
                if let Grab::Held { .. } = demo.screens.grab {
                    demo.screens.grab = Grab::Free;
                    let (_, release) = RELEASES[demo.screens.release];
                    let now = cx.background_executor().now();
                    demo.screens.ball.update(cx, |ball, cx| {
                        ball.release(release(), now);
                        cx.notify();
                    });
                }
            }),
        )
        .into_any_element()
}

/// Chains as data (flutter_animate on parallax-motion): a box fades in, then slides right, then grows; a list
/// staggers in, one row every 80 ms; "Add" and "Remove" show Reanimated's entering and exiting presets on a
/// `Presence`, which keeps a removed item until its exit ends.
fn chains(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let played = demo.screens.chains_played;
    let boxed = div()
        .size(px(60.))
        .rounded_md()
        .bg(rgb(0xd05080))
        .animate(("chain", played))
        .fade_in()
        .duration(Duration::from_millis(300))
        .then()
        .move_x(px(0.), px(160.))
        .duration(Duration::from_millis(400))
        .curve(Curves::EASE_IN_OUT)
        .then()
        .scale(1., 1.6)
        .duration(Duration::from_millis(300))
        .curve(Curves::EASE_OUT_QUINT);
    let rows = (0..ROWS).map(|row| {
        div()
            .w(px(TRACK))
            .px_2()
            .rounded_md()
            .bg(rgb(0x2a3a5a))
            .child(format!("Row {}", row + 1))
    });
    let items = demo.screens.items.iter().map(|&item| {
        let build: Builder = Rc::new(move |_, _| {
            div()
                .w(px(TRACK))
                .px_2()
                .rounded_md()
                .bg(rgb(0x40c080))
                .child(format!("Item {item}"))
                .into_any_element()
        });
        (ElementId::from(("item", item)), build)
    });
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .gap_2()
                .child(
                    button("play-chain", "Play").on_click(cx.listener(|demo, _, _, cx| {
                        demo.screens.chains_played += 1;
                        cx.notify();
                    })),
                )
                .child(
                    button("add-item", "Add").on_click(cx.listener(|demo, _, _, cx| {
                        demo.screens.items.push(demo.screens.next_item);
                        demo.screens.next_item += 1;
                        cx.notify();
                    })),
                )
                .child(
                    button("remove-item", "Remove").on_click(cx.listener(|demo, _, _, cx| {
                        if !demo.screens.items.is_empty() {
                            demo.screens.items.remove(0);
                        }
                        cx.notify();
                    })),
                ),
        )
        .child(boxed)
        .child(
            div().flex().flex_col().gap_1().children(
                rows.animate_list(("rows", played), Duration::from_millis(80))
                    .fade_in()
                    .move_x(px(-40.), px(0.)),
            ),
        )
        .child(
            Presence::new("items", div().flex().flex_col().gap_1())
                .entering(FadeInRight.springify())
                .exiting(ZoomOut.duration(250))
                .children(items),
        )
        .into_any_element()
}

/// Change a value and it animates there, from wherever it is now, keeping its speed (a `Motion` retargeted).
/// batch 2: implicit and layout transitions — parallax-motion's implicit values here, and a layout transition
/// (lane: layout's previous and current bounds) on the box's siblings when it changes size.
fn implicit(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let boxed = div()
        .h(px(60.))
        .rounded_md()
        .bg(rgb(0x5080d0))
        .with_motion(&demo.screens.width, |boxed, width| boxed.w(width));
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            button("toggle-width", "Toggle width").on_click(cx.listener(|demo, _, _, cx| {
                demo.screens.wide = !demo.screens.wide;
                let width = px(if demo.screens.wide { WIDE } else { NARROW });
                demo.screens.width.update(cx, |motion, cx| {
                    motion.to(width, SPRING);
                    cx.notify();
                });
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
            .size(px(TILE))
            .rounded_md()
            .bg(rgb(*colour))
            .on_click(cx.listener(move |demo, _, _, cx| {
                demo.screens.hero = Some(index);
                demo.screens.hero_height.update(cx, |height, cx| {
                    height.set(px(TILE));
                    height.to(px(OPENED), SPRING);
                    cx.notify();
                });
            }))
    });
    let opened = demo.screens.hero.map(|index| {
        div()
            .id(("opened", index))
            .w(px(OPENED))
            .rounded_md()
            .bg(rgb(TILES[index]))
            .on_click(cx.listener(|demo, _, _, cx| {
                demo.screens.hero = None;
                cx.notify();
            }))
            .with_motion(&demo.screens.hero_height, |opened, height| opened.h(height))
    });
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().flex().gap_2().children(tiles))
        .children(opened)
        .into_any_element()
}

/// A page stack on parallax-motion's navigator: "Push" pushes a page, "Back" (or Escape, the mouse back button, a
/// swipe from the left edge on touch) pops it.
fn pages(demo: &Demo, _: &mut Window, _: &mut Context<Demo>) -> AnyElement {
    div()
        .h(px(320.))
        .w_full()
        .overflow_hidden()
        .child(demo.screens.navigator.clone())
        .into_any_element()
}

/// The route of the page at `depth` (0 is the first).
/// batch 2: page transitions — the platform's transition (iOS slide and swipe back, Android zoom and predictive
/// back, desktop and web fade) from the behaviour table replaces this slide.
fn page(depth: usize) -> Route {
    Route::new(move |route, _, _| {
        let navigator = route.navigator.clone();
        let back = navigator.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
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
                        button(("push", depth), "Push").on_click(move |_, window, cx| {
                            // The navigator is gone only with its window.
                            let _ = navigator.update(cx, |navigator, cx| {
                                navigator.push::<()>(page(depth + 1), window, cx)
                            });
                        }),
                    )
                    .children((depth > 0).then(|| {
                        button(("back", depth), "Back").on_click(move |_, window, cx| {
                            let _ =
                                back.update(cx, |navigator, cx| navigator.maybe_pop(window, cx));
                        })
                    })),
            )
            .into_any_element()
    })
    .name(format!("page {}", depth + 1))
    .transitions(|route, page, window, _| {
        // A back gesture moves the page with the finger: no curve then (Flutter's `userGestureInProgress`).
        let t = match route.user_gesture_in_progress {
            true => route.animation,
            false => Curves::FAST_OUT_SLOW_IN.transform(route.animation),
        };
        let width = f32::from(window.viewport_size().width);
        div()
            .size_full()
            .ml(px((1. - t) * width))
            .child(page)
            .into_any_element()
    })
}
