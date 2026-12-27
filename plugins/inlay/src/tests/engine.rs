//! The engine's scenarios. A row: the step's name, what the app (or a view) does in it, what the views then heard.

use std::time::Duration;

use parallax::gpui::{Entity, Render, TestAppContext, VisualTestContext};

use super::fake::*;
use crate::engine::Engine;
use crate::{Error, NativeObject};

type Step<const KIND: usize> = (
    &'static str,
    fn(&mut Page<KIND>, &World),
    &'static [&'static str],
);

fn play<const KIND: usize>(
    page: &Entity<Page<KIND>>,
    world: &World,
    cx: &mut VisualTestContext,
    steps: &[Step<KIND>],
) where
    Page<KIND>: Render,
{
    for (step, change, heard) in steps {
        page.update(cx, |page, cx| {
            change(page, world);
            cx.notify();
        });
        // The page's frame, then what the views reported meanwhile.
        cx.run_frame();
        cx.run_until_parked_with_frame();
        assert_eq!(world.take_log(), *heard, "{step}");
    }
}

/// Whether `id`'s placeholder shows.
fn placeholder(id: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds(id).is_some()
}

#[parallax::gpui::test]
fn a_shown_view_hears_what_changed_and_a_pooled_one_everything(cx: &mut TestAppContext) {
    let (page, world, ref mut cx) = open::<CONTROL>(&[("a", VISIBLE), ("b", FAR)], cx);
    assert_eq!(
        world.take_log(),
        [
            "control1 made",
            "control1 label=a",
            "control1 on=false",
            "control1 player=None",
            "control1 Visible"
        ],
        "a new view gets all of its props"
    );
    assert!(
        !placeholder("a", cx),
        "a kind that reports no first frame shows at once"
    );
    assert!(placeholder("b", cx));
    play(
        &page,
        &world,
        cx,
        &[
            ("nothing changed", |_, _| {}, &[]),
            (
                "one prop",
                |page, _| page.row("a").props.on = true,
                &["control1 on=true"],
            ),
            (
                "out of sight, still near",
                |page, _| page.row("a").top = NEAR,
                &["control1 Near"],
            ),
            (
                "back in sight",
                |page, _| page.row("a").top = VISIBLE,
                &["control1 Visible"],
            ),
            (
                "far: it goes to the pool",
                |page, _| page.row("a").top = FAR,
                &["control1 Far"],
            ),
            (
                "another row gets it, and all of its props: the view may have changed unheard",
                |page, _| page.row("b").top = NEAR,
                &[
                    "control1 reset",
                    "control1 label=b",
                    "control1 on=false",
                    "control1 player=None",
                    "control1 Near",
                ],
            ),
            (
                "the pool is empty, so the first row gets a new one",
                |page, _| page.row("a").top = VISIBLE,
                &[
                    "control2 made",
                    "control2 label=a",
                    "control2 on=true",
                    "control2 player=None",
                    "control2 Visible",
                ],
            ),
            (
                "a row taken out of the page gives its view back",
                |page, _| page.rows.retain(|row| row.id != "a"),
                &["control2 Far"],
            ),
        ],
    );
}

#[parallax::gpui::test]
fn an_event_reaches_the_app_and_a_refused_value_goes_back(cx: &mut TestAppContext) {
    let (page, world, ref mut cx) = open::<CONTROL>(&[("a", VISIBLE), ("b", FAR)], cx);
    world.take_log();
    play(
        &page,
        &world,
        cx,
        &[
            (
                "the app takes the value: the view has it already",
                |_, world| toggle(&world.sender("control1"), true),
                &["app hears a true"],
            ),
            (
                "the app keeps its own: the view gets it back",
                |page, world| {
                    page.accepts = false;
                    toggle(&world.sender("control1"), false);
                },
                &["app hears a false", "control1 on=true"],
            ),
            (
                "an event the kind does not have",
                |_, world| world.sender("control1").send_event(1, Vec::new()),
                &[],
            ),
            (
                "an event cut short",
                |_, world| world.sender("control1").send_event(0, Vec::new()),
                &[],
            ),
            (
                "an event of the row before, heard once the view is another row's",
                |page, world| {
                    toggle(&world.sender("control1"), true);
                    page.row("a").top = FAR;
                    page.row("b").top = VISIBLE;
                },
                &[
                    "control1 Far",
                    "control1 reset",
                    "control1 label=b",
                    "control1 on=false",
                    "control1 player=None",
                    "control1 Visible",
                ],
            ),
            (
                "an event of a view in the pool",
                |page, _| page.row("b").top = FAR,
                &["control1 Far"],
            ),
            (
                "nobody holds it",
                |_, world| toggle(&world.sender("control1"), true),
                &[],
            ),
        ],
    );
}

