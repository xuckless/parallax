//! Gate 8's per-widget checks on GPUI's test platform (docs/widgets-checks.md): a11y/expected.json's `nodes` rows
//! against each screen's tree, then every `checks` row (a widget, an input kind, steps, the nodes expected after them)
//! replayed on a fresh window, with the test platform playing mouse, touchscreen, keyboard and screen reader. The
//! same table drives scripts/widgets-checks.sh on every target.

#![allow(
    clippy::panic,
    reason = "a test: a row the window does not match should stop it (AGENTS.md, Errors)"
)]

use std::{collections::BTreeSet, time::Duration};

use a11y_table::{Tree, press};
use parallax::gpui::{
    AppContext as _, KeyUpEvent, Keystroke, Modifiers, Pixels, Point, TestAppContext, TouchEvent,
    TouchId, TouchPhase, VisualTestContext,
};
use serde_json::Value;

use crate::{Demo, launch, screens::SCREENS};
use parallax::platform::{Target, behaviour::behaviour};
use parallax::widgets::{Appearance, Root, Theme};

const EXPECTED: &str = include_str!("../a11y/expected.json");
/// Gate 10's screenshot rows (docs/looks-checks.md): which screens are shot after which steps, and which widget
/// crops are compared.
const GALLERY: &str = include_str!("../a11y/gallery.json");

/// The input kinds every widget must have a row for (Gate 8: keyboard, touch, mouse and screen reader).
const INPUTS: [&str; 4] = ["keyboard", "mouse", "touch", "screen-reader"];

/// How long a `settle` step lets motion run: longer than any theme transition.
const SETTLE: Duration = Duration::from_millis(1000);

/// One step: what it does on the test platform, given its arguments (the step's array after the verb).
type Step = fn(&mut VisualTestContext, &[Value]);

/// Step verb → how the test platform performs it. Each target's driver has the same verbs
/// (scripts/widgets-checks.py, `STEPS`). To add a verb, add a row here and there.
const STEPS: [(&str, Step); 7] = [
    // Let every running motion finish (an overlay's close fade): `SETTLE` of frames, 16 ms apart. The test platform
    // has no frame loop, so each frame is drawn here, as a display would.
    ("settle", |cx, _| {
        for _ in 0..SETTLE.as_millis() / 16 {
            cx.advance_clock(Duration::from_millis(16));
            cx.run_until_parked_with_frame();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }),
    // A screenshot named by its argument (scripts/looks-checks.py takes it on a target, the goldens test renders
    // it, docs/looks-checks.md). The test platform has no pixels: it checks what a still screenshot needs, a
    // window that stops asking for frames within `SETTLE` (Playwright's stable rule, by frame requests).
    ("shot", |cx, args| {
        let still = (0..SETTLE.as_millis() / 16).any(|_| {
            cx.advance_clock(Duration::from_millis(16));
            cx.run_until_parked_with_frame();
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.update(|window, cx| window.run_next_frame_callbacks(cx)) == 0
        });
        assert!(
            still,
            "shot {}: the window never stopped asking for frames",
            text(args)
        );
    }),
    // A left mouse click at the node's centre.
    ("click", |cx, args| {
        let at = centre(cx, id(args));
        cx.simulate_click(at, Modifiers::none());
    }),
    // A finger down and up at the node's centre, a frame apart.
    ("tap", |cx, args| {
        let at = centre(cx, id(args));
        for phase in [TouchPhase::Started, TouchPhase::Ended] {
            cx.simulate_event(TouchEvent::new(TouchId(0), phase, at));
            cx.advance_clock(Duration::from_millis(16));
            cx.run_until_parked_with_frame();
        }
    }),
    // One key pressed and released (GPUI's keystroke syntax: `enter`, `shift-tab`); a focused control clicks on
    // Enter or Space at the release.
    ("key", |cx, args| {
        cx.simulate_keystrokes(text(args));
        let os = cx.update(|_, cx| cx.platform_info().os);
        let keystroke =
            Keystroke::parse_with_os(text(args), os).expect("a key step is one keystroke");
        cx.simulate_event(KeyUpEvent { keystroke });
    }),
    // Text typed into the focused control.
    ("type", |cx, args| cx.simulate_input(text(args))),
    // A screen reader's AccessKit action on the node, with its data if any (`{"value": …}`).
    ("a11y", |cx, args| {
        let action = args
            .get(1)
            .and_then(Value::as_str)
            .expect("an a11y step names its action");
        press(cx, id(args), action, args.get(2));
    }),
];

fn id(args: &[Value]) -> &str {
    args.first()
        .and_then(Value::as_str)
        .expect("this step names a node id")
}

fn text(args: &[Value]) -> &str {
    args.first()
        .and_then(Value::as_str)
        .expect("this step names its keys or text")
}

fn centre(cx: &mut VisualTestContext, id: &str) -> Point<Pixels> {
    Tree::last(cx).bounds(id).center()
}

fn run(cx: &mut VisualTestContext, step: &Value) {
    let step = step.as_array().expect("a step is [verb, args…]");
    let verb = step[0].as_str().expect("a step starts with its verb");
    let (_, perform) = STEPS
        .iter()
        .find(|(name, _)| *name == verb)
        .unwrap_or_else(|| panic!("expected.json: no step verb {verb} in STEPS"));
    perform(cx, &step[1..]);
    // The frame the step asked for, and the one that asks for (focus going back as an overlay closes).
    cx.run_until_parked_with_frame();
    cx.run_until_parked_with_frame();
}

/// The demo's window (its key bindings set up as at launch) with a screen reader on, showing the screen whose tab is `tab` (clicked with the mouse, which
/// also focuses the screen's first control).
fn open(cx: &mut TestAppContext, tab: &str) -> VisualTestContext {
    let row = *behaviour(Some(Target::Linux)).expect("every target has a behaviour row");
    cx.update(|cx| {
        launch(cx);
        Theme::neutral(Appearance::Light, &row).set(cx);
    });
    let (_, mut cx) = cx.add_window_view(|window, cx| {
        let options = crate::options::parse::<&str>(&[]).expect("no arguments are the defaults");
        let demo = cx.new(|cx| Demo::new(row, options, window, cx));
        Root::new(demo, window, cx)
    });
    // A focused app's window is active; GPUI sends focus events (a tooltip on keyboard focus) to active ones only.
    cx.update(|window, _| window.activate_window());
    cx.simulate_a11y_activation();
    run(&mut cx, &serde_json::json!(["click", tab]));
    cx
}

fn table() -> Value {
    serde_json::from_str(EXPECTED).expect("a11y/expected.json is JSON")
}

fn rows<'a>(table: &'a Value, key: &str) -> &'a Vec<Value> {
    table[key]
        .as_array()
        .unwrap_or_else(|| panic!("expected.json: {key} is a list"))
}

