//! hello's accessibility tree against `a11y/expected.json`, through GPUI's test platform playing the screen reader
//! (patch 0073): every node row, then every action row on a fresh window. docs/examples-a11y.md.

#![allow(
    clippy::panic,
    reason = "a test: a row the tree does not match should stop it (AGENTS.md, Errors)"
)]

use std::collections::HashMap;

use gpui::{TestAppContext, VisualTestContext};
use parallax::gpui::accesskit::{
    Action, ActionData, ActionRequest, Node, NodeId, TreeId, TreeUpdate,
};
use serde_json::{Map, Value, json};

use crate::Hello;

const EXPECTED: &str = include_str!("../../a11y/expected.json");

/// Row keys that are not node properties: what the row is about.
const NOT_PROPERTIES: [&str; 2] = ["id", "present"];

/// Reads one state off a node.
type ReadState = fn(&Node) -> Value;

/// State name → its value on a node, as the table writes it. Add a row to check another AccessKit property.
const STATES: [(&str, ReadState); 13] = [
    ("level", |node| json!(node.level())),
    ("toggled", |node| {
        json!(node.toggled().map(|toggled| format!("{toggled:?}")))
    }),
    ("numeric_value", |node| json!(node.numeric_value())),
    ("min_numeric_value", |node| json!(node.min_numeric_value())),
    ("max_numeric_value", |node| json!(node.max_numeric_value())),
    ("numeric_value_step", |node| {
        json!(node.numeric_value_step())
    }),
    ("position_in_set", |node| json!(node.position_in_set())),
    ("size_of_set", |node| json!(node.size_of_set())),
    ("modal", |node| json!(node.is_modal())),
    ("live", |node| {
        json!(node.live().map(|live| format!("{live:?}")))
    }),
    ("scroll_y", |node| json!(node.scroll_y())),
    ("scroll_y_min", |node| json!(node.scroll_y_min())),
    ("scroll_y_max", |node| json!(node.scroll_y_max())),
];

/// The last tree the window sent, by accessibility id.
struct Tree {
    nodes: HashMap<NodeId, Node>,
    parents: HashMap<NodeId, NodeId>,
    ids: HashMap<String, NodeId>,
    focus: NodeId,
}

impl Tree {
    fn last(cx: &mut VisualTestContext) -> Tree {
        let update: TreeUpdate = cx
            .a11y_tree_updates()
            .pop()
            .expect("the window sent a tree after activation");
        let parents = update
            .nodes
            .iter()
            .flat_map(|(id, node)| node.children().iter().map(move |child| (*child, *id)))
            .collect();
        let ids = update
            .nodes
            .iter()
            .filter_map(|(id, node)| Some((node.author_id()?.to_string(), *id)))
            .collect();
        Tree {
            nodes: update.nodes.into_iter().collect(),
            parents,
            ids,
            focus: update.focus,
        }
    }

    fn node_id(&self, id: &str) -> NodeId {
        *self.ids.get(id).unwrap_or_else(|| {
            let mut ids: Vec<_> = self.ids.keys().collect();
            ids.sort();
            panic!("no node {id} in the tree; it has {ids:?}")
        })
    }

    /// The nearest ancestor with an accessibility id, or "window".
    fn parent(&self, mut node: NodeId) -> String {
        while let Some(parent) = self.parents.get(&node) {
            if let Some(id) = self.nodes[parent].author_id() {
                return id.to_string();
            }
            node = *parent;
        }
        "window".into()
    }

    /// The node's value for one row key, as the table writes it.
    fn property(&self, id: NodeId, key: &str, expected: &Value) -> Value {
        let node = &self.nodes[&id];
        match key {
            "role" => json!(format!("{:?}", node.role())),
            "name" => json!(node.label()),
            "value" => json!(node.value()),
            "actions" => {
                let mut actions: Vec<String> = actions()
                    .filter(|action| node.supports_action(*action))
                    .map(|action| format!("{action:?}"))
                    .collect();
                actions.sort();
                json!(actions)
            }
            "parent" => json!(self.parent(id)),
            // Only the states the row names.
            "states" => {
                let names = expected.as_object().map(Map::keys).into_iter().flatten();
                Value::Object(
                    names
                        .map(|name| (name.clone(), state(node, name)))
                        .collect(),
                )
            }
            other => panic!("expected.json: unknown row key {other}"),
        }
    }

