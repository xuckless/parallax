// Ported from flutter/flutter packages/flutter/test/widgets/heroes_test.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7): the rows that apply to Parallax's navigator, each named after its
// Flutter test. Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// They run the real navigator on GPUI's test platform: a flight's rect is what the controller painted on the last
// frame (the navigator fills the window, so its rects are window rects), a hero's hiding from the controller. Flutter's `pump()` is one frame at the
// same time, `pump(d)` one frame `d` later.

use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{
    AnyElement, AppContext, BackGestureEvent, BackGesturePhase, BackGestureSource, Bounds, Context,
    ElementId, Entity, IntoElement, ParentElement, Pixels, Render, Styled, TestAppContext,
    VisualTestContext, Window, div, point, px, size,
};

use super::{Hero, HeroController, HeroFlightDirection, MaterialRectArcTween};
use crate::{
    Curve, Curves, Error, Lerp,
    navigator::{Navigator, Route, RouteContext},
};

/// MaterialPageRoute's 300 ms, the navigator's default.
const DURATION_MS: u64 = 300;

struct Shell {
    navigator: Entity<Navigator>,
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.navigator.clone())
    }
}

/// A hero's place in its page: (left, top, side).
#[derive(Clone, Copy)]
struct Spot(f32, f32, f32);

impl Spot {
    fn bounds(self) -> Bounds<Pixels> {
        Bounds::new(point(px(self.0), px(self.1)), size(px(self.2), px(self.2)))
    }
}

/// A plain hero child that fills the hero.
fn fill(_: &mut Window, _: &mut gpui::App) -> AnyElement {
    div().size_full().into_any_element()
}

/// A hero at `spot` on `route`'s page.
fn hero_at(route: &RouteContext, tag: &'static str, spot: Spot) -> Hero {
    Hero::new(route, tag, fill)
        .absolute()
        .left(px(spot.0))
        .top(px(spot.1))
        .size(px(spot.2))
}

/// A page with one hero tagged `tag` at `spot`, changed by `hero`.
fn page(
    name: &'static str,
    tag: &'static str,
    spot: Spot,
    hero: impl Fn(Hero) -> Hero + 'static,
) -> Route {
    Route::new(move |route, _, _| {
        div()
            .size_full()
            .child(hero(hero_at(route, tag, spot)))
            .into_any_element()
    })
    .name(name)
}

/// `routes` '/' and '/two': hero 'a' 100 px at y 100, then 150 px at y 150.
const HOME: Spot = Spot(0., 100., 100.);
const TWO: Spot = Spot(0., 150., 150.);
/// '/twoInset': '/two' 50 px to the right.
const TWO_INSET: Spot = Spot(50., 150., 150.);

fn open(cx: &mut TestAppContext, home: Route) -> (Entity<Navigator>, VisualTestContext) {
    let (shell, mut cx) = cx.add_window_view(|_, cx| Shell {
        navigator: cx.new(|cx| Navigator::new([home], cx)),
    });
    let navigator = shell.read_with(&cx, |shell, _| shell.navigator.clone());
    pump(&mut cx, 0);
    (navigator, cx)
}

/// Flutter's `tester.pump(Duration(milliseconds: ms))`: one frame, `ms` later. Returns the frames asked for.
fn pump(cx: &mut VisualTestContext, ms: u64) -> usize {
    cx.advance_clock(Duration::from_millis(ms));
    cx.run_until_parked_with_frame();
    let frames = cx.update(|window, cx| window.run_next_frame_callbacks(cx));
    cx.run_until_parked_with_frame();
    frames
}

/// `pumpAndSettle`.
fn settle(cx: &mut VisualTestContext) {
    assert!((0..200).any(|_| pump(cx, 16) == 0), "never settled");
}

fn push(cx: &mut VisualTestContext, navigator: &Entity<Navigator>, route: Route) {
    cx.update(|window, cx| navigator.update(cx, |n, cx| drop(n.push::<()>(route, window, cx))));
    // The navigator redraws at once: Flutter's first `pump()` after a push.
    cx.run_until_parked_with_frame();
}

