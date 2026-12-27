//! checks/expected.json on GPUI's test platform (docs/system-checks.md): the node rows, then every check row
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
            cx.advance_clock(Duration::from_millis(16));
            cx.run_until_parked_with_frame();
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
            cx.advance_clock(Duration::from_millis(16));
            cx.run_until_parked_with_frame();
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
        cx.run_until_parked_with_frame();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        Tree::last(cx).check(
            &json!({"id": "system-status", "name": text(args)}),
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
fn open(cx: &mut TestAppContext) -> VisualTestContext {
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
    let (_, mut cx) = cx.add_window_view(|window, cx| {
        let demo = cx.new(Demo::new);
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
    let target = CURRENT_TARGET
        .expect("the host is a Parallax target")
        .name();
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
    let cx = &mut open(cx);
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
    let target = CURRENT_TARGET
        .expect("the host is a Parallax target")
        .name();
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
        let cx = &mut open(cx);
        for step in row["steps"].as_array().into_iter().flatten() {
            let step = step.as_array().expect("a step is [verb, args…]");
            let (_, perform) = STEPS
                .iter()
                .find(|(verb, _)| step[0] == *verb)
                .unwrap_or_else(|| panic!("{case}: no step verb {}", step[0]));
            perform(cx, &step[1..]);
            cx.run_until_parked_with_frame();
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
    let file = std::env::temp_dir().join(format!("system-save-{}.txt", std::process::id()));
    let cx = &mut open(cx);
    let at = Tree::last(cx).bounds("open-save").center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked_with_frame();
    let filters: Vec<String> = cx
        .platform()
        .path_prompt_filters()
        .iter()
        .map(|f| f.name.to_string())
        .collect();
    assert_eq!(filters, ["Text"], "the save dialog's filters");
    let chosen = file.clone();
    cx.platform()
        .simulate_new_path_selection(move |_| Some(chosen));
    cx.run_until_parked_with_frame();
    let name = file
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_string();
    let perform = STEPS
        .iter()
        .find(|(verb, _)| *verb == "result")
        .map(|(_, f)| *f);
    perform.expect("a result step")(cx, &[json!(format!("system: save-file saved {name}"))]);
    let written = std::fs::read(&file).expect("the example wrote the file");
    assert_eq!(written, b"Saved by parallax-system\n");
    let _ = std::fs::remove_file(&file);
}

#[parallax::gpui::test]
fn every_fallback_item_has_a_row_per_input(cx: &mut TestAppContext) {
    let _ = cx;
    let table = table();
    let checks = table["checks"].as_array().expect("checks is a list");
    // Every item some target draws with a widget (the routes table, which route.rs ties to ROUTES), and GPUI's
    // `window.prompt`, which the alert fallback also shows. The context menu's fallback is the widgets' own
    // `ContextMenu` on the element, which examples/widgets' checks play (their `menu` rows).
    let routes = table["routes"].as_object().expect("routes is a map");
    let fallbacks = routes
        .iter()
        .filter(|(_, targets)| {
            targets
                .as_object()
                .is_some_and(|targets| targets.values().any(|route| route == "fallback"))
        })
        .map(|(item, _)| item.as_str())
        .filter(|item| *item != "context-menu");
    for widget in fallbacks.chain(["prompt"]) {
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

/// How a presentation's caller learns it ended when nothing answered it (pending.rs's safety net): the slot is free
/// after each, so one stuck presentation never makes every later call `Busy`.
#[derive(Clone, Copy, Debug)]
enum End {
    /// The app closed its dialogs (navigation, back): the fallback's guard goes with them.
    AppClosesDialogs,
    /// The window closed.
    WindowCloses,
    /// Nothing: a call that answers without showing.
    Nothing,
}

#[parallax::gpui::test]
fn every_presentation_ends(cx: &mut TestAppContext) {
    use std::{cell::RefCell, rc::Rc};

    use parallax::gpui::{Bounds, Pixels, Task, Window, point, px};
    use parallax::widgets::Modals;
    use parallax::widgets::jiff::civil::date;
    use parallax_system::{
        ActionSheet, Alert, AlertButton, ColourPick, DateMode, DatePick, Error, Item,
        NativeMenuItem, Route, Share,
    };

    /// A row's call; its answer lands in the cell as text.
    type Answered = Rc<RefCell<Option<String>>>;
    type Present = fn(&mut Window, &mut parallax::gpui::App, Answered);
    fn text<T: std::fmt::Debug + 'static>(
        answered: Answered,
        task: Task<Result<T, Error>>,
        cx: &mut parallax::gpui::App,
    ) {
        cx.spawn(async move |_| *answered.borrow_mut() = Some(format!("{:?}", task.await)))
            .detach();
    }
    let alert: Present = |window, cx, answered| {
        let alert = Alert::new("Delete?").button(AlertButton::new("OK"));
        text(answered, parallax_system::alert(window, cx, alert), cx)
    };
    let sheet: Present = |window, cx, answered| {
        let sheet = ActionSheet::new(Bounds::default()).action(AlertButton::new("Save"));
        text(
            answered,
            parallax_system::action_sheet(window, cx, sheet),
            cx,
        )
    };
    let empty_sheet: Present = |window, cx, answered| {
        text(
            answered,
            parallax_system::action_sheet(
                window,
                cx,
                ActionSheet::new(Bounds::<Pixels>::default()),
            ),
            cx,
        )
    };
    let pick_date: Present = |window, cx, answered| {
        let pick = DatePick::new(DateMode::DateTime, date(2026, 12, 3).at(9, 30, 0, 0));
        text(answered, parallax_system::pick_date(window, cx, pick), cx)
    };
    let share: Present = |window, cx, answered| {
        text(
            answered,
            parallax_system::share(window, cx, Share::new().text("Hi")),
            cx,
        )
    };
    let colour: Present = |window, cx, answered| {
        text(
            answered,
            parallax_system::pick_colour(window, cx, ColourPick::new(Default::default())),
            cx,
        )
    };
    let menu: Present = |window, cx, answered| {
        let items = vec![NativeMenuItem::new("copy", "Copy")];
        text(
            answered,
            parallax_system::popup_menu(window, cx, point(px(10.), px(10.)), items),
            cx,
        )
    };
    let empty_menu: Present = |window, cx, answered| {
        let items = vec![NativeMenuItem::separator()];
        text(
            answered,
            parallax_system::popup_menu(window, cx, point(px(10.), px(10.)), items),
            cx,
        )
    };
    // (name, call, how it ends, its answer)
    let rows: [(&str, Item, Present, End, &str); 10] = [
        (
            "an alert the app closes",
            Item::Alert,
            alert,
            End::AppClosesDialogs,
            "Ok(None)",
        ),
        (
            "an alert whose window closes",
            Item::Alert,
            alert,
            End::WindowCloses,
            "Ok(None)",
        ),
        (
            "an action sheet the app closes",
            Item::ActionSheet,
            sheet,
            End::AppClosesDialogs,
            "Ok(None)",
        ),
        (
            "a date picker the app closes",
            Item::PickDate,
            pick_date,
            End::AppClosesDialogs,
            "Ok(None)",
        ),
        (
            "a share sheet the app closes",
            Item::Share,
            share,
            End::AppClosesDialogs,
            "Ok(Dismissed)",
        ),
        (
            "a colour picker the app closes",
            Item::PickColour,
            colour,
            End::AppClosesDialogs,
            "Ok(None)",
        ),
        (
            "a popup menu whose window closes",
            Item::PopupMenu,
            menu,
            End::WindowCloses,
            "Ok(None)",
        ),
        (
            "a menu of separators answers at once",
            Item::PopupMenu,
            empty_menu,
            End::Nothing,
            "Ok(None)",
        ),
        (
            "an action sheet without actions is invalid",
            Item::ActionSheet,
            empty_sheet,
            End::Nothing,
            "Err(Invalid { reason: \"action_sheet: no actions\" })",
        ),
        (
            "a date picker the app closes, again",
            Item::PickDate,
            pick_date,
            End::AppClosesDialogs,
            "Ok(None)",
        ),
    ];
    for (name, item, present, end, want) in rows {
        // A row whose item the OS shows here (macOS: every one) is the per-target drivers'; calls that answer
        // without showing hold everywhere.
        if parallax_system::route(item) != Route::Fallback && !matches!(end, End::Nothing) {
            continue;
        }
        let cx = &mut open(cx);
        let answered = Answered::default();
        let cell = answered.clone();
        cx.update(|window, cx| present(window, cx, cell));
        cx.run_until_parked_with_frame();
        match end {
            End::AppClosesDialogs => cx.update(|window, cx| {
                Modals::close_all(window, cx).expect("the window's root is a widgets Root")
            }),
            End::WindowCloses => cx.update(|window, _| window.remove_window()),
            End::Nothing => {}
        }
        cx.run_until_parked_with_frame();
        assert_eq!(answered.borrow().as_deref(), Some(want), "{name}");
    }
}
