//! The demo's screens, one row of `SCREENS` each, on parallax-motion: its curves, `Motion` values with springs and
//! decay, and the navigator. GPUI's own animation element still plays the curves and the chain. Each `// batch 2:`
//! marks the spot a Phase 7 batch 2 API takes over (docs/examples-motion.md).

use std::time::Duration;

use parallax::gpui::{
    Animation, AnimationExt, AnyElement, App, Context, Div, ElementId, Entity, MouseButton,
    MouseDownEvent, MouseMoveEvent, Pixels, SharedString, Stateful, Window, div, prelude::*, px,
    rgb,
};
use parallax::parallax_motion::{
    Curve, Curves, Decay, Motion, MotionExt, PageTransition, PageTransitions, Release, Spring,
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
    wide: bool,
    width: Entity<Motion<Pixels>>,
    hero: Option<usize>,
    hero_height: Entity<Motion<Pixels>>,
    navigator: Entity<Navigator>,
    /// The Pages screen's pick: a row of `TRANSITIONS`.
    transition: usize,
}

impl Screens {
    pub fn new(cx: &mut App) -> Self {
        Self {
            curves_played: 0,
            ball: cx.new(|_| Motion::new(px(0.))),
            grab: Grab::Free,
            release: 0,
            chains_played: 0,
            wide: false,
            width: cx.new(|_| Motion::new(px(NARROW))),
            hero: None,
            hero_height: cx.new(|_| Motion::new(px(TILE))),
            navigator: cx.new(|cx| Navigator::new([page(0)], cx)),
            transition: 0,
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

/// A chain: fade in, slide right, grow, played one after another.
/// batch 2: chains — flutter_animate's `.fade_in().slide_x().then().scale()` as data replaces this hand-made one.
fn chains(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let chain = vec![
        Animation::new(Duration::from_millis(300)),
        Animation::new(Duration::from_millis(400)).with_easing(Curves::EASE_IN_OUT.easing()),
        Animation::new(Duration::from_millis(300)).with_easing(Curves::EASE_OUT_QUINT.easing()),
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

/// The Pages screen's transition picker: the platform's (its row of the behaviour table) or one to try on any target.
/// To add one: a row.
const TRANSITIONS: [(&str, Option<PageTransition>); 6] = [
    ("Platform", None),
    ("Cupertino", Some(PageTransition::Cupertino)),
    ("Zoom", Some(PageTransition::Zoom)),
    ("Fade forwards", Some(PageTransition::FadeForwards)),
    ("Fade upwards", Some(PageTransition::FadeUpwards)),
    ("Predictive back", Some(PageTransition::PredictiveBack)),
];

/// The navigator's defaults for a pick: the platform's row with the picked transition. A picked Cupertino brings its
/// edge drag where the platform has no swipe of its own (iOS keeps UIKit's).
fn picked(choice: Option<PageTransition>, cx: &App) -> PageTransitions {
    let platform = PageTransitions::current(cx);
    let Some(transition) = choice else {
        return platform;
    };
    let edge_swipe = match (transition, platform.transition) {
        (PageTransition::Cupertino, PageTransition::Cupertino) => platform.edge_swipe,
        (PageTransition::Cupertino, _) => EdgeSwipe::Cupertino,
        (_, _) => EdgeSwipe::Off,
    };
    PageTransitions {
        transition,
        edge_swipe,
        ..platform
    }
}

/// A page stack on parallax-motion's navigator with the platform's page transition, or the one picked: "Push" pushes a
/// page, "Back" (or Escape, the mouse back button, the platform's back gesture, a swipe from the start edge on touch
/// where the transition is Cupertino's) pops it.
fn pages(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let picker = TRANSITIONS
        .iter()
        .enumerate()
        .map(|(index, (name, choice))| {
            let choice = *choice;
            div()
                .id(("transition", index))
                .px_2()
                .py_1()
                .rounded_md()
                .bg(rgb(if index == demo.screens.transition {
                    0x3a5bd0
                } else {
                    0x2a2a2a
                }))
                .child(*name)
                .on_click(cx.listener(move |demo, _, _, cx| {
                    demo.screens.transition = index;
                    let transitions = picked(choice, cx);
                    demo.screens.navigator.update(cx, |navigator, cx| {
                        navigator.set_page_transitions(transitions, cx)
                    });
                    cx.notify();
                }))
        });
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().flex().flex_wrap().gap_2().children(picker))
        .child(
            div()
                .h(px(320.))
                .w_full()
                .overflow_hidden()
                .child(demo.screens.navigator.clone()),
        )
        .into_any_element()
}

/// The route of the page at `depth` (0 is the first), with the navigator's transition.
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
}
