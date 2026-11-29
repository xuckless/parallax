// `SemanticsNodeUpdate`, `SemanticsFlags`, `Tristate`, `CheckedState` and `SemanticsAction` keep the names and fields of
// flutter/flutter engine/src/flutter/lib/web_ui/lib/src/engine/semantics/semantics.dart (`SemanticsNodeUpdate`) and
// lib/ui/semantics.dart @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors.
// BSD-3-Clause, see third_party/flutter/LICENSE.

//! One node of GPUI's AccessKit tree as Flutter's web engine reads a node: `SemanticsNodeUpdate`'s fields, filled
//! from the AccessKit node by [`SemanticsNodeUpdate::from_node`]. The rest of the port reads only these fields, so
//! Flutter's role and behaviour code is kept as it is and the AccessKit glue is this file's tables.

use gpui::accesskit::{Action, Live, NodeId, Role, Toggled};

/// Flutter's `ui.Tristate`: a flag the node may have no opinion on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tristate {
    #[default]
    None,
    IsTrue,
    IsFalse,
}

impl Tristate {
    fn from_option(value: Option<bool>) -> Self {
        match value {
            None => Tristate::None,
            Some(true) => Tristate::IsTrue,
            Some(false) => Tristate::IsFalse,
        }
    }
}

/// Flutter's `ui.CheckedState`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckedState {
    #[default]
    None,
    IsTrue,
    IsFalse,
    Mixed,
}

/// Flutter's `ui.SemanticsFlags`, the flags the ported roles and behaviours read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SemanticsFlags {
    pub is_checked: CheckedState,
    pub is_toggled: Tristate,
    pub is_selected: Tristate,
    pub is_enabled: Tristate,
    pub is_focused: Tristate,
    pub is_expanded: Tristate,
    pub is_required: Tristate,
    pub is_button: bool,
    pub is_image: bool,
    pub is_hidden: bool,
    pub is_in_mutually_exclusive_group: bool,
    pub has_implicit_scrolling: bool,
    pub is_live_region: bool,
}

/// Flutter's `ui.SemanticsAction`, the actions the ported roles send or read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SemanticsAction {
    Tap,
    ScrollLeft,
    ScrollRight,
    ScrollUp,
    ScrollDown,
    Increase,
    Decrease,
    Focus,
    ScrollToOffset,
}

/// Flutter action ↔ AccessKit action, both ways: a node supports the Flutter action when it supports the AccessKit
/// one, and a DOM event that sends the Flutter action sends the AccessKit request. Add a row to map another action.
pub const ACTIONS: [(SemanticsAction, Action); 9] = [
    (SemanticsAction::Tap, Action::Click),
    (SemanticsAction::ScrollLeft, Action::ScrollLeft),
    (SemanticsAction::ScrollRight, Action::ScrollRight),
    (SemanticsAction::ScrollUp, Action::ScrollUp),
    (SemanticsAction::ScrollDown, Action::ScrollDown),
    (SemanticsAction::Increase, Action::Increment),
    (SemanticsAction::Decrease, Action::Decrement),
    (SemanticsAction::Focus, Action::Focus),
    (SemanticsAction::ScrollToOffset, Action::SetScrollOffset),
];

impl SemanticsAction {
    /// The AccessKit action a DOM event sends for this one (`ACTIONS`).
    pub fn accesskit(self) -> Option<Action> {
        ACTIONS
            .iter()
            .find(|(action, _)| *action == self)
            .map(|(_, accesskit)| *accesskit)
    }
}

/// Flutter's `ui.SemanticsRole`, the roles that pick an `EngineSemanticsRole` before the flags do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SemanticsRole {
    #[default]
    None,
    Slider,
}

