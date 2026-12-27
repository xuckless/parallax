//! The islands' engine on GPUI's test platform: windows, mount numbers, the cap and messages, with a host view that
//! writes down what it is told.

#![allow(clippy::unwrap_used)] // tests may unwrap (AGENTS.md, Errors)

use std::time::Duration;

use gpui::{Focusable as _, Global, ParentElement as _, TestAppContext, div, point, px, size};

use super::*;
use crate::widgets::text_field::{TextField, TextFieldEvent};

/// What the islands' views wrote down, oldest first.
#[derive(Default)]
struct Log(Vec<String>);
impl Global for Log {}

fn log(cx: &mut App, line: impl Into<String>) {
    cx.default_global::<Log>().0.push(line.into());
}

fn logged(cx: &mut TestAppContext) -> Vec<String> {
    cx.update(|cx| std::mem::take(&mut cx.default_global::<Log>().0))
}

/// Hears the host's messages and answers each.
struct Listener;

impl Listener {
    fn new(island: NativeIsland, cx: &mut Context<Self>) -> Self {
        log(cx, format!("built with {:?}", island.arguments_json()));
        island.on_message_from_host(cx, {
            let island = island.clone();
            move |_, message, cx| {
                log(cx, format!("heard {}", message.name));
                island.send_message_to_host("answer", &message.payload_json);
            }
        });
        Self
    }
}

impl Render for Listener {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// A text field that tells of its focus.
struct Form(Entity<TextField>);

impl Form {
    fn new(cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| TextField::new("name", cx));
        cx.subscribe(&field, |_, _, event: &TextFieldEvent, cx| match event {
            TextFieldEvent::Focus => log(cx, "focus"),
            TextFieldEvent::Blur => log(cx, "blur"),
            _ => {}
        })
        .detach();
        Self(field)
    }
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(self.0.clone())
    }
}

const ROWS: &[NativeIslandTableRow] = &[
    NativeIslandTableRow {
        name: "listener",
        build: |island, _, cx| cx.new(|cx| Listener::new(island, cx)).into(),
    },
    NativeIslandTableRow {
        name: "form",
        build: |_, _, cx| cx.new(Form::new).into(),
    },
];

/// A launched host of its own, not the thread's.
fn launch(cx: &mut TestAppContext) -> Rc<Host> {
    let host = Rc::new(Host {
        rows: ROWS,
        launch: |_| {},
        islands: RefCell::default(),
        last: Cell::new(0),
        app: OnceCell::new(),
        look: Cell::new(Look::Neutral),
    });
    cx.update(|cx| host.launched(cx));
    host
}

struct Island {
    id: i32,
    state: Rc<State>,
    told: Rc<RefCell<Vec<String>>>,
}

impl Island {
    fn add(host: &Rc<Host>, name: &str) -> Self {
        let place = os::Place::default();
        let told = place.0.clone();
        let id = host.add(name, "{}".into(), place).unwrap();
        let state = host.island(id).unwrap();
        Self { id, state, told }
    }

    /// The host shows it `below` its screen's bottom edge, or on the screen at 0.
    fn scroll(&self, host: &Host, below: f32) {
        let screen = Bounds::new(point(px(0.), px(0.)), size(px(400.), px(600.)));
        let top = if below == 0. { 0. } else { 600. + below };
        let bounds = Bounds::new(point(px(0.), px(top)), size(px(400.), px(100.)));
        host.moved(self.id, bounds, screen);
    }

    fn told(&self) -> Vec<String> {
        std::mem::take(&mut self.told.borrow_mut())
    }

    /// Its window's next two frames: by the second the first is on screen.
    fn frames(&self, cx: &mut TestAppContext) {
        let window = self.state.window.get().unwrap();
        for _ in 0..2 {
            window
                .update(cx, |_, window, cx| window.run_next_frame_callbacks(cx))
                .unwrap();
        }
        cx.run_until_parked();
    }
}