fn pop(cx: &mut VisualTestContext, navigator: &Entity<Navigator>) {
    cx.update(|window, cx| navigator.update(cx, |n, cx| n.pop(window, cx)))
        .expect("a route to pop");
    cx.run_until_parked_with_frame();
}

/// The flight's rect on the last frame, if `tag` flew in it.
fn flight(
    cx: &mut VisualTestContext,
    navigator: &Entity<Navigator>,
    tag: &'static str,
) -> Option<Bounds<Pixels>> {
    navigator.read_with(cx, |n, _| n.heroes().flight_rect(&ElementId::from(tag)))
}

/// Which routes' heroes tagged `tag` are hidden, by route name.
fn hidden(
    cx: &mut VisualTestContext,
    navigator: &Entity<Navigator>,
    tag: &'static str,
) -> Vec<String> {
    navigator.read_with(cx, |n, _| {
        n.routes()
            .into_iter()
            .filter(|route| {
                n.heroes()
                    .hidden_in(route.id)
                    .iter()
                    .any(|(hidden, _)| *hidden == ElementId::from(tag))
            })
            .map(|route| route.name.map_or_else(String::new, |name| name.to_string()))
            .collect()
    })
}

fn flights_started(cx: &mut VisualTestContext, navigator: &Entity<Navigator>) -> usize {
    navigator.read_with(cx, |n, _| n.heroes().started)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

fn height(rect: Option<Bounds<Pixels>>) -> f32 {
    rect.map_or(f32::NAN, |rect| f32::from(rect.size.height))
}

#[gpui::test]
fn heroes_animate(cx: &mut TestAppContext) {
    let (navigator, ref mut cx) = open(cx, page("/", "a", HOME, |hero| hero));
    push(cx, &navigator, page("/two", "a", TWO, |hero| hero)); // begin navigation
    // At this stage, the second route is offstage, so that we can form the hero party.
    assert_eq!(flight(cx, &navigator, "a"), None);
    assert!(navigator.read_with(cx, |n, _| n.heroes().is_pending()));
    pump(cx, 0);
    // The heroes have just gone on their journey: both hidden, the flight at the first hero.
    assert_eq!(flight(cx, &navigator, "a"), Some(HOME.bounds()));
    assert_eq!(hidden(cx, &navigator, "a"), ["/", "/two"]);
    pump(cx, 16);
    assert!(flight(cx, &navigator, "a").is_some());
    pump(cx, 1000);
    // The journey has ended: the hero is in the new page; the original stays hidden under it.
    assert_eq!(flight(cx, &navigator, "a"), None);
    assert_eq!(hidden(cx, &navigator, "a"), ["/"]);
    pump(cx, 0);
    assert_eq!(hidden(cx, &navigator, "a"), ["/"]);
}

/// The curves heroes_test.dart runs its curve rows with.
fn curves() -> [(&'static str, Rc<dyn Curve>); 5] {
    [
        ("linear", Rc::new(Curves::LINEAR)),
        ("ease", Rc::new(Curves::EASE)),
        ("linearToEaseOut", Rc::new(Curves::LINEAR_TO_EASE_OUT)),
        (
            "easeInOutCubicEmphasized",
            Rc::new(Curves::EASE_IN_OUT_CUBIC_EMPHASIZED),
        ),
        ("fastOutSlowIn", Rc::new(Curves::FAST_OUT_SLOW_IN)),
    ]
}

fn with_curve(curve: Option<Rc<dyn Curve>>) -> impl Fn(Hero) -> Hero + 'static {
    move |hero| match &curve {
        Some(curve) => {
            let curve = curve.clone();
            hero.curve(move |t| curve.transform(t))
        }
        None => hero,
    }
}

/// "Default Hero animation is fastOutSlowIn", "Heroes animation curve is customizable with curve=$curve".
#[gpui::test]
fn heroes_animation_curve(cx: &mut TestAppContext) {
    let rows = std::iter::once(("Default Hero animation is fastOutSlowIn", None))
        .chain(curves().map(|(name, curve)| (name, Some(curve))));
    for (name, curve) in rows {
        let (navigator, ref mut cx) = open(cx, page("/", "a", HOME, with_curve(curve.clone())));
        push(
            cx,
            &navigator,
            page("/two", "a", TWO, with_curve(curve.clone())),
        );
        pump(cx, 0);
        pump(cx, 0);
        let expected: Rc<dyn Curve> = curve.unwrap_or(Rc::new(Curves::FAST_OUT_SLOW_IN));
        let (initial, delta) = (HOME.2, TWO.2 - HOME.2);
        for quarter in 1..=4 {
            pump(cx, DURATION_MS / 4);
            let t = quarter as f32 / 4.;
            let expected = expected.transform(t) * delta + initial;
            // At 1.0 the flight has landed: the hero is in its page.
            let got = height(flight(cx, &navigator, "a").or(Some(TWO.bounds())));
            assert!(
                near(got, expected),
                "curve={name} at {t}: {got} != {expected}"
            );
        }
    }
}

/// `verifyPoppedHeroCurve`: "Default popped hero uses fastOutSlowIn curve", "popped hero curve is customizable with
/// reverseCurve=$reverseCurve" (curve linear), "popped hero uses flipped curve=$curve when reverseCurve is not
/// specified": (name, curve, reverse curve); the hero is given `reverseCurve?.flipped`.
#[gpui::test]
fn popped_hero_curve(cx: &mut TestAppContext) {
    let linear: Rc<dyn Curve> = Rc::new(Curves::LINEAR);
    let rows = std::iter::once((
        "Default popped hero uses fastOutSlowIn curve".to_string(),
        Rc::new(Curves::FAST_OUT_SLOW_IN) as Rc<dyn Curve>,
        None,
    ))
    .chain(curves().map(|(name, reverse)| {
        (
            format!("reverseCurve={name}"),
            linear.clone(),
            Some(reverse),
        )
    }))
    .chain(curves().map(|(name, curve)| (format!("flipped curve={name}"), curve, None)));
    for (name, curve, reverse_curve) in rows {
        let hero = {
            let (curve, reverse_curve) = (curve.clone(), reverse_curve.clone());
            move |hero: Hero| {
                let hero = with_curve(Some(curve.clone()))(hero);
                match reverse_curve.clone() {
                    Some(reverse) => hero.reverse_curve(move |t| 1.0 - reverse.transform(1.0 - t)),
                    None => hero,
                }
            }
        };
        let (navigator, ref mut cx) = open(cx, page("/", "test", Spot(0., 0., 100.), hero.clone()));
        push(cx, &navigator, page("/2", "test", Spot(0., 0., 200.), hero));
        settle(cx);
        pop(cx, &navigator);
        pump(cx, 0);
        pump(cx, 0);
        let expected = reverse_curve.unwrap_or(curve);
        for quarter in 1..=4 {
            pump(cx, DURATION_MS / 4);
            let t = quarter as f32 / 4.;
            let expected = f32::lerp(200., 100., expected.transform(t));
            let got = height(flight(cx, &navigator, "test").or(Some(Spot(0., 0., 100.).bounds())));
            assert!(near(got, expected), "{name} at {t}: {got} != {expected}");
        }
    }
}

#[gpui::test]
fn hero_push_transition_interrupted_by_a_pop(cx: &mut TestAppContext) {
    let (navigator, ref mut cx) = open(cx, page("/", "a", HOME, |hero| hero));
    push(cx, &navigator, page("/two", "a", TWO, |hero| hero));
    pump(cx, 0);
    pump(cx, 0);
    let (initial, last) = (HOME.2, TWO.2);
    pump(cx, DURATION_MS / 2);
    let mid = height(flight(cx, &navigator, "a"));
    assert!(mid > initial && mid < last, "{mid}");
    // Pop before the push finished: the flight turns around.
    pop(cx, &navigator);
    pump(cx, 0);
    pump(cx, 50);
    let before_mid = height(flight(cx, &navigator, "a"));
    assert!(before_mid < mid && before_mid > initial, "{before_mid}");
    pump(cx, 99);
    assert!(
        (height(flight(cx, &navigator, "a")) - initial).abs() < 2.,
        "back at the start"
    );
    pump(cx, DURATION_MS);
    // The flight is finished. We're back to where we started.
    assert_eq!(flight(cx, &navigator, "a"), None);
    assert_eq!(hidden(cx, &navigator, "a"), Vec::<String>::new());
    assert_eq!(navigator.read_with(cx, |n, _| n.routes().len()), 1);
}

#[gpui::test]
fn hero_pop_transition_interrupted_by_a_push(cx: &mut TestAppContext) {
    let (navigator, ref mut cx) = open(cx, page("/", "a", HOME, |hero| hero));
    push(cx, &navigator, page("/two", "a", TWO, |hero| hero));
    settle(cx);
    pop(cx, &navigator);
    pump(cx, 0);
    pump(cx, 0);
    let (initial, last) = (TWO.2, HOME.2);
    pump(cx, 150);
    let at_150 = height(flight(cx, &navigator, "a"));
    assert!(at_150 < initial && at_150 > last, "{at_150}");
    // Push '/two' again before the pop finished: the flight heads back to it.
    push(cx, &navigator, page("/two", "a", TWO, |hero| hero));
    pump(cx, 0);
    pump(cx, 0);
    pump(cx, 50);
    let at_200 = height(flight(cx, &navigator, "a"));
    assert!(at_200 > at_150, "{at_200} > {at_150}");
    pump(cx, DURATION_MS * 2);
    assert_eq!(flight(cx, &navigator, "a"), None);
    assert_eq!(hidden(cx, &navigator, "a"), ["/"]);
}

#[gpui::test]
fn pop_interrupts_push_reverses_flight(cx: &mut TestAppContext) {
    let arc = |hero: Hero| hero.create_rect_tween(MaterialRectArcTween::new);
    let (navigator, ref mut cx) = open(cx, page("/", "a", HOME, arc));
    push(cx, &navigator, page("/twoInset", "a", TWO_INSET, arc));
    pump(cx, 0);
    pump(cx, 0);
    let mut xs = vec![f32::from(
        flight(cx, &navigator, "a").expect("flying").origin.x,
    )];
    // Flight begins lined up with the first hero.
    assert_eq!(xs[0], HOME.0);
    for _ in 0..4 {
        pump(cx, DURATION_MS / 10);
        xs.push(f32::from(
            flight(cx, &navigator, "a").expect("flying").origin.x,
        ));
    }
    pop(cx, &navigator);
    // The hero takes the same path back: no jump where the push was interrupted, and it ends where the push started.
    pump(cx, 0);
    for (step, x) in xs.iter().rev().enumerate() {
        if step > 0 {
            pump(cx, DURATION_MS / 10);
        }
        let got = f32::from(flight(cx, &navigator, "a").map_or(px(HOME.0), |rect| rect.origin.x));
        assert!((got - x).abs() < 0.5, "step {step}: {got} != {x}");
    }
}

/// A route whose hero 'H' (200 px) is there while `includes` is set.
fn route_with_hero(includes: Rc<Cell<bool>>) -> Route {
    Route::new(move |route, _, _| {
        let card = div().size_full();
        match includes.get() {
            true => card.child(hero_at(route, "H", Spot(0., 0., 200.))),
            false => card,
        }
        .into_any_element()
    })
}

#[gpui::test]
fn destination_hero_disappears_mid_flight(cx: &mut TestAppContext) {
    let route_includes_hero = Rc::new(Cell::new(true));
    let (navigator, ref mut cx) = open(cx, page("/", "H", Spot(0., 0., 100.), |hero| hero));
    push(cx, &navigator, route_with_hero(route_includes_hero.clone()));
    pump(cx, 0);
    pump(cx, 0);
    pump(cx, 10);
    let mid = height(flight(cx, &navigator, "H"));
    assert!(mid > 100. && mid < 200., "{mid}");
    pump(cx, DURATION_MS);
    pump(cx, 0);
    assert_eq!(flight(cx, &navigator, "H"), None);
    // Pop, then remove the route's hero mid-flight: the flight lands on the home hero.
    pop(cx, &navigator);
    pump(cx, 0);
    pump(cx, 0);
    pump(cx, 10);
    let mid = height(flight(cx, &navigator, "H"));
    assert!(mid < 200. && mid > 100., "{mid}");
    route_includes_hero.set(false);
    navigator.update(cx, |_, cx| cx.notify());
    pump(cx, 0);
    pump(cx, DURATION_MS);
    assert_eq!(flight(cx, &navigator, "H"), None);
    assert_eq!(hidden(cx, &navigator, "H"), Vec::<String>::new());
}

/// "Destination hero scrolls out of view mid-flight" and "Aborted flight": once the destination is gone, the shuttle
/// keeps flying while it fades out over the rest of the flight.
#[gpui::test]
fn destination_hero_vanishes_mid_flight_and_the_shuttle_fades(cx: &mut TestAppContext) {
    let route_includes_hero = Rc::new(Cell::new(true));
    let (navigator, ref mut cx) = open(cx, page("/", "H", Spot(0., 0., 100.), |hero| hero));
    push(cx, &navigator, route_with_hero(route_includes_hero.clone()));
    pump(cx, 0);
    pump(cx, 0);
    pump(cx, 100);
    let opacity = |cx: &mut VisualTestContext| {
        navigator.read_with(cx, |n, _| n.heroes().flights().first().map(|f| f.opacity))
    };
    assert_eq!(opacity(cx), Some(1.));
    route_includes_hero.set(false);
    navigator.update(cx, |_, cx| cx.notify());
    // The frame after the hero went, the fade starts at the flight's progress.
    pump(cx, 16);
    pump(cx, 50);
    let fading = opacity(cx).expect("still flying");
    assert!(fading < 1. && fading > 0., "{fading}");
    assert!(flight(cx, &navigator, "H").is_some());
    pump(cx, DURATION_MS);
    assert_eq!(flight(cx, &navigator, "H"), None);
}

#[gpui::test]
fn destination_hero_scrolls_mid_flight(cx: &mut TestAppContext) {
    let offset = Rc::new(Cell::new(0.));
    let (navigator, ref mut cx) = open(cx, page("/", "H", Spot(0., 200., 100.), |hero| hero));
    let scroll = offset.clone();
    push(
        cx,
        &navigator,
        Route::new(move |route, _, _| {
            div()
                .size_full()
                .child(hero_at(route, "H", Spot(0., 100. - scroll.get(), 200.)))
                .into_any_element()
        }),
    );
    pump(cx, 0);
    pump(cx, 0);
    let y = |cx: &mut VisualTestContext| {
        f32::from(flight(cx, &navigator, "H").map_or(px(f32::NAN), |rect| rect.origin.y))
    };
    assert_eq!(y(cx), 200.);
    pump(cx, 100);
    let at_100 = y(cx);
    assert!(at_100 < 200. && at_100 > 100., "{at_100}");
    // Scroll the target upwards by 25 pixels: the flight is redirected from 100 to 75.
    offset.set(25.);
    navigator.update(cx, |_, cx| cx.notify());
    pump(cx, 0);
    pump(cx, 10);
    let at_110 = y(cx);
    assert!(at_110 < at_100 && at_110 > 75., "{at_110}");
    pump(cx, DURATION_MS);
    assert_eq!(flight(cx, &navigator, "H"), None);
    let id = super::hero_bounds_id(
        navigator.entity_id(),
        navigator.read_with(cx, |n, _| n.routes()[1].id),
        &ElementId::from("H"),
    );
    let landed = cx
        .update(|window, _| window.previous_bounds(&id))
        .expect("the hero");
    assert_eq!(
        f32::from(landed.origin.y),
        75.,
        "100 less 25 for the scroll"
    );
}

/// "Can override flight shuttle in to hero", "Can override flight shuttle in from hero", "toHero's shuttle builder
/// over fromHero's shuttle builder": (name, from builds a shuttle, to builds a shuttle, shuttle seen).
#[gpui::test]
fn flight_shuttle_builders(cx: &mut TestAppContext) {
    let rows = [
        (
            "Can override flight shuttle in to hero",
            false,
            true,
            Some("to"),
        ),
        (
            "Can override flight shuttle in from hero",
            true,
            false,
            Some("from"),
        ),
        (
            "toHero's shuttle builder over fromHero's shuttle builder",
            true,
            true,
            Some("to"),
        ),
        (
            "no shuttle builder: the destination's child",
            false,
            false,
            None,
        ),
    ];
    for (name, from_builds, to_builds, expected) in rows {
        let seen = Rc::new(Cell::new(None::<&'static str>));
        let with = |builds: bool, label: &'static str| {
            let seen = seen.clone();
            move |hero: Hero| match builds {
                true => {
                    let seen = seen.clone();
                    hero.flight_shuttle_builder(move |flight, window, cx| {
                        assert_eq!(flight.direction, HeroFlightDirection::Push);
                        seen.set(Some(label));
                        (flight.to_hero)(window, cx)
                    })
                }
                false => hero,
            }
        };
        let (navigator, ref mut cx) = open(cx, page("/", "a", HOME, with(from_builds, "from")));
        push(
            cx,
            &navigator,
            page("/two", "a", TWO, with(to_builds, "to")),
        );
        pump(cx, 0);
        pump(cx, 0);
        pump(cx, 10);
        assert!(flight(cx, &navigator, "a").is_some(), "{name}");
        assert_eq!(seen.get(), expected, "{name}");
    }
}

#[gpui::test]
fn can_override_flight_launch_pads(cx: &mut TestAppContext) {
    let shown = Rc::new(std::cell::RefCell::new(Vec::new()));
    let pad = |label: &'static str| {
        let shown = shown.clone();
        move |hero: Hero| {
            let shown = shown.clone();
            hero.placeholder_builder(move |size, _, _, _| {
                shown.borrow_mut().push((label, f32::from(size.width)));
                div().into_any_element()
            })
        }
    };
    let (navigator, ref mut cx) = open(cx, page("/", "a", HOME, pad("Venom")));
    push(cx, &navigator, page("/two", "a", TWO, pad("Joker")));
    pump(cx, 0);
    pump(cx, 10);
    // Both heroes show their placeholders, at the size they took off with.
    let shown = shown.borrow().clone();
    assert!(shown.contains(&("Venom", HOME.2)), "{shown:?}");
    assert!(shown.contains(&("Joker", TWO.2)), "{shown:?}");
}

#[gpui::test]
fn one_route_two_heroes_same_tag_throws(cx: &mut TestAppContext) {
    let (navigator, ref mut cx) = open(
        cx,
        Route::new(|route, _, _| {
            div()
                .child(hero_at(route, "a", HOME))
                .child(hero_at(route, "a", TWO))
                .into_any_element()
        }),
    );
    push(cx, &navigator, page("/two", "a", TWO, |hero| hero));
    pump(cx, 0);
    pump(cx, 0);
    let home = navigator.read_with(cx, |n, _| n.routes()[0].id);
    assert_eq!(
        navigator.update(cx, |n, _| n.take_hero_error()),
        Some(Error::DuplicateHeroTag {
            tag: "a".into(),
            route: home,
        })
    );
    assert_eq!(flight(cx, &navigator, "a"), None);
}

/// Not a Flutter row: heroes fly only between equal tags.
#[gpui::test]
fn no_flight_when_tags_differ(cx: &mut TestAppContext) {
    let (navigator, ref mut cx) = open(cx, page("/", "a", HOME, |hero| hero));
    push(cx, &navigator, page("/two", "b", TWO, |hero| hero));
    pump(cx, 0);
    pump(cx, 0);
    pump(cx, 16);
    assert_eq!(
        (flight(cx, &navigator, "a"), flight(cx, &navigator, "b")),
        (None, None)
    );
    assert_eq!(flights_started(cx, &navigator), 0);
}

/// Reduce motion: no flight, the heroes move with their pages.
#[gpui::test]
fn reduce_motion_flies_no_hero(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (navigator, ref mut cx) = open(cx, page("/", "a", HOME, |hero| hero));
    push(cx, &navigator, page("/two", "a", TWO, |hero| hero));
    settle(cx);
    assert_eq!(flights_started(cx, &navigator), 0);
    assert_eq!(hidden(cx, &navigator, "a"), Vec::<String>::new());
}

/// After a flight the window gets no frames (Gate 7's idle rule).
#[gpui::test]
fn no_frames_after_a_flight(cx: &mut TestAppContext) {
    let (navigator, ref mut cx) = open(cx, page("/", "a", HOME, |hero| hero));
    push(cx, &navigator, page("/two", "a", TWO, |hero| hero));
    settle(cx);
    assert_eq!(flights_started(cx, &navigator), 1);
    assert_eq!(pump(cx, 16), 0);
    pop(cx, &navigator);
    settle(cx);
    assert_eq!(flights_started(cx, &navigator), 2);
    assert_eq!(pump(cx, 16), 0);
    assert_eq!(hidden(cx, &navigator, "a"), Vec::<String>::new());
}

/// `createRectTween` on the controller: `MaterialApp`'s arc path ("Hero createRectTween").
#[gpui::test]
fn hero_create_rect_tween(cx: &mut TestAppContext) {
    let (navigator, ref mut cx) = open(cx, page("/", "a", HOME, |hero| hero));
    cx.update(|_, cx| {
        navigator.update(cx, |n, cx| {
            n.set_hero_controller(
                HeroController::new().create_rect_tween(MaterialRectArcTween::new),
                cx,
            )
        })
    });
    push(
        cx,
        &navigator,
        page("/twoInset", "a", TWO_INSET, |hero| hero),
    );
    pump(cx, 0);
    pump(cx, 0);
    let tween = MaterialRectArcTween::new(HOME.bounds(), TWO_INSET.bounds());
    for quarter in 1..=3 {
        pump(cx, DURATION_MS / 4);
        let t = Curves::FAST_OUT_SLOW_IN.transform(quarter as f32 / 4.);
        let expected = tween.lerp(t);
        let got = flight(cx, &navigator, "a").expect("flying");
        assert!(
            f32::from((got.origin - expected.origin).x).abs() < 1e-3
                && f32::from((got.origin - expected.origin).y).abs() < 1e-3,
            "at {quarter}/4: {got:?} != {expected:?}"
        );
    }
}

fn back(cx: &mut VisualTestContext, phase: BackGesturePhase, progress: f32) {
    cx.update(|window, cx| {
        window.dispatch_event(
            gpui::InputEvent::to_platform_input(BackGestureEvent::new(
                phase,
                point(px(0.), px(200.)),
                progress,
                BackGestureSource::EdgeSwipe,
            )),
            cx,
        );
    });
}

fn gesture_heroes(
    cx: &mut TestAppContext,
    on_gestures: bool,
) -> (Entity<Navigator>, VisualTestContext) {
    let hero = move |hero: Hero| hero.transition_on_user_gestures(on_gestures);
    let (navigator, mut cx) = open(cx, page("/", "a", HOME, hero));
    push(&mut cx, &navigator, page("/two", "a", TWO, hero));
    settle(&mut cx);
    (navigator, cx)
}

#[gpui::test]
fn heroes_do_not_transition_on_back_gestures_by_default(cx: &mut TestAppContext) {
    let (navigator, ref mut cx) = gesture_heroes(cx, false);
    assert_eq!(hidden(cx, &navigator, "a"), ["/"]);
    back(cx, BackGesturePhase::Started, 0.);
    back(cx, BackGesturePhase::Progressed, 0.5);
    pump(cx, 16);
    // Both heroes are seated in their pages.
    assert_eq!(flight(cx, &navigator, "a"), None);
    assert_eq!(hidden(cx, &navigator, "a"), Vec::<String>::new());
    pump(cx, 100);
    assert_eq!(flight(cx, &navigator, "a"), None);
}

#[gpui::test]
fn heroes_can_transition_on_gesture_in_one_frame(cx: &mut TestAppContext) {
    let (navigator, ref mut cx) = gesture_heroes(cx, true);
    back(cx, BackGesturePhase::Started, 0.);
    back(cx, BackGesturePhase::Progressed, 0.25);
    pump(cx, 0);
    // We're going to page 1, so page 1's hero flies, following the gesture.
    // The route follows the finger at 0.75; its status stays forward, so the forward curve applies.
    let expected = Bounds::lerp(
        TWO.bounds(),
        HOME.bounds(),
        1. - Curves::FAST_OUT_SLOW_IN.transform(0.75),
    );
    assert_eq!(flight(cx, &navigator, "a"), Some(expected));
    back(cx, BackGesturePhase::Progressed, 0.75);
    pump(cx, 0);
    assert!(flight(cx, &navigator, "a").is_some());
    back(cx, BackGesturePhase::Committed, 0.75);
    settle(cx);
    // The hero is back in its page.
    assert_eq!(flight(cx, &navigator, "a"), None);
    assert_eq!(hidden(cx, &navigator, "a"), Vec::<String>::new());
    assert_eq!(navigator.read_with(cx, |n, _| n.routes().len()), 1);
    // On an iOS back swipe and snap, only a single flight should take place.
    assert_eq!(flights_started(cx, &navigator), 2);
}

#[gpui::test]
fn heroes_animate_should_hide_destination_hero_and_display_original_hero_in_case_of_dismissed(
    cx: &mut TestAppContext,
) {
    let (navigator, ref mut cx) = gesture_heroes(cx, true);
    back(cx, BackGesturePhase::Started, 0.);
    back(cx, BackGesturePhase::Progressed, 0.1);
    pump(cx, 0);
    assert!(flight(cx, &navigator, "a").is_some());
    back(cx, BackGesturePhase::Cancelled, 0.1);
    settle(cx);
    // We go back to the second page: its hero shows, the first stays hidden under it.
    assert_eq!(flight(cx, &navigator, "a"), None);
    assert_eq!(hidden(cx, &navigator, "a"), ["/"]);
    assert_eq!(navigator.read_with(cx, |n, _| n.routes().len()), 2);
}

#[gpui::test]
fn remove_user_gesture_driven_flights_when_the_gesture_is_invalid(cx: &mut TestAppContext) {
    let (navigator, ref mut cx) = gesture_heroes(cx, true);
    for _ in 0..2 {
        // A swipe that never moves toward a pop.
        back(cx, BackGesturePhase::Started, 0.);
        pump(cx, 0);
        back(cx, BackGesturePhase::Cancelled, 0.);
        settle(cx);
        assert!(!navigator.read_with(cx, |n, _| n.heroes().is_flying()));
    }
    assert_eq!(navigator.read_with(cx, |n, _| n.routes().len()), 2);
}