    /// Checks one row: each property it names, or that its node is absent when `present` is false.
    fn check(&self, row: &Value, case: &str) {
        let id = row["id"].as_str().expect("every row has an id");
        if row.get("present") == Some(&json!(false)) {
            assert!(!self.ids.contains_key(id), "{case}: {id} should be gone");
            return;
        }
        let node = self.node_id(id);
        let keys = row.as_object().expect("rows are objects");
        for (key, expected) in keys
            .iter()
            .filter(|(key, _)| !NOT_PROPERTIES.contains(&key.as_str()))
        {
            let expected = match key.as_str() {
                "actions" => sorted(expected),
                _ => expected.clone(),
            };
            let found = self.property(node, key, &expected);
            assert!(
                same(&found, &expected),
                "{case}: {id}.{key} is {found}, expected {expected}"
            );
        }
    }
}

fn actions() -> impl Iterator<Item = Action> {
    (0..).map_while(Action::n)
}

fn action(name: &str) -> Action {
    actions()
        .find(|action| format!("{action:?}") == name)
        .unwrap_or_else(|| panic!("expected.json: no AccessKit action {name}"))
}

fn state(node: &Node, name: &str) -> Value {
    let (_, read) = STATES
        .iter()
        .find(|(state, _)| *state == name)
        .unwrap_or_else(|| panic!("expected.json: no state {name} in STATES"));
    read(node)
}

fn sorted(actions: &Value) -> Value {
    let mut names: Vec<_> = actions.as_array().into_iter().flatten().cloned().collect();
    names.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
    Value::Array(names)
}

/// JSON equality where numbers compare by value (the table writes 50, AccessKit holds 50.0).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| same(a, b)))
        }
        _ => a == b,
    }
}

/// hello's window with a screen reader on, on its accessibility screen (entered by the table's entry row).
fn open<'a>(cx: &'a mut TestAppContext, table: &Value) -> &'a mut VisualTestContext {
    // The theme hello's launch sets, with the Linux row: the tree does not depend on the host.
    cx.update(|cx| {
        let row = parallax::parallax_platform::behaviour::behaviour(Some(
            parallax::parallax_platform::Target::Linux,
        ))
        .expect("Linux has a row");
        crate::hello_theme(row).set(cx);
    });
    let (_, cx) = cx.add_window_view(|_, cx| Hello::new(cx));
    cx.simulate_a11y_activation();
    let entry = &table["entry"];
    Tree::last(cx).check(entry, "entry");
    press(cx, &json!({ "id": entry["id"], "action": "Click" }));
    cx
}

/// Sends one `{id, action, data}` request the way an adapter does.
fn press(cx: &mut VisualTestContext, request: &Value) {
    let id = request["id"].as_str().expect("an action names its node");
    let target_node = Tree::last(cx).node_id(id);
    let action = action(
        request["action"]
            .as_str()
            .expect("an action names its action"),
    );
    let data = request.get("data");
    let numeric = data
        .and_then(|data| data.get("numeric_value"))
        .and_then(Value::as_f64)
        .map(ActionData::NumericValue);
    let text = data
        .and_then(|data| data.get("value"))
        .and_then(Value::as_str)
        .map(|value| ActionData::Value(value.into()));
    let data = numeric.or(text);
    cx.simulate_a11y_action(ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node,
        data,
    });
}

fn table() -> Value {
    serde_json::from_str(EXPECTED).expect("a11y/expected.json is JSON")
}

#[gpui::test]
fn the_tree_matches_the_node_table(cx: &mut TestAppContext) {
    let table = table();
    let cx = open(cx, &table);
    let tree = Tree::last(cx);
    for row in table["nodes"].as_array().expect("nodes is a list") {
        tree.check(row, "nodes");
    }
}

#[gpui::test]
fn each_action_changes_what_the_action_table_says(cx: &mut TestAppContext) {
    let table = table();
    for row in table["actions"].as_array().expect("actions is a list") {
        let case = format!("{} {}", row["id"], row["action"]);
        let cx = open(cx, &table);
        for given in row["given"].as_array().into_iter().flatten() {
            press(cx, given);
        }
        press(cx, row);
        let tree = Tree::last(cx);
        for expected in row["expect"].as_array().into_iter().flatten() {
            tree.check(expected, &case);
        }
        if let Some(focus) = row.get("focus").and_then(Value::as_str) {
            assert_eq!(tree.focus, tree.node_id(focus), "{case}: focus");
        }
    }
}
