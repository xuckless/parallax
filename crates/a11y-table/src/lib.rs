//! An example's accessibility table (its `a11y/expected.json`) checked against a GPUI window on the test platform,
//! with the test platform playing the screen reader (patch 0073: `simulate_a11y_activation`, `simulate_a11y_action`,
//! `a11y_tree_updates`). Shared by examples/hello's table test (docs/examples-a11y.md) and examples/widgets' check
//! driver (docs/widgets-checks.md). Rows check AccessKit's `TreeUpdate`, not `Window::debug_a11y_tree_json`: the JSON
//! dump leaves out `author_id` and `modal`.
//!
//! A row is `{id, role, name, value, states, actions, parent}` (any subset), or `{id, present: false}` for a node
//! that must be gone. `states` holds AccessKit property names (`STATES`); `parent` is the nearest ancestor with an
//! accessibility id, or `window`. A node the platform adapters drop is absent here too: hidden, with everything inside
//! it, unless it has focus (accesskit_consumer's `common_filter`: patch 0110's covered pages and content behind a
//! modal).

#![cfg(not(target_family = "wasm"))]
#![allow(
    clippy::panic,
    clippy::expect_used,
    reason = "test support: a row the tree does not match stops the test (AGENTS.md, Errors)"
)]

#[cfg(target_os = "linux")]
pub mod headless;

use std::collections::HashMap;

use gpui::{
    Bounds, Pixels, VisualTestContext,
    accesskit::{Action, ActionData, ActionRequest, Node, NodeId, TreeId, TreeUpdate},
    point, px, size,
};
use serde_json::{Map, Value, json};

/// Row keys that are not node properties: what the row is about, and the widgets table's bookkeeping.
const NOT_PROPERTIES: [&str; 3] = ["id", "present", "screen"];

/// Reads one state off a node.
type ReadState = fn(&Node) -> Value;

/// State name → its value on a node, as the table writes it. Add a row to check another AccessKit property.
const STATES: [(&str, ReadState); 20] = [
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
    ("expanded", |node| json!(node.is_expanded())),
    ("selected", |node| json!(node.is_selected())),
    ("has_popup", |node| {
        json!(node.has_popup().map(|popup| format!("{popup:?}")))
    }),
    ("invalid", |node| json!(node.invalid().is_some())),
    ("required", |node| json!(node.is_required())),
    ("busy", |node| json!(node.is_busy())),
    ("description", |node| json!(node.description())),
];

/// The last tree the window sent, by accessibility id.
pub struct Tree {
    nodes: HashMap<NodeId, Node>,
    parents: HashMap<NodeId, NodeId>,
    ids: HashMap<String, NodeId>,
    pub focus: NodeId,
    scale: f32,
}

impl Tree {
    pub fn last(cx: &mut VisualTestContext) -> Tree {
        let update: TreeUpdate = cx
            .a11y_tree_updates()
            .pop()
            .expect("the window sent a tree after activation");
        let parents = update
            .nodes
            .iter()
            .flat_map(|(id, node)| node.children().iter().map(move |child| (*child, *id)))
            .collect();
        let nodes: HashMap<NodeId, Node> = update.nodes.into_iter().collect();
        let ids = nodes
            .iter()
            .filter(|(id, _)| !dropped(&nodes, &parents, update.focus, **id))
            .filter_map(|(id, node)| Some((node.author_id()?.to_string(), *id)))
            .collect();
        Tree {
            nodes,
            parents,
            ids,
            focus: update.focus,
            scale: cx.update(|window, _| window.scale_factor()),
        }
    }

    pub fn node_id(&self, id: &str) -> NodeId {
        *self.ids.get(id).unwrap_or_else(|| {
            let mut ids: Vec<_> = self.ids.keys().collect();
            ids.sort();
            panic!("no node {id} in the tree; it has {ids:?}")
        })
    }

    /// The node with this accessibility id.
    pub fn node(&self, id: &str) -> &Node {
        &self.nodes[&self.node_id(id)]
    }

    /// Whether a node with this accessibility id is in the tree.
    pub fn has(&self, id: &str) -> bool {
        self.ids.contains_key(id)
    }

    /// The node's bounds in window px (AccessKit's are physical).
    pub fn bounds(&self, id: &str) -> Bounds<Pixels> {
        let rect = self.nodes[&self.node_id(id)]
            .bounds()
            .unwrap_or_else(|| panic!("{id} has no bounds"));
        let scale = f64::from(self.scale);
        Bounds::new(
            point(px((rect.x0 / scale) as f32), px((rect.y0 / scale) as f32)),
            size(
                px((rect.width() / scale) as f32),
                px((rect.height() / scale) as f32),
            ),
        )
    }

