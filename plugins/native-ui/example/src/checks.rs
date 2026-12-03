//! checks/expected.json on GPUI's test platform (docs/native-ui-checks.md): the node rows, then every check row
//! whose route is this host's (a fallback, drawn by parallax-widgets) and whose steps the test platform can play
//! (no OS UI: `os`, `os-button` and `back` rows are the per-target drivers'). Mouse, touchscreen, keyboard and
//! screen reader, as examples/widgets' checks.

#![allow(
    clippy::panic,
    reason = "a test: a row the window does not match should stop it (AGENTS.md, Errors)"
)]

use std::time::Duration;

use a11y_table::{Tree, press};
use parallax::gpui::{
    AppContext as _, KeyUpEvent, Keystroke, Modifiers, TestAppContext, TouchEvent, TouchId,
    TouchPhase, VisualTestContext,
};
use parallax::platform::{CURRENT_TARGET, Target, behaviour::behaviour};
use parallax::widgets::{Appearance, Root, Theme};
use serde_json::{Value, json};

use crate::{Demo, launch};

const EXPECTED: &str = include_str!("../checks/expected.json");

/// How long a `settle` step lets motion run: longer than any theme transition.
const SETTLE: Duration = Duration::from_millis(1000);

type Step = fn(&mut VisualTestContext, &[Value]);

/// Step verb → how the test platform plays it; scripts/widgets-checks.py has the same verbs (`STEPS` there for the
/// OS ones). To add a verb: a row here and there.
const STEPS: [(&str, Step); 7] = [
    ("settle", |cx, _| {
        for _ in 0..SETTLE.as_millis() / 16 {
            cx.executor().advance_clock(Duration::from_millis(16));
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }),
    ("click", |cx, args| {
        let at = Tree::last(cx).bounds(text(args)).center();
        cx.simulate_click(at, Modifiers::none());
    }),
    ("tap", |cx, args| {
        let at = Tree::last(cx).bounds(text(args)).center();
        for phase in [TouchPhase::Started, TouchPhase::Ended] {
            cx.simulate_event(TouchEvent::new(TouchId(0), phase, at));
            cx.executor().advance_clock(Duration::from_millis(16));
            cx.run_until_parked();
        }
    }),
    ("key", |cx, args| {
        cx.simulate_keystrokes(text(args));
        let os = cx.update(|_, cx| cx.platform_info().os);
        let keystroke =
            Keystroke::parse_with_os(text(args), os).expect("a key step is one keystroke");
        cx.simulate_event(KeyUpEvent { keystroke });
    }),
    ("type", |cx, args| cx.simulate_input(text(args))),
    ("a11y", |cx, args| {
        let action = args
            .get(1)
            .and_then(Value::as_str)
            .expect("an a11y step names its action");
        press(cx, text(args), action, args.get(2));
    }),
    // The status node shows the line.
    ("result", |cx, args| {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        Tree::last(cx).check(
            &json!({"id": "native-ui-status", "name": text(args)}),
            "result",
        );
    }),
];

fn text(args: &[Value]) -> &str {
    args.first()
        .and_then(Value::as_str)
        .expect("this step names a node, key, text or line")
}

/// The routes table's name for a target.
fn target_name(target: Target) -> &'static str {
    match target {
        Target::MacOs => "macos",
        Target::Windows => "windows",
        Target::Linux => "linux",
        Target::Web => "web",
        Target::Ios => "ios",
        Target::Android => "android",
    }
}