#[parallax::gpui::test]
fn commands_reach_the_view_the_inlay_has(cx: &mut TestAppContext) {
    let (page, world, ref mut cx) = open::<CONTROL>(&[("a", VISIBLE)], cx);
    world.take_log();
    let sender = page.update(cx, |page, _| page.row("a").sender.clone());
    let mut send = |top: f32, sent: bool, heard: &[&str]| {
        page.update(cx, |page, cx| {
            page.row("a").top = top;
            cx.notify();
        });
        cx.run_until_parked_with_frame();
        world.take_log();
        let result = cx.update(|_, cx| sender.send_command(Flash(3), cx));
        match sent {
            true => assert!(result.is_ok()),
            false => assert!(matches!(result, Err(Error::NoLiveView("control")))),
        }
        assert_eq!(world.take_log(), heard);
    };
    send(VISIBLE, true, &["control1 command 7: 3"]);
    send(FAR, false, &[]);
    send(VISIBLE, true, &["control1 command 7: 3"]);
}

#[parallax::gpui::test]
fn a_kept_view_sleeps_and_the_cap_takes_the_one_unseen_longest(cx: &mut TestAppContext) {
    let rows = [("c", FAR), ("a", VISIBLE), ("b", VISIBLE)];
    let (page, world, ref mut cx) = open::<PAGE>(&rows, cx);
    world.take_log();
    assert!(placeholder("a", cx), "until its first frame");
    play(
        &page,
        &world,
        cx,
        &[
            (
                "its first frame",
                |_, world| world.sender("page1").first_frame_drawn(),
                &[],
            ),
            (
                "b out of sight, asleep",
                |page, _| page.row("b").top = FAR,
                &["page2 Far"],
            ),
            ("then a", |page, _| page.row("a").top = FAR, &["page1 Far"]),
            (
                "c near: with no room it is not made ahead",
                |page, _| page.row("c").top = NEAR,
                &[],
            ),
            (
                "c in sight: b goes, unseen the longest",
                |page, _| page.row("c").top = VISIBLE,
                &[
                    "page3 made",
                    "page2 leaves",
                    "page2 gone",
                    "page3 label=c",
                    "page3 on=false",
                    "page3 player=None",
                    "page3 Visible",
                ],
            ),
            (
                "a wakes with what it had",
                |page, _| page.row("a").top = VISIBLE,
                &["page1 Visible"],
            ),
            (
                "b too, all three in sight: none can go",
                |page, _| page.row("b").top = VISIBLE,
                &[
                    "page4 made",
                    "page4 label=b",
                    "page4 on=false",
                    "page4 player=None",
                    "page4 Visible",
                ],
            ),
            (
                "a row taken out of the page takes its view with it",
                |page, _| page.rows.retain(|row| row.id != "a"),
                &["page1 leaves", "page1 gone"],
            ),
        ],
    );
    assert!(placeholder("b", cx), "the new one has not drawn");
}

#[parallax::gpui::test]
fn a_view_the_os_refuses_or_that_breaks_leaves_the_placeholder(cx: &mut TestAppContext) {
    let (page, world, ref mut cx) = open::<CONTROL>(&[("a", FAR)], cx);
    const MADE: [&str; 5] = [
        "control1 made",
        "control1 label=a",
        "control1 on=false",
        "control1 player=None",
        "control1 Visible",
    ];
    play(
        &page,
        &world,
        cx,
        &[(
            "the OS refuses",
            |page, world| {
                world.refuse(true);
                page.row("a").top = VISIBLE;
            },
            &[],
        )],
    );
    assert!(placeholder("a", cx));
    play(
        &page,
        &world,
        cx,
        &[
            (
                "not asked again in sight",
                |_, world| world.refuse(false),
                &[],
            ),
            ("out of sight", |page, _| page.row("a").top = FAR, &[]),
            (
                "asked again on the way back",
                |page, _| page.row("a").top = VISIBLE,
                &MADE,
            ),
        ],
    );
    assert!(!placeholder("a", cx));
    play(
        &page,
        &world,
        cx,
        &[(
            "the view breaks",
            |_, world| world.sender("control1").view_failed("no reason"),
            &["control1 leaves", "control1 gone"],
        )],
    );
    assert!(placeholder("a", cx));
}

#[parallax::gpui::test]
fn a_lost_graphics_device_gets_another_view(cx: &mut TestAppContext) {
    let (page, world, ref mut cx) = open::<CONTROL>(&[("a", VISIBLE)], cx);
    world.take_log();
    play(
        &page,
        &world,
        cx,
        &[
            (
                "in an inlay: another at once",
                |_, world| world.sender("control1").graphics_device_lost(),
                &[
                    "control1 leaves",
                    "control2 made",
                    "control1 gone",
                    "control2 label=a",
                    "control2 on=false",
                    "control2 player=None",
                    "control2 Visible",
                ],
            ),
            (
                "to the pool",
                |page, _| page.row("a").top = FAR,
                &["control2 Far"],
            ),
            (
                "in the pool: no inlay may get it",
                |_, world| world.sender("control2").graphics_device_lost(),
                &["control2 leaves", "control2 gone"],
            ),
        ],
    );
}