/// A row's screen: the tab that shows it. Rows without one (the tabs, the theme switch) show on every screen.
fn screen(row: &Value) -> Option<&str> {
    row.get("screen").and_then(Value::as_str)
}

#[parallax::gpui::test]
fn every_screen_matches_its_node_rows(cx: &mut TestAppContext) {
    let table = table();
    for shown in &SCREENS {
        let cx = &mut open(cx, shown.tab);
        let tree = Tree::last(cx);
        let mine = rows(&table, "nodes")
            .iter()
            .filter(|row| screen(row).is_none_or(|tab| tab == shown.tab));
        for row in mine {
            tree.check(row, shown.tab);
        }
    }
}

/// Screens that animate for as long as they show (spinners, an indeterminate progress bar, skeleton shimmer): they
/// paint at each present (GPUI paint animations, patch 0132) and still ask for no frames, so no view renders again.
/// Every other screen paints nothing once its motion settles. Add a tab here only for a widget that never rests.
const ALWAYS_ANIMATING: [&str; 1] = ["tab-feedback"];

/// How long a screen is watched for frame requests after it settled.
const IDLE_WATCH: Duration = Duration::from_millis(2000);

/// Frames 16 ms apart for `length`, each delivering the frame requests of the one before and presenting, as a
/// display would; returns how many frame requests came and how many paint animations painted at presents.
fn frames(cx: &mut VisualTestContext, length: Duration) -> (usize, usize) {
    (0..length.as_millis() / 16)
        .map(|_| {
            cx.advance_clock(Duration::from_millis(16));
            cx.run_until_parked_with_frame();
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let asked = cx.update(|window, cx| window.run_next_frame_callbacks(cx));
            (asked, cx.update(|window, cx| window.simulate_present(cx)))
        })
        .fold((0, 0), |(asked, painted), (a, p)| (asked + a, painted + p))
}

/// No idle frames: once the screen `tab` settled (`SETTLE` of frames), nothing on it asks for another frame over
/// `IDLE_WATCH`, and only a screen in `ALWAYS_ANIMATING` paints at presents. A motion retargeted on every render, or
/// bounds measured for the next frame that ask for it while unchanged, would ask forever; an endless widget that
/// asked for frames would render its whole window each one. A blinking caret redraws on its timer, which asks for no
/// frame.
fn assert_rests(cx: &mut VisualTestContext, tab: &str, case: &str) {
    frames(cx, SETTLE);
    let (asked, painted) = frames(cx, IDLE_WATCH);
    assert_eq!(
        (asked, painted > 0),
        (0, ALWAYS_ANIMATING.contains(&tab)),
        "{case}: {asked} frame requests and {painted} animation paints over {IDLE_WATCH:?} after settling"
    );
}

#[parallax::gpui::test]
fn every_screen_rests_once_settled(cx: &mut TestAppContext) {
    for shown in &SCREENS {
        let cx = &mut open(cx, shown.tab);
        assert_rests(cx, shown.tab, shown.tab);
    }
}