/// What an AccessKit role says in Flutter's terms: the `ui.SemanticsRole` and the flags the role implies.
#[derive(Clone, Copy, Debug, Default)]
struct RoleFlags {
    role: SemanticsRole,
    is_button: bool,
    is_image: bool,
    /// The checked state comes from `toggled` as a check box (`isChecked`), or as a switch (`isToggled`).
    checked_from_toggled: Option<Checked>,
    is_in_mutually_exclusive_group: bool,
    has_implicit_scrolling: bool,
    /// Label nodes (GPUI's text) carry their text as `value`, which Flutter calls the label.
    label_from_value: bool,
}

#[derive(Clone, Copy, Debug)]
enum Checked {
    AsChecked,
    AsToggled,
}

const NO_FLAGS: RoleFlags = RoleFlags {
    role: SemanticsRole::None,
    is_button: false,
    is_image: false,
    checked_from_toggled: None,
    is_in_mutually_exclusive_group: false,
    has_implicit_scrolling: false,
    label_from_value: false,
};

/// AccessKit role → Flutter role and flags. A role with no row has none (Flutter then picks by actions: tappable,
/// incrementable, ...). Batch 2 adds text fields, links, dialogs, tabs, tables, menus, lists and landmarks as rows.
const ROLES: [(Role, RoleFlags); 9] = [
    (
        Role::Button,
        RoleFlags {
            is_button: true,
            ..NO_FLAGS
        },
    ),
    (
        Role::DefaultButton,
        RoleFlags {
            is_button: true,
            ..NO_FLAGS
        },
    ),
    (
        Role::Image,
        RoleFlags {
            is_image: true,
            ..NO_FLAGS
        },
    ),
    (
        Role::CheckBox,
        RoleFlags {
            checked_from_toggled: Some(Checked::AsChecked),
            ..NO_FLAGS
        },
    ),
    (
        Role::Switch,
        RoleFlags {
            checked_from_toggled: Some(Checked::AsToggled),
            ..NO_FLAGS
        },
    ),
    (
        Role::RadioButton,
        RoleFlags {
            checked_from_toggled: Some(Checked::AsChecked),
            is_in_mutually_exclusive_group: true,
            ..NO_FLAGS
        },
    ),
    (
        Role::ScrollView,
        RoleFlags {
            has_implicit_scrolling: true,
            ..NO_FLAGS
        },
    ),
    (
        Role::Slider,
        RoleFlags {
            role: SemanticsRole::Slider,
            ..NO_FLAGS
        },
    ),
    (
        Role::Label,
        RoleFlags {
            label_from_value: true,
            ..NO_FLAGS
        },
    ),
];

/// A rectangle in GPUI's window coordinates (device pixels, as AccessKit bounds are).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Rect {
    pub fn width(&self) -> f64 {
        self.right - self.left
    }

    pub fn height(&self) -> f64 {
        self.bottom - self.top
    }
}

/// Flutter's `SemanticsNodeUpdate`, the fields the ported code reads. Strings are empty when unset, as Flutter's are.
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticsNodeUpdate {
    pub id: NodeId,
    pub flags: SemanticsFlags,
    pub actions: Vec<SemanticsAction>,
    pub rect: Rect,
    pub identifier: String,
    pub label: String,
    pub hint: String,
    pub value: String,
    pub increased_value: String,
    pub decreased_value: String,
    pub tooltip: String,
    /// Traversal order, which is also hit-test order: AccessKit has one child order.
    pub children: Vec<NodeId>,
    pub scroll_position: f64,
    pub scroll_extent_max: f64,
    pub scroll_extent_min: f64,
    pub heading_level: usize,
    pub role: SemanticsRole,
    /// Nodes read as this node's children wherever they are in the tree (`aria-owns`): AccessKit's `owns`, the
    /// parent's side of Flutter's `traversalParent`.
    pub owns: Vec<NodeId>,
    /// Whether a live region is assertive (AccessKit's `live`); Flutter's live regions are always polite.
    pub assertive: bool,
}

