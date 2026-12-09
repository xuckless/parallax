// Ported from AccessKit/accesskit platforms/ios/src/filters.rs @ accesskit_ios-v0.1.2 (c88605b9), moved to objc2 0.6.
// Fixes from AccessKit main @ 0977e030: #862, #873. Parallax: `Exposure` (a node shown beside its children, from
// Flutter's SemanticsObject.mm @ 3.50.1, BSD-3-Clause, see third_party/flutter/LICENSE) and its hit test.
// Copyright 2026 The AccessKit Authors. MIT OR Apache-2.0, see third_party/accesskit/ and third_party/accesskit/PORTED.md.

// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use accesskit::{Action, Point};
use accesskit_consumer::{FilterResult, NodeRef};
use std::iter::successors;

pub(crate) use accesskit_consumer::common_filter as filter;

use objc2_ui_kit::UIAccessibilityContainerType;

use crate::node::NodeWrapper;

/// How VoiceOver reaches a node (AccessKit's `filter_for_is_accessibility_element`).
///
/// VoiceOver ignores the children of an accessibility element, so a node
/// with children it must reach is a container instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Exposure {
    /// An element; its descendants only contribute to its label.
    Leaf,
    /// Parallax, from Flutter's `SemanticsObjectContainer` (SemanticsObject.mm): an element, and beside it its
    /// children, both in a container of their own (container.rs).
    ElementAndChildren,
    /// Not an element: VoiceOver reaches its children.
    Container,
    /// Neither it nor its descendants (AccessKit's filter drops the subtree).
    Hidden,
}

impl Exposure {
    pub(crate) fn is_element(self) -> bool {
        match self {
            Self::Leaf | Self::ElementAndChildren => true,
            Self::Container | Self::Hidden => false,
        }
    }
}

/// A node with a value, a toggled state, or actions other than focus is
/// an element. Its descendants only contribute to its label, unless one of
/// them can be acted on (a select's Clear button): AccessKit kept it a leaf,
/// which hid that child from VoiceOver; Parallax shows the node beside its
/// children, as Flutter shows every node with children. Likewise a labelled
/// node with such a child, which AccessKit made a container nobody reads.
pub(crate) fn exposure(node: &NodeRef) -> Exposure {
    match filter(node) {
        FilterResult::Include => {}
        FilterResult::ExcludeNode => return Exposure::Container,
        FilterResult::ExcludeSubtree => return Exposure::Hidden,
    }

    let wrapper = NodeWrapper(node);
    if wrapper.has_non_scroll_non_focus_action()
        || node.toggled().is_some()
        || node.has_value()
        || node.numeric_value().is_some()
    {
        return if has_actionable_or_container_child(node) {
            Exposure::ElementAndChildren
        } else {
            Exposure::Leaf
        };
    }

    // Parallax, from Flutter (`isFocusable`: a label is enough): a labelled
    // node VoiceOver must see past (a toast with a close button) is read too.
    // Not one iOS shows as a container (a list, a group, a landmark): VoiceOver
    // reads its label as it enters it. Not the window: its title is not content.
    if !node.is_root()
        && node.has_label()
        && wrapper.container_type() == UIAccessibilityContainerType::None
        && has_actionable_or_container_child(node)
    {
        return Exposure::ElementAndChildren;
    }

    if node.supports_action(Action::Focus, &filter) {
        return if has_actionable_or_container_child(node) {
            Exposure::Container
        } else {
            Exposure::Leaf
        };
    }

    if has_focusable_child_or_any_grandchild(node) {
        return Exposure::Container;
    }

    Exposure::Leaf
}

fn has_actionable_or_container_child(node: &NodeRef) -> bool {
    node.filtered_children(&filter).any(|child| {
        NodeWrapper(&child).has_non_scroll_action()
            || matches!(
                exposure(&child),
                Exposure::Container | Exposure::ElementAndChildren
            )
    })
}

fn has_focusable_child_or_any_grandchild(node: &NodeRef) -> bool {
    node.filtered_children(&filter).any(|child| {
        NodeWrapper(&child).can_be_focused() || child.filtered_children(&filter).next().is_some()
    })
}

/// Finds the accessibility element at a point, if any. Hit testing must only
/// return accessibility elements: VoiceOver reads whatever it is given, then
/// moves its cursor back to a real element.
///
/// Parallax: the outermost leaf around the hit wins, as it hides what is
/// under it; with none, the nearest element shown beside its children (a hit
/// on a select, not on its Clear button).
pub(crate) fn element_at_point<'a>(root: NodeRef<'a>, point: Point) -> Option<NodeRef<'a>> {
    let hit = root.node_at_point(point, &filter).unwrap_or(root);
    let around_hit = || successors(Some(hit), |node| node.filtered_parent(&filter));
    around_hit()
        .filter(|node| exposure(node) == Exposure::Leaf)
        .last()
        .or_else(|| around_hit().find(|node| exposure(node) == Exposure::ElementAndChildren))
}

