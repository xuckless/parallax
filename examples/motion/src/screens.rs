//! The demo's screens, one row of `SCREENS` each, on parallax-motion: its curves, `Motion` values with springs and
//! decay, chains as data with entering and exiting presets, implicit values and layout transitions, hero flights, and
//! the navigator with per-platform page transitions and platform back. GPUI's own animation element still plays the
//! curves (docs/examples-motion.md).

use std::{rc::Rc, time::Duration};

use parallax::gpui::{
    Animation, AnimationExt, AnyElement, App, Context, Div, ElementId, Entity, Hsla, MouseButton,
    MouseDownEvent, MouseMoveEvent, Pixels, Role, SharedString, Stateful, Window, div, prelude::*,
    px, rgb,
};
use parallax::parallax_motion::{
    AnimateExt, AnimateListExt, Chain, Curve, CurvedTransition, Curves, Decay, EntryExitTransition,
    FadingTransition, Hero, HeroController, ImplicitExt, JumpingTransition, LayoutExt,
    LayoutTransition, LinearTransition, MaterialRectArcTween, Motion, MotionExt, PageTransition,
    PageTransitions, Presence, Release, SequencedTransition, Spring, Timing,
    chain::{AnimationBuilder, Builder, Preset::*},
    navigator::{BackGestureStyle, EdgeSwipe, Navigator, NavigatorEvent, Route, RouteContext},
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
    /// The implicit screen's list: one key per row, in order; `next_row` is the next new key.
    rows: Vec<usize>,
    next_row: usize,
    /// Which row of `LAYOUTS` the list moves with.
    layout: usize,
    /// The hero screen's own page stack: the grid, then a tile's detail page.
    heroes: Entity<Navigator>,
    navigator: Entity<Navigator>,
    /// The Pages screen's pick: a row of `TRANSITIONS`.
    transition: usize,
}

