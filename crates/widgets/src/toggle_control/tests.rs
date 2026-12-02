//! Helpers the toggle tests share (screen reader nodes and actions), and the semantic style order every toggle uses.

use gpui::{
    VisualTestContext,
    accesskit::{Action, ActionData, ActionRequest, Node, NodeId, TreeId},
};

use super::*;

/// The newest copy of every node the window sent its screen reader.
pub(crate) fn nodes(cx: &mut VisualTestContext) -> Vec<(NodeId, Node)> {
    let mut seen = std::collections::HashSet::new();
    cx.a11y_tree_updates()
        .into_iter()
        .rev()
        .flat_map(|update| update.nodes)
        .filter(|(id, _)| seen.insert(*id))
        .collect()
}

/// The newest node labelled `label`.
pub(crate) fn node(cx: &mut VisualTestContext, label: &str) -> (NodeId, Node) {
    nodes(cx)
        .into_iter()
        .find(|(_, node)| node.label() == Some(label))
        .expect("a node with the label")
}

/// A screen reader asks the node labelled `label` for `action`.
pub(crate) fn act(
    cx: &mut VisualTestContext,
    label: &str,
    action: Action,
    data: Option<ActionData>,
) {
    let (target, _) = node(cx, label);
    cx.simulate_a11y_action(ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: target,
        data,
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// gpui-base's `semantic_root_styles_follow_{checkbox,switch,radio}_priority` and the parts'
/// `…_projects_checked_disabled_and_instance_style_priority`, as one table: (toggled, disabled) → the opacity the
/// indicator gets. Value state first, disabled last.
#[test]
fn semantic_styles_follow_the_shared_priority() {
    let styles = ToggleStyles::default()
        .checked(|style| style.opacity(0.8))
        .mixed(|style| style.opacity(0.7))
        .disabled(|style| style.opacity(0.5));
    let rows = [
        ("normal", Toggled::False, false, None),
        ("checked", Toggled::True, false, Some(0.8)),
        ("mixed", Toggled::Mixed, false, Some(0.7)),
        ("disabled", Toggled::False, true, Some(0.5)),
        ("checked-disabled", Toggled::True, true, Some(0.5)),
        ("mixed-disabled", Toggled::Mixed, true, Some(0.5)),
    ];
    for (name, toggled, disabled, opacity) in rows {
        assert_eq!(styles.resolve(toggled, disabled).opacity, opacity, "{name}");
    }

    // gpui-base's `combined` row: a checked border and a disabled opacity both apply.
    let color = gpui::hsla(0.6, 0.7, 0.5, 1.0);
    let combined = ToggleStyles::default()
        .checked(|style| style.border_color(color))
        .disabled(|style| style.opacity(0.5))
        .resolve(Toggled::True, true);
    assert_eq!(combined.border_color, Some(color));
    assert_eq!(combined.opacity, Some(0.5));
}

/// gpui-kit's logical `label_side` with `flex_row_dir`: (label side, right to left) → whether the row runs reversed.
#[test]
fn the_row_reverses_for_a_start_label_or_right_to_left() {
    let rows = [
        (LabelSide::End, false, false),
        (LabelSide::Start, false, true),
        (LabelSide::End, true, true),
        (LabelSide::Start, true, false),
    ];
    for (side, rtl, reversed) in rows {
        assert_eq!(row_reversed(side, rtl), reversed, "{side:?} rtl {rtl}");
    }
}