#[gpui::test]
fn an_island_opens_near_the_screen_and_rests_away_from_it(cx: &mut TestAppContext) {
    let host = launch(cx);
    let island = Island::add(&host, "listener");
    assert!(
        host.add("nobody", String::new(), os::Place::default())
            .is_none()
    );
    // (step, how far below the screen, windows, phase)
    let rows = [
        ("far away, nothing opens", 1000., 0, Phase::Asleep),
        ("near, its window opens", 100., 1, Phase::Warming),
        ("on screen, the same one", 0., 1, Phase::Warming),
        ("away again, it rests", 1000., 1, Phase::Warming),
    ];
    for (step, below, windows, phase) in rows {
        island.scroll(&host, below);
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), windows, "{step}");
        assert_eq!(island.state.phase.get(), phase, "{step}");
    }
    assert_eq!(island.told(), [] as [&str; 0], "no frame drawn yet");
    island.frames(cx);
    assert_eq!(island.told(), ["live"]);
    assert_eq!(logged(cx), ["built with \"{}\""]);
}

/// A window opens over several turns: only the last mount's counts, and only while it is wanted.
#[gpui::test]
fn a_stale_mount_leaves_no_window(cx: &mut TestAppContext) {
    type Step = fn(&Host, &Island);
    let near: Step = |host, island| island.scroll(host, 0.);
    let evict: Step = |host, island| host.send(&island.state, Event::Evict);
    // (row, steps in one turn, windows, phase)
    let rows: [(&str, &[Step], usize, Phase); 4] = [
        ("let go before it opened", &[near, evict], 0, Phase::Asleep),
        (
            "asked for again before the first opened",
            &[near, evict, |host, island| {
                host.send(&island.state, Event::Near)
            }],
            1,
            Phase::Warming,
        ),
        (
            "removed before it opened",
            &[near, |host, island| host.remove(island.id)],
            0,
            Phase::Asleep,
        ),
        ("opened", &[near], 1, Phase::Warming),
    ];
    for (row, steps, windows, phase) in rows {
        let host = launch(cx);
        let island = Island::add(&host, "listener");
        for step in steps {
            step(&host, &island);
        }
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), windows, "{row}");
        assert_eq!(island.state.phase.get(), phase, "{row}");
        host.remove(island.id);
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 0, "{row}: its window goes with it");
    }
}

/// A frame of the window the island no longer has says nothing about the one it waits for.
#[gpui::test]
fn a_frame_of_an_older_window_does_not_unveil(cx: &mut TestAppContext) {
    let host = launch(cx);
    let island = Island::add(&host, "listener");
    island.scroll(&host, 0.);
    cx.run_until_parked();
    let old = island.state.window.get().unwrap();
    host.send(&island.state, Event::Evict);
    host.send(&island.state, Event::Near);
    for _ in 0..2 {
        old.update(cx, |_, window, cx| window.run_next_frame_callbacks(cx))
            .unwrap();
    }
    assert_eq!(island.state.phase.get(), Phase::Warming);
    assert_eq!(island.told(), ["waiting"]);
}

#[gpui::test]
fn a_window_the_app_closed_is_made_again_with_the_same_view(cx: &mut TestAppContext) {
    let host = launch(cx);
    let island = Island::add(&host, "listener");
    island.scroll(&host, 0.);
    cx.run_until_parked();
    island.frames(cx);
    let first = island.state.window.get().unwrap();
    cx.update(|cx| close(first, cx));
    cx.run_until_parked();
    assert_eq!(island.state.phase.get(), Phase::Asleep);
    assert_eq!(island.told(), ["live", "waiting"]);
    island.scroll(&host, 1000.);
    island.scroll(&host, 0.);
    cx.run_until_parked();
    assert_ne!(island.state.window.get().unwrap(), first);
    assert_eq!(logged(cx), ["built with \"{}\""], "built once");
}