#[parallax::gpui::test]
fn every_check_row_passes(cx: &mut TestAppContext) {
    let table = table();
    for row in rows(&table, "checks") {
        let case = format!("{} by {}: {}", row["widget"], row["input"], row["name"]);
        let tab = screen(row).expect("a check row names its screen's tab");
        let cx = &mut open(cx, tab);
        for step in row["steps"].as_array().expect("a check has steps") {
            run(cx, step);
        }
        let tree = Tree::last(cx);
        for expected in row["expect"].as_array().into_iter().flatten() {
            tree.check(expected, &case);
        }
        if let Some(focus) = row.get("focus").and_then(Value::as_str) {
            assert_eq!(tree.focused(), Some(focus), "{case}: focus");
        }
        // Whatever the row left open (a menu, a sheet, a toast) rests too.
        assert_rests(cx, tab, &case);
    }
}

#[parallax::gpui::test]
fn every_widget_has_a_row_per_input_kind() {
    let table = table();
    let checks = rows(&table, "checks");
    let widgets: BTreeSet<&str> = checks
        .iter()
        .filter_map(|row| row["widget"].as_str())
        .collect();
    for widget in widgets {
        let have: BTreeSet<&str> = checks
            .iter()
            .filter(|row| row["widget"] == widget)
            .filter_map(|row| row["input"].as_str())
            .collect();
        for input in INPUTS {
            assert!(have.contains(input), "{widget} has no {input} row");
        }
        assert!(
            have.iter().all(|input| INPUTS.contains(input)),
            "{widget}: unknown input kind in {have:?}"
        );
    }
}

#[parallax::gpui::test]
fn every_screen_has_node_rows() {
    let table = table();
    for shown in &SCREENS {
        assert!(
            rows(&table, "nodes")
                .iter()
                .any(|row| screen(row) == Some(shown.tab)),
            "{} has no node rows",
            shown.tab
        );
    }
}

/// Every shot row of gallery.json plays here (its `shot` steps need a still window) and every crop names a node of
/// its shot (`shot`, the Gallery's `rest` when absent), so a target's run finds them.
#[parallax::gpui::test]
fn every_gallery_shot_row_rests(cx: &mut TestAppContext) {
    let gallery: Value = serde_json::from_str(GALLERY).expect("a11y/gallery.json is JSON");
    for row in rows(&gallery, "shots") {
        let tab = screen(row).expect("a shot row names its screen's tab");
        let cx = &mut open(cx, tab);
        for step in row["steps"].as_array().expect("a shot row has steps") {
            run(cx, step);
        }
        let tree = Tree::last(cx);
        let name = row["name"].as_str().expect("a shot row has a name");
        for crop in rows(&gallery, "crops")
            .iter()
            .filter(|crop| crop["shot"].as_str().unwrap_or("rest") == name)
        {
            let id = crop["id"].as_str().expect("a crop names its node");
            assert!(tree.has(id), "{}: no node {id} to crop", row["name"]);
        }
    }
}

/// Donux against GNOME 51 (docs/looks-donux.md): (page, id, width, height) of the GTK reference app's node under the
/// same id, measured by scripts/gtk-ref.sh (GTK 4.24.2, libadwaita 1.10.0); `None` where the size follows the text,
/// which differs between fonts. Each must match within 1 px. Only nodes whose bounds are what is drawn: a control's
/// node also holds the platform's touch target (48 on Linux, the behaviour table), so control heights (and a banner's or toast's, which
/// hold buttons) are held by parallax-looks' `sizes_are_the_measured_values` instead. To add a row: measure the id with scripts/gtk-ref.sh.
const GNOME_SIZES: [(&str, &str, Option<f32>, Option<f32>); 7] = [
    ("ranges", "ranges-progress", None, Some(8.)),
    ("ranges", "ranges-level-high", None, Some(8.)),
    ("ranges", "ranges-level-discrete", None, Some(8.)),
    ("header", "header-bar", None, Some(46.)),
    ("rows", "rows-title", None, Some(54.)),
    ("rows", "rows-action", None, Some(54.)),
    ("alert", "alert", Some(300.), None),
];

#[parallax::gpui::test]
fn donux_matches_gnomes_sizes(cx: &mut TestAppContext) {
    let row = *behaviour(Some(Target::Linux)).expect("every target has a behaviour row");
    let mut failed = Vec::new();
    for (page, id, width, height) in GNOME_SIZES {
        let options = crate::options::parse(&["--look", "donux", "--page", page])
            .expect("donux and the page are rows");
        cx.update(|cx| {
            launch(cx);
            options.theme(Appearance::Light, &row).set(cx);
        });
        let (_, ref mut cx) = cx.add_window_view(|window, cx| {
            let demo = cx.new(|cx| Demo::new(row, options, window, cx));
            Root::new(demo, window, cx)
        });
        cx.update(|window, _| window.activate_window());
        cx.simulate_a11y_activation();
        run(cx, &serde_json::json!(["settle"]));
        let tree = Tree::last(cx);
        if !tree.has(id) {
            failed.push(format!("{page}: no node {id}"));
            continue;
        }
        let got = tree.bounds(id).size;
        for (axis, want, have) in [("width", width, got.width), ("height", height, got.height)] {
            if let Some(want) = want
                && (f32::from(have) - want).abs() > 1.
            {
                failed.push(format!("{page} {id} {axis}: {have:?}, GNOME {want}"));
            }
        }
    }
    assert!(
        failed.is_empty(),
        "Donux differs from GNOME 51:\n{}",
        failed.join("\n")
    );
}