impl Screens {
    pub fn new(cx: &mut App) -> Self {
        let navigator = cx.new(|cx| Navigator::new([page(0)], cx));
        // The back checks (Android back, browser back) read these lines (docs/android-predictive-back.md,
        // docs/web-history.md).
        cx.subscribe(&navigator, |_, event: &NavigatorEvent, _| {
            log::info!("motion: navigator {event:?}")
        })
        .detach();
        Self {
            curves_played: 0,
            ball: cx.new(|_| Motion::new(px(0.))),
            grab: Grab::Free,
            release: 0,
            chains_played: 0,
            items: vec![1, 2],
            next_item: 3,
            wide: false,
            rows: (0..4).collect(),
            next_row: 4,
            layout: 0,
            heroes: cx.new(|cx| {
                let mut heroes = Navigator::new([grid()], cx);
                heroes.set_hero_controller(
                    HeroController::new().create_rect_tween(MaterialRectArcTween::new),
                    cx,
                );
                heroes
            }),
            navigator,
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

/// Rows of the chains screen's staggered list.
const ROWS: usize = 5;
const NARROW: f32 = 80.;
const WIDE: f32 = 300.;
const TILE: f32 = 80.;
const OPENED: f32 = 240.;

fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    let label = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(0x3a5bd0))
        .child(label)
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

/// Reanimated's layout transition presets the list moves with. To add one: a row.
/// Builds a layout transition.
type Preset = fn() -> LayoutTransition;
const LAYOUTS: [(&str, Preset); 7] = [
    ("linear spring", || {
        LinearTransition::default().springify().into()
    }),
    ("linear", || LinearTransition::default().into()),
    ("sequenced", || SequencedTransition::default().into()),
    ("fading", || FadingTransition::default().into()),
    ("jumping", || JumpingTransition::default().into()),
    ("curved", || CurvedTransition::default().into()),
    ("entry/exit", || EntryExitTransition::default().into()),
];

/// Change a value and it animates there, from wherever it is now: implicit values (width on a spring, colour and
/// corner radius timed) and a label whose box animates to its size. The list's rows move to their new places with
/// a layout transition when a row is inserted, removed (tap it) or the list rotates.
fn implicit(demo: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let wide = demo.screens.wide;
    let timed = Timing::new(Duration::from_millis(400), Curves::EASE_IN_OUT);
    let width = window.animated(
        "implicit-width",
        px(if wide { WIDE } else { NARROW }),
        SPRING,
        cx,
    );
    let colour = Hsla::from(rgb(if wide { 0xd05080 } else { 0x5080d0 }));
    let colour = window.animated("implicit-colour", colour, timed.clone(), cx);
    let radius = window.animated(
        "implicit-radius",
        px(if wide { 30. } else { 4. }),
        timed,
        cx,
    );
    let boxed = div().h(px(60.)).w(width).rounded(radius).bg(colour);
    let label = div()
        .px_2()
        .bg(rgb(0x2a2a2a))
        .child(if wide { "A much longer label" } else { "Short" })
        .animate_size("implicit-label", SPRING);
    let (layout_name, layout) = LAYOUTS[demo.screens.layout];
    let rows = demo.screens.rows.iter().map(|&key| {
        div()
            .id(("row", key))
            .h(px(28.))
            .px_2()
            .rounded_md()
            .bg(rgb(0x2a3a5a))
            .child(format!("Row {key}: tap to remove"))
            .on_click(cx.listener(move |demo, _, _, cx| {
                demo.screens.rows.retain(|&row| row != key);
                cx.notify();
            }))
            .layout(("implicit-row", key), layout())
    });
    let edit = |id: &'static str, label: String, change: fn(&mut Screens)| {
        button(id, label).on_click(cx.listener(move |demo, _, _, cx| {
            change(&mut demo.screens);
            cx.notify();
        }))
    };
    let toggle = edit("toggle-width", "Toggle".into(), |screens| {
        screens.wide = !screens.wide
    });
    let insert = edit("insert-row", "Insert".into(), |screens| {
        let at = screens.next_row % (screens.rows.len() + 1);
        screens.rows.insert(at, screens.next_row);
        screens.next_row += 1;
    });
    let rotate = edit("rotate-rows", "Rotate".into(), |screens| {
        if !screens.rows.is_empty() {
            screens.rows.rotate_left(1);
        }
    });
    let preset = edit(
        "layout-preset",
        format!("Moves: {layout_name}"),
        |screens| {
            screens.layout = (screens.layout + 1) % LAYOUTS.len();
        },
    );
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(toggle)
        .child(boxed)
        .child(div().flex().child(label))
        .child(
            div()
                .flex()
                .gap_2()
                .child(insert)
                .child(rotate)
                .child(preset),
        )
        .children(rows)
        .into_any_element()
}

/// Tap a tile: a detail page is pushed and the tile flies to its large place above both pages (a hero, Material's
/// arc path); tap the large one, Escape, the mouse back button or the platform's back, and it flies back.
fn hero(demo: &Demo, _: &mut Window, _: &mut Context<Demo>) -> AnyElement {
    to_the_sides(demo.screens.heroes.clone()).into_any_element()
}

/// A navigator in the rest of the window, out to its side edges: GPUI hit-tests back gestures, and a back press with
/// no position (Android's back button, the browser's) is delivered at the window's left edge, mid-height, a system
/// back swipe where it starts at an edge (docs/android-predictive-back.md).
fn to_the_sides(navigator: Entity<Navigator>) -> Div {
    div()
        .flex_1()
        .min_h(px(320.))
        .mx_neg_3()
        .overflow_hidden()
        .child(navigator)
}

/// The tiles' colours; a tile's index is its hero tag.
const TILES: [u32; 3] = [0xe0a030, 0x40c080, 0xd05080];

/// A tile's hero: the same tag on the grid and on the detail page.
fn tile(route: &RouteContext, index: usize) -> Hero {
    let colour = TILES[index];
    Hero::new(route, ("tile", index), move |_, _| {
        div()
            .size_full()
            .rounded_md()
            .bg(rgb(colour))
            .into_any_element()
    })
}

/// The grid page: tap a tile to open it.
fn grid() -> Route {
    Route::new(|route, _, _| {
        let tiles = (0..TILES.len()).map(|index| {
            let navigator = route.navigator.clone();
            div()
                .id(("open", index))
                .on_click(move |_, window, cx| {
                    // The navigator is gone only with its window.
                    let _ = navigator.update(cx, |navigator, cx| {
                        navigator.push::<()>(detail(index), window, cx)
                    });
                })
                .child(tile(route, index).size(px(TILE)))
        });
        div()
            .size_full()
            .flex()
            .gap_2()
            .children(tiles)
            .into_any_element()
    })
    .name("grid")
}

/// A tile's detail page: the tile large; tap it to go back.
fn detail(index: usize) -> Route {
    Route::new(move |route, _, _| {
        let navigator = route.navigator.clone();
        div()
            .size_full()
            .flex()
            .justify_center()
            .bg(rgb(0x202020))
            .child(
                div()
                    .id(("close", index))
                    .mt(px(40.))
                    .on_click(move |_, window, cx| {
                        let _ =
                            navigator.update(cx, |navigator, cx| navigator.maybe_pop(window, cx));
                    })
                    .child(tile(route, index).size(px(OPENED))),
            )
            .into_any_element()
    })
    .name(format!("tile {}", index + 1))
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
/// edge drag only where the platform has no back swipe of its own: iOS keeps UIKit's, and Android (a `Predictive`
/// row) keeps the system's predictive back, which owns the screen's edges.
fn picked(choice: Option<PageTransition>, cx: &App) -> PageTransitions {
    let platform = PageTransitions::current(cx);
    let Some(transition) = choice else {
        return platform;
    };
    let edge_swipe = match (transition, platform.transition, platform.back_gesture) {
        (PageTransition::Cupertino, PageTransition::Cupertino, _)
        | (PageTransition::Cupertino, _, BackGestureStyle::Predictive) => platform.edge_swipe,
        (PageTransition::Cupertino, _, BackGestureStyle::Follow) => EdgeSwipe::Cupertino,
        (_, _, _) => EdgeSwipe::Off,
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
        .flex_1()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().flex().flex_wrap().gap_2().children(picker))
        .child(to_the_sides(demo.screens.navigator.clone()))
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
