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
/// `…_projects_checked_disabled_and_instance_style_priority`, as one table on the indicator part: (toggled, disabled)
/// → the opacity it gets. Its base row first, value state next, disabled last.
#[test]
fn semantic_styles_follow_the_shared_priority() {
    use crate::State::{Checked, Disabled, Mixed};
    let part = TogglePart::Indicator;
    let styles = crate::PartStyles::<TogglePart>::default()
        .part(part, |style| style.opacity(0.9))
        .part_state(part, Checked, |style| style.opacity(0.8))
        .part_state(part, Mixed, |style| style.opacity(0.7))
        .part_state(part, Disabled, |style| style.opacity(0.5));
    let rows = [
        ("normal", Toggled::False, false, Some(0.9)),
        ("checked", Toggled::True, false, Some(0.8)),
        ("mixed", Toggled::Mixed, false, Some(0.7)),
        ("disabled", Toggled::False, true, Some(0.5)),
        ("checked-disabled", Toggled::True, true, Some(0.5)),
        ("mixed-disabled", Toggled::Mixed, true, Some(0.5)),
    ];
    for (name, toggled, disabled, opacity) in rows {
        let active = active_states(toggled, false, false, disabled);
        assert_eq!(styles.resolve(part, &active).opacity, opacity, "{name}");
        assert_eq!(
            styles.resolve(TogglePart::Mark, &active).opacity,
            None,
            "{name}: another part"
        );
    }

    // gpui-base's `combined` row: a checked border and a disabled opacity both apply.
    let color = gpui::hsla(0.6, 0.7, 0.5, 1.0);
    let combined = crate::PartStyles::<TogglePart>::default()
        .part_state(part, Checked, |style| style.border_color(color))
        .part_state(part, Disabled, |style| style.opacity(0.5))
        .resolve(part, &active_states(Toggled::True, false, false, true));
    assert_eq!(combined.border_color, Some(color));
    assert_eq!(combined.opacity, Some(0.5));
}

/// The states a toggle is in, in style order: (toggled, focus-visible, invalid, disabled) → states.
#[test]
fn active_states_come_in_style_order() {
    use crate::State::{Checked, Disabled, FocusVisible, Invalid, Mixed};
    let rows: [(Toggled, bool, bool, bool, &[crate::State]); 4] = [
        (Toggled::False, false, false, false, &[]),
        (Toggled::True, true, false, false, &[FocusVisible, Checked]),
        (Toggled::Mixed, false, true, false, &[Mixed, Invalid]),
        (
            Toggled::True,
            false,
            true,
            true,
            &[Checked, Invalid, Disabled],
        ),
    ];
    for (toggled, focus, invalid, disabled, states) in rows {
        assert_eq!(
            active_states(toggled, focus, invalid, disabled),
            states,
            "{toggled:?} {focus} {invalid} {disabled}"
        );
    }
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