/// Flutter's defaults (`SemanticsTester.updateNode`'s): empty strings, no flags, no children, a zero rect.
impl Default for SemanticsNodeUpdate {
    fn default() -> Self {
        Self {
            id: NodeId(0),
            flags: SemanticsFlags::default(),
            actions: Vec::new(),
            rect: Rect::default(),
            identifier: String::new(),
            label: String::new(),
            hint: String::new(),
            value: String::new(),
            increased_value: String::new(),
            decreased_value: String::new(),
            tooltip: String::new(),
            children: Vec::new(),
            scroll_position: 0.0,
            scroll_extent_max: 0.0,
            scroll_extent_min: 0.0,
            heading_level: 0,
            role: SemanticsRole::None,
            owns: Vec::new(),
            assertive: false,
        }
    }
}

impl SemanticsNodeUpdate {
    /// Flutter's fields from AccessKit's node `node` of the consumer tree (bounds in window coordinates, focus from the
    /// tree). The one place that reads AccessKit properties.
    pub fn from_node(node: &accesskit_consumer::Node) -> Self {
        let data = node.data();
        let role_flags = ROLES
            .iter()
            .find(|(role, _)| *role == data.role())
            .map_or(NO_FLAGS, |(_, flags)| *flags);
        let supports = |action| data.supports_action(action);
        let actions: Vec<SemanticsAction> = ACTIONS
            .iter()
            .filter(|(_, accesskit)| supports(*accesskit))
            .map(|(action, _)| *action)
            .collect();
        let toggled = data.toggled();
        let checked = |state: Option<Toggled>| match state {
            None => CheckedState::None,
            Some(Toggled::True) => CheckedState::IsTrue,
            Some(Toggled::False) => CheckedState::IsFalse,
            Some(Toggled::Mixed) => CheckedState::Mixed,
        };
        let (is_checked, is_toggled) = match role_flags.checked_from_toggled {
            None => (CheckedState::None, Tristate::None),
            Some(Checked::AsChecked) => (checked(toggled.or(Some(Toggled::False))), Tristate::None),
            Some(Checked::AsToggled) => (
                CheckedState::None,
                Tristate::from_option(Some(toggled == Some(Toggled::True))),
            ),
        };
        let interactive = supports(Action::Click) || supports(Action::Focus);
        let is_enabled = match (data.is_disabled(), interactive) {
            (true, _) => Tristate::IsFalse,
            (false, true) => Tristate::IsTrue,
            (false, false) => Tristate::None,
        };
        // Only nodes that take focus have an opinion: GPUI's tree points focus at the root when nothing has it.
        let is_focused = match (supports(Action::Focus), node.is_focused_in_tree()) {
            (true, true) => Tristate::IsTrue,
            (true, false) => Tristate::IsFalse,
            (false, _) => Tristate::None,
        };
        let rect = node.bounding_box().map_or(Rect::default(), |bounds| Rect {
            left: bounds.x0,
            top: bounds.y0,
            right: bounds.x1,
            bottom: bounds.y1,
        });
        let text = |value: Option<&str>| value.unwrap_or_default().to_string();
        let (label, value) = match role_flags.label_from_value {
            true => (text(data.value().or(data.label())), String::new()),
            false => (text(data.label()), numeric_or_text_value(data)),
        };
        // Vertical scrolling wins, as in Flutter's `isVerticalScrollContainer` checks.
        let vertical = data.scroll_y_max().is_some()
            || supports(Action::ScrollDown)
            || supports(Action::ScrollUp);
        let (scroll_position, scroll_extent_min, scroll_extent_max) = match vertical {
            true => (data.scroll_y(), data.scroll_y_min(), data.scroll_y_max()),
            false => (data.scroll_x(), data.scroll_x_min(), data.scroll_x_max()),
        };
        // Whether the value has reached `limit` going in `direction` (1: up to the maximum, -1: down to the minimum).
        let at_limit = |limit: Option<f64>, direction: f64| match (data.numeric_value(), limit) {
            (Some(value), Some(limit)) => (value - limit) * direction >= 0.0,
            (None, _) | (_, None) => false,
        };
        let step = |sign: f64| {
            let value = data.numeric_value()?;
            let step = data.numeric_value_step().unwrap_or(1.0);
            Some(format_number(value + sign * step))
        };
        Self {
            id: node.locate().0,
            flags: SemanticsFlags {
                is_checked,
                is_toggled,
                is_selected: Tristate::from_option(data.is_selected()),
                is_enabled,
                is_focused,
                is_expanded: Tristate::from_option(data.is_expanded()),
                is_required: match data.is_required() {
                    true => Tristate::IsTrue,
                    false => Tristate::None,
                },
                is_button: role_flags.is_button,
                is_image: role_flags.is_image,
                is_hidden: data.is_hidden(),
                is_in_mutually_exclusive_group: role_flags.is_in_mutually_exclusive_group,
                has_implicit_scrolling: role_flags.has_implicit_scrolling,
                is_live_region: data.live().is_some_and(|live| live != Live::Off),
            },
            // Flutter can step a value when its framework names the next one; AccessKit, when the action is there
            // and the value is short of its limit.
            increased_value: match supports(Action::Increment)
                && !at_limit(data.max_numeric_value(), 1.0)
            {
                true => step(1.0).unwrap_or_else(|| value.clone()),
                false => String::new(),
            },
            decreased_value: match supports(Action::Decrement)
                && !at_limit(data.min_numeric_value(), -1.0)
            {
                true => step(-1.0).unwrap_or_else(|| value.clone()),
                false => String::new(),
            },
            actions,
            rect,
            identifier: text(data.author_id()),
            label,
            hint: text(data.description()),
            value,
            tooltip: text(data.tooltip()),
            children: data.children().to_vec(),
            scroll_position: scroll_position.unwrap_or_default(),
            scroll_extent_max: scroll_extent_max.unwrap_or_default(),
            scroll_extent_min: scroll_extent_min.unwrap_or_default(),
            // AccessKit counts a level from 0, Flutter's `headingLevel` (as ARIA) from 1.
            heading_level: match data.role() {
                Role::Heading => data.level().map_or(2, |level| level + 1),
                _ => 0,
            },
            role: role_flags.role,
            owns: data.owns().to_vec(),
            assertive: data.live() == Some(Live::Assertive),
        }
    }