#[cfg(test)]
mod tests {
    use super::*;
    use accesskit::{
        Action, Node as NodeBuilder, NodeId, Rect, Role, TreeId, TreeInfo, TreeUpdate,
    };

    const ROOT_ID: NodeId = NodeId(0);
    const CHILD_1_ID: NodeId = NodeId(1);

    fn build_tree(nodes: Vec<(NodeId, NodeBuilder)>) -> accesskit_consumer::Tree {
        build_tree_with_focus(nodes, None)
    }

    fn build_tree_with_focus(
        nodes: Vec<(NodeId, NodeBuilder)>,
        focus: Option<NodeId>,
    ) -> accesskit_consumer::Tree {
        let update = TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(ROOT_ID)),
            tree_id: TreeId::ROOT,
            focus: focus.unwrap_or(ROOT_ID),
        };
        accesskit_consumer::Tree::new(update, focus.is_some())
    }

    fn filter_node(nodes: Vec<(NodeId, NodeBuilder)>, target: NodeId) -> Exposure {
        filter_focused_node(nodes, None, target)
    }

    fn filter_focused_node(
        nodes: Vec<(NodeId, NodeBuilder)>,
        focus: Option<NodeId>,
        target: NodeId,
    ) -> Exposure {
        let tree = build_tree_with_focus(nodes, focus);
        let node = tree
            .state()
            .node_by_tree_local_id(target, TreeId::ROOT)
            .expect("the test tree holds the node");
        exposure(&node)
    }

    fn make_button(label: &str) -> NodeBuilder {
        let mut node = NodeBuilder::new(Role::Button);
        node.set_label(label);
        node.add_action(Action::Click);
        node
    }

    #[test]
    fn leaf_button_is_element() {
        let mut root = NodeBuilder::new(Role::Window);
        root.set_children(vec![CHILD_1_ID]);
        let child = make_button("OK");
        assert_eq!(
            filter_node(vec![(ROOT_ID, root), (CHILD_1_ID, child)], CHILD_1_ID),
            Exposure::Leaf,
        );
    }

    #[test]
    fn hidden_node_excluded() {
        let mut root = NodeBuilder::new(Role::Window);
        root.set_children(vec![CHILD_1_ID]);
        let mut hidden = make_button("Hidden");
        hidden.set_hidden();
        assert_eq!(
            filter_node(vec![(ROOT_ID, root), (CHILD_1_ID, hidden)], CHILD_1_ID),
            Exposure::Hidden,
        );
    }

    #[test]
    fn checkbox_with_label_child_is_leaf() {
        const CHECKBOX_ID: NodeId = NodeId(1);
        const LABEL_ID: NodeId = NodeId(2);
        let mut root = NodeBuilder::new(Role::Window);
        root.set_children(vec![CHECKBOX_ID]);
        let mut checkbox = NodeBuilder::new(Role::CheckBox);
        checkbox.add_action(Action::Click);
        checkbox.set_children(vec![LABEL_ID]);
        let mut label = NodeBuilder::new(Role::Label);
        label.set_value("Accept terms");
        assert_eq!(
            filter_node(
                vec![(ROOT_ID, root), (CHECKBOX_ID, checkbox), (LABEL_ID, label),],
                CHECKBOX_ID,
            ),
            Exposure::Leaf,
        );
    }

    const CONTAINER_ID: NodeId = NodeId(1);
    const BUTTON_ID: NodeId = NodeId(2);
    const LABEL_ID: NodeId = NodeId(3);

    // A container whose button covers only its right half, and whose button
    // gets its label from a child.
    fn hit_test(point: Point) -> Option<NodeId> {
        let mut root = NodeBuilder::new(Role::Window);
        root.set_bounds(Rect::new(0.0, 0.0, 200.0, 200.0));
        root.set_children(vec![CONTAINER_ID]);
        let mut container = NodeBuilder::new(Role::Group);
        container.set_bounds(Rect::new(0.0, 0.0, 200.0, 100.0));
        container.set_children(vec![BUTTON_ID]);
        let mut button = NodeBuilder::new(Role::Button);
        button.add_action(Action::Click);
        button.set_bounds(Rect::new(100.0, 0.0, 200.0, 100.0));
        button.set_children(vec![LABEL_ID]);
        let mut label = NodeBuilder::new(Role::Label);
        label.set_value("OK");
        label.set_bounds(Rect::new(120.0, 20.0, 180.0, 80.0));
        let tree = build_tree(vec![
            (ROOT_ID, root),
            (CONTAINER_ID, container),
            (BUTTON_ID, button),
            (LABEL_ID, label),
        ]);
        element_at_point(tree.state().root(), point).map(|node| node.locate().0)
    }

    #[test]
    fn hit_test_skips_containers() {
        assert_eq!(hit_test(Point::new(50.0, 50.0)), None);
    }

    #[test]
    fn hit_test_finds_leaf() {
        assert_eq!(hit_test(Point::new(110.0, 50.0)), Some(BUTTON_ID));
    }

    #[test]
    fn hit_test_skips_children_of_leaf() {
        assert_eq!(hit_test(Point::new(150.0, 50.0)), Some(BUTTON_ID));
    }

    const LIST_BOX_ID: NodeId = NodeId(1);
    const OPTION_1_ID: NodeId = NodeId(2);
    const OPTION_2_ID: NodeId = NodeId(3);

    fn focusable_list_box(active_descendant: Option<NodeId>) -> Vec<(NodeId, NodeBuilder)> {
        let mut root = NodeBuilder::new(Role::Window);
        root.set_bounds(Rect::new(0.0, 0.0, 200.0, 200.0));
        root.set_children(vec![LIST_BOX_ID]);
        let mut list_box = NodeBuilder::new(Role::ListBox);
        list_box.set_label("List");
        list_box.add_action(Action::Focus);
        list_box.set_bounds(Rect::new(0.0, 0.0, 200.0, 100.0));
        list_box.set_children(vec![OPTION_1_ID, OPTION_2_ID]);
        if let Some(id) = active_descendant {
            list_box.set_active_descendant(id);
        }
        let mut option_1 = NodeBuilder::new(Role::ListBoxOption);
        option_1.set_label("Option 1");
        option_1.add_action(Action::Click);
        option_1.set_bounds(Rect::new(0.0, 0.0, 100.0, 50.0));
        let mut option_2 = NodeBuilder::new(Role::ListBoxOption);
        option_2.set_label("Option 2");
        option_2.add_action(Action::Click);
        option_2.set_bounds(Rect::new(0.0, 50.0, 100.0, 100.0));
        vec![
            (ROOT_ID, root),
            (LIST_BOX_ID, list_box),
            (OPTION_1_ID, option_1),
            (OPTION_2_ID, option_2),
        ]
    }

    #[test]
    fn focusable_list_box_is_container() {
        assert_eq!(
            filter_node(focusable_list_box(None), LIST_BOX_ID),
            Exposure::Container,
        );
    }

    #[test]
    fn focused_list_box_with_active_descendant_is_container() {
        assert_eq!(
            filter_focused_node(
                focusable_list_box(Some(OPTION_1_ID)),
                Some(LIST_BOX_ID),
                LIST_BOX_ID,
            ),
            Exposure::Container,
        );
    }

    #[test]
    fn focusable_node_with_label_child_is_leaf() {
        const GROUP_ID: NodeId = NodeId(1);
        const LABEL_ID: NodeId = NodeId(2);
        let mut root = NodeBuilder::new(Role::Window);
        root.set_children(vec![GROUP_ID]);
        let mut group = NodeBuilder::new(Role::Group);
        group.add_action(Action::Focus);
        group.set_children(vec![LABEL_ID]);
        let mut label = NodeBuilder::new(Role::Label);
        label.set_value("Label");
        assert_eq!(
            filter_node(
                vec![(ROOT_ID, root), (GROUP_ID, group), (LABEL_ID, label)],
                GROUP_ID,
            ),
            Exposure::Leaf,
        );
    }

    fn hit_test_focusable_list_box(point: Point) -> Option<NodeId> {
        let tree = build_tree(focusable_list_box(None));
        element_at_point(tree.state().root(), point).map(|node| node.locate().0)
    }

    #[test]
    fn hit_test_finds_child_of_focusable_container() {
        assert_eq!(
            hit_test_focusable_list_box(Point::new(50.0, 75.0)),
            Some(OPTION_2_ID),
        );
    }

    #[test]
    fn hit_test_skips_focusable_container() {
        assert_eq!(hit_test_focusable_list_box(Point::new(150.0, 50.0)), None);
    }

    const SELECT_ID: NodeId = NodeId(1);
    const CLEAR_ID: NodeId = NodeId(2);
    const CLEAR_LABEL_ID: NodeId = NodeId(3);

    // Parallax: a select (a combo box with a value) at (0, 0, 200, 50), whose
    // Clear button covers (150, 0, 200, 50) and gets its label from a child.
    fn select_with_clear() -> Vec<(NodeId, NodeBuilder)> {
        let mut root = NodeBuilder::new(Role::Window);
        root.set_bounds(Rect::new(0.0, 0.0, 200.0, 200.0));
        root.set_children(vec![SELECT_ID]);
        let mut select = NodeBuilder::new(Role::ComboBox);
        select.set_label("City");
        select.set_value("Nairobi");
        select.add_action(Action::Click);
        select.add_action(Action::Focus);
        select.set_bounds(Rect::new(0.0, 0.0, 200.0, 50.0));
        select.set_children(vec![CLEAR_ID]);
        let mut clear = NodeBuilder::new(Role::Button);
        clear.add_action(Action::Click);
        clear.set_bounds(Rect::new(150.0, 0.0, 200.0, 50.0));
        clear.set_children(vec![CLEAR_LABEL_ID]);
        let mut label = NodeBuilder::new(Role::Label);
        label.set_value("Clear");
        label.set_bounds(Rect::new(160.0, 10.0, 190.0, 40.0));
        vec![
            (ROOT_ID, root),
            (SELECT_ID, select),
            (CLEAR_ID, clear),
            (CLEAR_LABEL_ID, label),
        ]
    }

    /// (row, role, focusable, child's action, exposure): a labelled status
    /// (a toast, which takes focus) is read beside its close button
    /// (AccessKit made it a container nobody read). Unchanged: with only
    /// text under it, a focusable toast is a leaf; a role iOS shows as a
    /// container stays one (VoiceOver reads a group's label as it enters it).
    #[test]
    fn labelled_node_with_actionable_child_shows_both() {
        let rows = [
            (
                "a toast with a close button",
                Role::Status,
                false,
                true,
                Exposure::ElementAndChildren,
            ),
            (
                "a focusable toast with a close button",
                Role::Status,
                true,
                true,
                Exposure::ElementAndChildren,
            ),
            (
                "a focusable toast with only text",
                Role::Status,
                true,
                false,
                Exposure::Leaf,
            ),
            (
                "a labelled dialog with a button",
                Role::Dialog,
                true,
                true,
                Exposure::Container,
            ),
            (
                "a labelled group with a button",
                Role::Group,
                false,
                true,
                Exposure::Container,
            ),
        ];
        for (name, role, focusable, clickable, expected) in rows {
            let mut root = NodeBuilder::new(Role::Window);
            root.set_children(vec![SELECT_ID]);
            let mut toast = NodeBuilder::new(role);
            toast.set_label("Saved");
            toast.set_children(vec![CLEAR_ID]);
            if focusable {
                toast.add_action(Action::Focus);
            }
            let mut child = NodeBuilder::new(Role::Button);
            child.set_label("Close");
            if clickable {
                child.add_action(Action::Click);
            }
            let nodes = vec![(ROOT_ID, root), (SELECT_ID, toast), (CLEAR_ID, child)];
            assert_eq!(filter_node(nodes, SELECT_ID), expected, "{name}");
        }
    }

    /// (row, node, exposure): the select is an element beside its Clear
    /// button (AccessKit made it a leaf that hid the button); the button
    /// still hides its label.
    #[test]
    fn value_node_with_actionable_child_shows_both() {
        let rows = [
            ("the select", SELECT_ID, Exposure::ElementAndChildren),
            ("its Clear button", CLEAR_ID, Exposure::Leaf),
            ("the button's label", CLEAR_LABEL_ID, Exposure::Leaf),
        ];
        for (name, id, expected) in rows {
            assert_eq!(filter_node(select_with_clear(), id), expected, "{name}");
        }
    }

    /// (row, point, element hit): the Clear button and its label hit the
    /// button, the rest of the select hits the select.
    #[test]
    fn hit_test_finds_select_and_its_clear_button() {
        let rows = [
            ("the select's text", Point::new(50.0, 25.0), Some(SELECT_ID)),
            ("the Clear button", Point::new(155.0, 25.0), Some(CLEAR_ID)),
            (
                "the button's label",
                Point::new(175.0, 25.0),
                Some(CLEAR_ID),
            ),
            ("below the select", Point::new(50.0, 100.0), None),
        ];
        let tree = build_tree(select_with_clear());
        for (name, point, expected) in rows {
            let hit = element_at_point(tree.state().root(), point).map(|node| node.locate().0);
            assert_eq!(hit, expected, "{name}");
        }
    }
}
