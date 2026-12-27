//! hello's accessibility tree against `a11y/expected.json`, through GPUI's test platform playing the screen reader
//! (patch 0073, through crates/a11y-table): every node row, then every action row on a fresh window.
//! docs/examples-a11y.md.

use a11y_table::{Tree, press};
use parallax::gpui::{TestAppContext, VisualTestContext};
use serde_json::Value;

use crate::Hello;

const EXPECTED: &str = include_str!("../../a11y/expected.json");

/// hello's window with a screen reader on, on its accessibility screen (entered by the table's entry row).
fn open(cx: &mut TestAppContext, table: &Value) -> VisualTestContext {
    // The theme hello's launch sets, with the Linux row: the tree does not depend on the host.
    cx.update(|cx| {
        let row = parallax::platform::behaviour::behaviour(Some(parallax::platform::Target::Linux))
            .expect("Linux has a row");
        crate::hello_theme(row).set(cx);
    });
    let (_, mut cx) = cx.add_window_view(|_, cx| Hello::new(cx));
    cx.simulate_a11y_activation();
    let entry = &table["entry"];
    Tree::last(&mut cx).check(entry, "entry");
    let id = entry["id"].as_str().expect("the entry row has an id");
    press(&mut cx, id, "Click", None);
    cx
}

/// Sends one `{id, action, data}` row the way an adapter does.
fn press_row(cx: &mut VisualTestContext, request: &Value) {
    let id = request["id"].as_str().expect("an action names its node");
    let action = request["action"]
        .as_str()
        .expect("an action names its action");
    press(cx, id, action, request.get("data"));
}

fn table() -> Value {
    serde_json::from_str(EXPECTED).expect("a11y/expected.json is JSON")
}

#[parallax::gpui::test]
fn the_tree_matches_the_node_table(cx: &mut TestAppContext) {
    let table = table();
    let cx = &mut open(cx, &table);
    let tree = Tree::last(cx);
    for row in table["nodes"].as_array().expect("nodes is a list") {
        tree.check(row, "nodes");
    }
}

#[parallax::gpui::test]
fn each_action_changes_what_the_action_table_says(cx: &mut TestAppContext) {
    let table = table();
    for row in table["actions"].as_array().expect("actions is a list") {
        let case = format!("{} {}", row["id"], row["action"]);
        let cx = &mut open(cx, &table);
        for given in row["given"].as_array().into_iter().flatten() {
            press_row(cx, given);
        }
        press_row(cx, row);
        let tree = Tree::last(cx);
        for expected in row["expect"].as_array().into_iter().flatten() {
            tree.check(expected, &case);
        }
        if let Some(focus) = row.get("focus").and_then(Value::as_str) {
            assert_eq!(tree.focus, tree.node_id(focus), "{case}: focus");
        }
    }
}