#[gpui::test]
fn past_the_cap_the_island_out_of_sight_longest_closes(cx: &mut TestAppContext) {
    let host = launch(cx);
    let islands: Vec<Island> = (0..=LIVE).map(|_| Island::add(&host, "listener")).collect();
    let (newest, open) = islands.split_last().unwrap();
    // Seconds at which each went out of sight; two still are in sight.
    let left: [Option<u64>; LIVE] = [
        None,
        None,
        Some(3),
        Some(4),
        Some(1),
        Some(2),
        Some(6),
        Some(5),
    ];
    let base = Instant::now();
    for (island, left) in open.iter().zip(left) {
        island.scroll(&host, 0.);
        let unseen = left.map(|seconds| base + Duration::from_secs(seconds));
        island.state.unseen.set(unseen);
    }
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), LIVE);

    newest.scroll(&host, 0.);
    cx.run_until_parked();
    let asleep: Vec<usize> = (0..islands.len())
        .filter(|index| islands[*index].state.phase.get() == Phase::Asleep)
        .collect();
    assert_eq!(asleep, [4], "the one that left first");
    assert_eq!(islands[4].told(), ["waiting"]);
    assert_eq!(cx.windows().len(), LIVE);

    // Everything in sight: nothing can go, so there is one more.
    for island in &islands {
        island.state.unseen.set(None);
    }
    islands[4].scroll(&host, 1000.);
    islands[4].scroll(&host, 0.);
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), LIVE + 1, "over the cap in sight");
}

#[gpui::test]
fn messages_wait_for_the_island_and_end_with_it(cx: &mut TestAppContext) {
    let host = launch(cx);
    let island = Island::add(&host, "listener");
    let send = |name: &str| {
        host.message(
            island.id,
            NativeIslandMessage {
                name: name.into(),
                payload_json: format!("for {name}"),
            },
        )
    };
    send("first");
    send("second");
    cx.run_until_parked();
    assert_eq!(logged(cx), [] as [&str; 0], "nobody listens yet");

    island.scroll(&host, 0.);
    cx.run_until_parked();
    send("third");
    cx.run_until_parked();
    assert_eq!(
        logged(cx),
        [
            "built with \"{}\"",
            "heard first",
            "heard second",
            "heard third"
        ]
    );
    assert_eq!(
        island.told(),
        ["answer for first", "answer for second", "answer for third"]
    );

    host.remove(island.id);
    send("late");
    NativeIsland(island.state.clone()).send_message_to_host("late", "");
    cx.run_until_parked();
    assert_eq!(logged(cx), [] as [&str; 0]);
    assert_eq!(island.told(), [] as [&str; 0], "its host view is gone");
}

/// A kept view in a new window: the field hears that the old one closed on its focus, and hears the new one's.
#[gpui::test]
fn a_text_field_hears_focus_in_its_next_window(cx: &mut TestAppContext) {
    let host = launch(cx);
    let island = Island::add(&host, "form");
    // The host's person taps the field: its window is the active one, the field has its focus.
    let tap = |cx: &mut TestAppContext| {
        let window = island.state.window.get().unwrap();
        let view = island.state.view.borrow().clone().unwrap();
        window
            .update(cx, |_, window, cx| {
                let form = view.downcast::<Form>().unwrap();
                let focus = form.read(cx).0.focus_handle(cx);
                window.activate_window();
                window.focus(&focus, cx);
            })
            .unwrap();
        cx.run_until_parked_with_frame();
    };
    island.scroll(&host, 0.);
    cx.run_until_parked();
    tap(cx);
    assert_eq!(logged(cx), ["focus"]);

    host.send(&island.state, Event::Evict);
    cx.run_until_parked();
    host.send(&island.state, Event::Near);
    cx.run_until_parked();
    assert_eq!(logged(cx), ["blur"], "the window closed on it");

    tap(cx);
    assert_eq!(logged(cx), ["focus"]);
}