    /// The accessibility id of the node a screen reader is on, if it has one: the focused node, or the active
    /// descendant it names (a listbox's highlighted row). Every AccessKit adapter reports that node as focused and
    /// the node holding it as not (accesskit_consumer 0.38 `Tree::focus`, `Node::is_focused`), so Orca, Narrator and
    /// NVDA follow the row through focus events.
    pub fn focused(&self) -> Option<&str> {
        let focused = &self.nodes[&self.focus];
        let on = focused
            .active_descendant()
            .filter(|id| self.nodes.contains_key(id))
            .unwrap_or(self.focus);
        self.nodes[&on].author_id()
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
    pub fn check(&self, row: &Value, case: &str) {
        let id = row["id"].as_str().expect("every row has an id");
        if row.get("present") == Some(&json!(false)) {
            assert!(!self.has(id), "{case}: {id} should be gone");
            return;
        }
        assert!(self.has(id), "{case}: no node {id}");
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

/// Whether the adapters drop the node: it or an ancestor is hidden and not the focused node (accesskit_consumer's
/// `common_filter` excludes a hidden node's subtree, but includes a focused node).
fn dropped(
    nodes: &HashMap<NodeId, Node>,
    parents: &HashMap<NodeId, NodeId>,
    focus: NodeId,
    id: NodeId,
) -> bool {
    std::iter::successors(Some(id), |node| parents.get(node).copied())
        .any(|node| node != focus && nodes.get(&node).is_some_and(Node::is_hidden))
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

/// Sends one screen reader action the way an adapter does: AccessKit's action named `action` to the node with
/// accessibility id `id`, with `data`, if any: `{"numeric_value": n}`, `{"value": "text"}` or, for a
/// `CustomAction`, `{"label": "…"}` (the node's custom action with that description).
pub fn press(cx: &mut VisualTestContext, id: &str, action_name: &str, data: Option<&Value>) {
    let tree = Tree::last(cx);
    let target_node = tree.node_id(id);
    let custom = data
        .and_then(|data| data.get("label"))
        .and_then(Value::as_str)
        .map(|label| {
            let actions = tree.nodes[&target_node].custom_actions();
            let found = actions
                .iter()
                .find(|action| &*action.description == label)
                .unwrap_or_else(|| panic!("{id} has no custom action {label}"));
            ActionData::CustomAction(found.id)
        });
    let numeric = data
        .and_then(|data| data.get("numeric_value"))
        .and_then(Value::as_f64)
        .map(ActionData::NumericValue);
    let text = data
        .and_then(|data| data.get("value"))
        .and_then(Value::as_str)
        .map(|value| ActionData::Value(value.into()));
    cx.simulate_a11y_action(ActionRequest {
        action: action(action_name),
        target_tree: TreeId::ROOT,
        target_node,
        data: numeric.or(text).or(custom),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::accesskit::Role;

    /// Which nodes the adapters drop: (name, hidden nodes, focus, node) → dropped. The tree is 1 → 2 → 3.
    #[test]
    fn dropped_nodes() {
        let rows: [(&str, &[u64], u64, u64, bool); 6] = [
            ("nothing hidden", &[], 1, 3, false),
            ("a hidden node", &[3], 1, 3, true),
            ("inside a hidden node (a covered page)", &[2], 1, 3, true),
            ("the hidden node's parent stays", &[2], 1, 1, false),
            ("a focused hidden node stays", &[3], 3, 3, false),
            (
                "focus inside a hidden node does not keep it",
                &[2],
                3,
                3,
                true,
            ),
        ];
        for (name, hidden, focus, node, expected) in rows {
            let nodes: HashMap<NodeId, Node> = [1, 2, 3]
                .into_iter()
                .map(|id| {
                    let mut node = Node::new(Role::GenericContainer);
                    if hidden.contains(&id) {
                        node.set_hidden();
                    }
                    (NodeId(id), node)
                })
                .collect();
            let parents = HashMap::from([(NodeId(2), NodeId(1)), (NodeId(3), NodeId(2))]);
            assert_eq!(
                dropped(&nodes, &parents, NodeId(focus), NodeId(node)),
                expected,
                "{name}"
            );
        }
    }
}