/// On the test platform's clock, which only the test moves.
#[parallax::gpui::test]
fn a_pool_is_made_ahead_one_view_at_a_time(cx: &mut TestAppContext) {
    let (_page, world, cx) = open::<WARMED>(&[("a", FAR)], cx);
    for (step, made) in [
        ("nothing in the first frame", &[] as &[&str]),
        ("one", &["warmed1 made"]),
        ("and one", &["warmed2 made"]),
        ("up to the spec's number", &[]),
    ] {
        assert_eq!(world.take_log(), made, "{step}");
        cx.advance_clock(Duration::from_millis(32));
        cx.run_until_parked_with_frame();
    }
}

#[parallax::gpui::test]
fn a_frame_is_one_batch_however_many_inlays_changed(cx: &mut TestAppContext) {
    let rows = [("a", VISIBLE), ("b", VISIBLE), ("c", VISIBLE)];
    let (page, world, ref mut cx) = open::<CONTROL>(&rows, cx);
    let batches = |cx: &mut VisualTestContext| cx.update(|_, cx| Engine::of(cx).clock());
    let before = batches(cx);
    world.take_log();
    page.update(cx, |page, cx| {
        for row in &mut page.rows {
            row.props.on = true;
        }
        cx.notify();
    });
    cx.run_until_parked_with_frame();
    assert_eq!(
        world.take_log(),
        ["control1 on=true", "control2 on=true", "control3 on=true"]
    );
    assert_eq!(batches(cx) - before, 1);
}

/// A handle in a pooled view's props would keep its object (a video's player) alive for good.
#[parallax::gpui::test]
fn an_object_goes_with_the_last_view_that_shows_it(cx: &mut TestAppContext) {
    let (page, world, ref mut cx) = open::<VIDEO>(&[("a", VISIBLE)], cx);
    let player = cx
        .update(|window, cx| NativeObject::new(Player(Props::new("film")), window, cx))
        .unwrap();
    player.on_event({
        let world = world.clone();
        move |_, event, _| world.log(format!("app hears the player {}", event.0))
    });
    cx.run_until_parked_with_frame();
    world.take_log();
    page.update(cx, |page, cx| {
        page.row("a").props.player = Some(player.clone());
        cx.notify();
    });
    cx.run_until_parked_with_frame();
    assert_eq!(world.take_log(), ["video1 player=Some(\"player1\")"]);

    toggle(&world.sender("player1"), true);
    cx.run_until_parked_with_frame();
    assert!(player.props().0.on, "what the OS made of it");
    cx.update(|_, cx| {
        player.update_props(cx, |props| props.0.label = "next".into());
        player.send_command(Flash(1), cx);
        player.update_props(cx, |props| props.0.on = false);
    });
    assert_eq!(
        world.take_log(),
        [
            "app hears the player true",
            "player1 label=next",
            "player1 command 7: 1",
            "player1 on=false"
        ],
    );

    drop(player);
    play(
        &page,
        &world,
        cx,
        &[
            ("the view's props still hold it", |_, _| {}, &[]),
            (
                "the app lets go of it while the view is in sight",
                |page, _| page.row("a").props.label = "b".into(),
                &["video1 label=b"],
            ),
            (
                "the row lets go, its view in the pool does not hold on",
                |page, _| {
                    let row = page.row("a");
                    row.props.player = None;
                    row.top = FAR;
                },
                &["video1 Far", "player1 gone"],
            ),
            (
                "the next row's view gets every prop",
                |page, _| page.row("a").top = VISIBLE,
                &[
                    "video1 reset",
                    "video1 label=b",
                    "video1 on=false",
                    "video1 player=None",
                    "video1 Visible",
                ],
            ),
        ],
    );
}

#[parallax::gpui::test]
fn a_closed_window_leaves_no_view(cx: &mut TestAppContext) {
    let (page, world, ref mut cx) = open::<CONTROL>(&[("a", VISIBLE), ("b", VISIBLE)], cx);
    page.update(cx, |page, cx| {
        page.row("b").top = FAR;
        cx.notify();
    });
    cx.run_until_parked_with_frame();
    world.take_log();
    cx.update(|window, _| window.remove_window());
    cx.run_until_parked_with_frame();
    let log = world.take_log();
    for gone in ["control1 gone", "control2 gone"] {
        assert!(log.iter().any(|line| line == gone), "{gone}: {log:?}");
    }
    // What a closed window's view still says is nobody's.
    toggle(&world.sender("control1"), true);
    cx.run_until_parked_with_frame();
    assert_eq!(world.take_log(), [] as [&str; 0]);
}