fn open(cx: &mut TestAppContext) -> &mut VisualTestContext {
    let row = *behaviour(Some(Target::Linux)).expect("every target has a behaviour row");
    cx.update(|cx| {
        launch(cx);
        Theme::neutral(Appearance::Light, &row).set(cx);
    });
    // One window per row: the last row's goes, and with it anything it left open.
    cx.update(|cx| {
        for window in cx.windows() {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
    });
    let (_, cx) = cx.add_window_view(|window, cx| {
        let demo = cx.new(|_| Demo {
            last: "native-ui: ready".into(),
        });
        Root::new(demo, window, cx)
    });
    cx.update(|window, _| window.activate_window());
    cx.simulate_a11y_activation();
    cx
}

fn table() -> Value {
    serde_json::from_str(EXPECTED).expect("checks/expected.json is JSON")
}

/// Whether the test platform plays this row: its route here, every step a STEPS verb, no backend list.
fn runs_here(table: &Value, row: &Value) -> bool {
    let target = target_name(CURRENT_TARGET.expect("the host is a Parallax target"));
    let item = row["item"].as_str().expect("a check names its item");
    table["routes"][item][target] == row["route"]
        && row.get("backends").is_none()
        && row["steps"]
            .as_array()
            .expect("a check has steps")
            .iter()
            .all(|step| STEPS.iter().any(|(verb, _)| step[0] == *verb))
}

#[parallax::gpui::test]
fn the_nodes_match(cx: &mut TestAppContext) {
    let table = table();
    let cx = open(cx);
    let tree = Tree::last(cx);
    for row in table["nodes"].as_array().expect("nodes is a list") {
        tree.check(row, "nodes");
    }
}

#[parallax::gpui::test]
fn every_check_row_passes(cx: &mut TestAppContext) {
    let table = table();
    let rows: Vec<&Value> = table["checks"]
        .as_array()
        .expect("checks is a list")
        .iter()
        .filter(|row| runs_here(&table, row))
        .collect();
    // A host whose every item is native (macOS) has no fallback to play here; its rows run on the OS.
    let target = target_name(CURRENT_TARGET.expect("the host is a Parallax target"));
    let any_fallback = table["routes"]
        .as_object()
        .expect("routes is a map")
        .values()
        .any(|targets| targets[target] == "fallback");
    assert_eq!(
        !rows.is_empty(),
        any_fallback,
        "check rows on this host vs its fallback routes"
    );
    for row in rows {
        let case = format!("{} by {}: {}", row["widget"], row["input"], row["name"]);
        eprintln!("row: {case}");
        let cx = open(cx);
        for step in row["steps"].as_array().into_iter().flatten() {
            let step = step.as_array().expect("a step is [verb, args…]");
            let (_, perform) = STEPS
                .iter()
                .find(|(verb, _)| step[0] == *verb)
                .unwrap_or_else(|| panic!("{case}: no step verb {}", step[0]));
            perform(cx, &step[1..]);
            cx.run_until_parked();
        }
        let tree = Tree::last(cx);
        for expected in row["expect"].as_array().into_iter().flatten() {
            tree.check(expected, &case);
        }
        if let Some(focus) = row.get("focus").and_then(Value::as_str) {
            assert_eq!(tree.focused(), Some(focus), "{case}: focus");
        }
    }
}

/// The native save route on the test platform: the dialog gets the filter (patch 0128), and the bytes land where
/// the person said.
#[parallax::gpui::test]
fn save_file_writes_where_the_dialog_says(cx: &mut TestAppContext) {
    let file = std::env::temp_dir().join(format!("native-ui-save-{}.txt", std::process::id()));
    let cx = open(cx);
    let at = Tree::last(cx).bounds("open-save").center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    let filters: Vec<String> = cx
        .path_prompt_filters()
        .iter()
        .map(|f| f.name.to_string())
        .collect();
    assert_eq!(filters, ["Text"], "the save dialog's filters");
    let chosen = file.clone();
    cx.simulate_new_path_selection(move |_| Some(chosen));
    cx.run_until_parked();
    let name = file
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_string();
    let perform = STEPS
        .iter()
        .find(|(verb, _)| *verb == "result")
        .map(|(_, f)| *f);
    perform.expect("a result step")(cx, &[json!(format!("native-ui: save-file saved {name}"))]);
    let written = std::fs::read(&file).expect("the example wrote the file");
    assert_eq!(written, b"Saved by parallax-native-ui\n");
    let _ = std::fs::remove_file(&file);
}

#[parallax::gpui::test]
fn every_fallback_item_has_a_row_per_input(cx: &mut TestAppContext) {
    let _ = cx;
    let table = table();
    let checks = table["checks"].as_array().expect("checks is a list");
    for widget in [
        "alert",
        "prompt",
        "action-sheet",
        "popup-menu",
        "pick-date",
        "share",
        "app-menus",
        "pick-colour",
    ] {
        for input in ["keyboard", "mouse", "touch", "screen-reader"] {
            assert!(
                checks
                    .iter()
                    .any(|row| row["widget"] == widget && row["input"] == input),
                "{widget} has no {input} row"
            );
        }
    }
}