    pub fn has_action(&self, action: SemanticsAction) -> bool {
        self.actions.contains(&action)
    }
}

/// The text value, else the numeric one (a slider's).
fn numeric_or_text_value(data: &gpui::accesskit::Node) -> String {
    match (data.value(), data.numeric_value()) {
        (Some(value), _) => value.to_string(),
        (None, Some(number)) => format_number(number),
        (None, None) => String::new(),
    }
}

/// `50` rather than `50.0`, as a screen reader reads it.
fn format_number(number: f64) -> String {
    format!("{number}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::accesskit::{Node, Tree, TreeId, TreeUpdate};

    fn update_for(node: Node, focused: bool) -> SemanticsNodeUpdate {
        let root = NodeId(0);
        let child = NodeId(1);
        let mut window = Node::new(Role::Window);
        window.set_children(vec![child]);
        let tree = accesskit_consumer::Tree::new(
            TreeUpdate {
                nodes: vec![(root, window), (child, node)],
                tree: Some(Tree::new(root)),
                tree_id: TreeId::ROOT,
                focus: if focused { child } else { root },
            },
            true,
        );
        let state = tree.state();
        let node = state
            .node_by_tree_local_id(child, TreeId::ROOT)
            .expect("the child is in the tree");
        SemanticsNodeUpdate::from_node(&node)
    }

    fn node(role: Role, build: impl FnOnce(&mut Node)) -> Node {
        let mut node = Node::new(role);
        build(&mut node);
        node
    }

    /// Each row: AccessKit node → the Flutter fields it must give.
    #[test]
    fn accesskit_nodes_read_as_flutter_fields() {
        type Check = fn(&SemanticsNodeUpdate) -> bool;
        let rows: [(&str, Node, bool, Check); 15] = [
            ("button: isButton", node(Role::Button, |_| {}), false, |u| {
                u.flags.is_button
            }),
            (
                "label node: its value is the label",
                node(Role::Label, |n| n.set_value("Hello")),
                false,
                |u| u.label == "Hello" && u.value.is_empty(),
            ),
            (
                "click: tap action, enabled",
                node(Role::Button, |n| n.add_action(Action::Click)),
                false,
                |u| u.has_action(SemanticsAction::Tap) && u.flags.is_enabled == Tristate::IsTrue,
            ),
            (
                "disabled control: isEnabled false",
                node(Role::Button, |n| {
                    n.add_action(Action::Click);
                    n.set_disabled();
                }),
                false,
                |u| u.flags.is_enabled == Tristate::IsFalse,
            ),
            (
                "no actions: no enabled state",
                node(Role::GenericContainer, |_| {}),
                false,
                |u| u.flags.is_enabled == Tristate::None,
            ),
            (
                "check box toggled true: isChecked",
                node(Role::CheckBox, |n| n.set_toggled(Toggled::True)),
                false,
                |u| {
                    u.flags.is_checked == CheckedState::IsTrue
                        && u.flags.is_toggled == Tristate::None
                },
            ),
            (
                "check box with no toggled: unchecked",
                node(Role::CheckBox, |_| {}),
                false,
                |u| u.flags.is_checked == CheckedState::IsFalse,
            ),
            (
                "switch: isToggled",
                node(Role::Switch, |n| n.set_toggled(Toggled::True)),
                false,
                |u| {
                    u.flags.is_toggled == Tristate::IsTrue
                        && u.flags.is_checked == CheckedState::None
                },
            ),
            (
                "radio: checked, in a mutually exclusive group",
                node(Role::RadioButton, |n| n.set_toggled(Toggled::False)),
                false,
                |u| {
                    u.flags.is_checked == CheckedState::IsFalse
                        && u.flags.is_in_mutually_exclusive_group
                },
            ),
            (
                "focusable and focused",
                node(Role::Button, |n| n.add_action(Action::Focus)),
                true,
                |u| u.flags.is_focused == Tristate::IsTrue,
            ),
            (
                "focused without a Focus action (GPUI's root when nothing has focus): no opinion",
                node(Role::GenericContainer, |_| {}),
                true,
                |u| u.flags.is_focused == Tristate::None,
            ),
            (
                "focusable, not focused",
                node(Role::Button, |n| n.add_action(Action::Focus)),
                false,
                |u| u.flags.is_focused == Tristate::IsFalse,
            ),
            (
                "slider: numeric value, increase and decrease by its step",
                node(Role::Slider, |n| {
                    n.set_numeric_value(50.0);
                    n.set_numeric_value_step(10.0);
                    n.add_action(Action::Increment);
                    n.add_action(Action::Decrement);
                }),
                false,
                |u| {
                    u.role == SemanticsRole::Slider
                        && u.value == "50"
                        && u.increased_value == "60"
                        && u.decreased_value == "40"
                },
            ),
            (
                "polite live region",
                node(Role::Label, |n| n.set_live(Live::Polite)),
                false,
                |u| u.flags.is_live_region && !u.assertive,
            ),
            (
                "heading: its level",
                node(Role::Heading, |n| n.set_level(2)),
                false,
                |u| u.heading_level == 3,
            ),
        ];
        for (name, node, focused, check) in rows {
            let update = update_for(node, focused);
            assert!(check(&update), "{name}: {update:?}");
        }
    }

    #[test]
    fn every_flutter_action_has_one_accesskit_action() {
        for (action, accesskit) in ACTIONS {
            assert_eq!(action.accesskit(), Some(accesskit), "{action:?}");
            assert_eq!(
                ACTIONS.iter().filter(|(a, _)| *a == action).count(),
                1,
                "{action:?}"
            );
        }
    }
}
