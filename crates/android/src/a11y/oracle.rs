//! Oracle rows from flutter/flutter engine/src/flutter/shell/platform/android/test/io/flutter/view/
//! AccessibilityBridgeTest.java @ 3.50.1. Copyright 2014 The Flutter Authors. BSD-3-Clause, see
//! third_party/flutter/LICENSE.
//!
//! Each row is named after the Flutter test it translates: Flutter's semantics node becomes the AccessKit node GPUI
//! would send for it, and the row checks what the ported adapter decides (the node info's values, the events it
//! queues, the requests GPUI gets). Copying the decisions into an `AccessibilityNodeInfo` is JNI, checked on the
//! emulator (docs/android-a11y-checks.md). Where AccessKit's adapter differs from Flutter by design the row expects
//! AccessKit's behaviour and says so. Add a row per Flutter test that becomes checkable.

use accesskit::{
    Action, ActionData, ActionRequest, Node, NodeId, Rect, Role, TextPosition, TextSelection,
    Toggled, TreeId, TreeInfo, TreeUpdate, Uuid,
};
use jni::sys::jint;

use super::{
    Adapter, Hover,
    action::PlatformActionInner,
    event::{QueuedEvent, QueuedEvents},
    node::{Collection, CollectionItem, IsNativeView, NodeWrapper},
    stitch::{Importance, Stitched},
    support::*,
    util::*,
};

const ROOT: NodeId = NodeId(0);

/// A 100 × 100 window whose children are `children`, ids 1, 2, … in order; the first is focused if `focus` says so.
fn window(children: Vec<Node>, focus: NodeId) -> TreeUpdate {
    let ids: Vec<NodeId> = (1..=children.len() as u64).map(NodeId).collect();
    let mut root = Node::new(Role::Window);
    root.set_bounds(Rect::new(0.0, 0.0, 100.0, 100.0));
    root.set_children(ids.clone());
    let mut nodes = vec![(ROOT, root)];
    nodes.extend(ids.into_iter().zip(children));
    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(ROOT)),
        tree_id: TreeId::ROOT,
        focus,
    }
}

fn bounded(role: Role, bounds: [f64; 4]) -> Node {
    let mut node = Node::new(role);
    let [x0, y0, x1, y1] = bounds;
    node.set_bounds(Rect::new(x0, y0, x1, y1));
    node
}

/// An adapter a service has started reading `update` through (a hover outside every node activated it).
fn active(update: &TreeUpdate) -> Adapter {
    let mut adapter = Adapter::default();
    let hovered = adapter.on_hover_event(
        &mut Activation(update.clone()),
        MOTION_ACTION_HOVER_ENTER,
        -1.0,
        -1.0,
        NO_NATIVE_VIEWS,
    );
    assert!(hovered.is_some(), "the hover activates the adapter");
    adapter
}

fn hover(
    adapter: &mut Adapter,
    update: &TreeUpdate,
    action: jint,
    x: f32,
    y: f32,
) -> Option<Vec<QueuedEvent>> {
    adapter
        .on_hover_event(
            &mut Activation(update.clone()),
            action,
            x,
            y,
            NO_NATIVE_VIEWS,
        )
        .and_then(|hover| match hover {
            Hover::Taken(events) => Some(events.0),
            Hover::NativeView(_) => None,
        })
}

fn simple(action: jint) -> PlatformActionInner {
    PlatformActionInner::Simple { action }
}

/// One node's node-info decisions: `holds` reads them off the `NodeWrapper` of `node` (id 1 in a window).
struct InfoRow {
    name: &'static str,
    node: fn() -> Node,
    holds: fn(&NodeWrapper) -> bool,
}

/// Node infos: class names, descriptions, flags, ranges. Add a row per Flutter test of `createAccessibilityNodeInfo`.
#[test]
fn node_infos() {
    let rows = [
        InfoRow {
            name: "itDescribesNonTextFieldsWithAContentDescription",
            node: || {
                let mut node = Node::new(Role::Button);
                node.set_label("Hello, World");
                node
            },
            holds: |info| {
                info.content_description().as_deref() == Some("Hello, World")
                    && info.text().is_none()
            },
        },
        InfoRow {
            name: "itSetsFocusabilityBasedOnFlagsCorrectly: a scroll view is not focusable",
            node: || {
                let mut node = Node::new(Role::ScrollView);
                node.add_action(Action::ScrollDown);
                node
            },
            holds: |info| !info.is_focusable(),
        },
        InfoRow {
            name: "itSetsFocusabilityBasedOnFlagsCorrectly: read-only text is not focusable",
            node: || {
                let mut node = Node::new(Role::Label);
                node.set_value("read only");
                node
            },
            holds: |info| !info.is_focusable(),
        },
        InfoRow {
            // AccessKit: a node is focusable when GPUI gives it the focus action (tab-focusable), not by its flags.
            name: "itSetsFocusabilityBasedOnFlagsCorrectly: a check box GPUI can focus is focusable",
            node: || {
                let mut node = Node::new(Role::CheckBox);
                node.set_toggled(Toggled::False);
                node.add_action(Action::Focus);
                node
            },
            holds: |info| info.is_focusable(),
        },
        InfoRow {
            name: "itSetsCheckedStateBasedOnFlagsCorrectly: unchecked",
            node: || {
                let mut node = Node::new(Role::CheckBox);
                node.set_toggled(Toggled::False);
                node
            },
            holds: |info| {
                info.is_checkable()
                    && !info.is_checked()
                    && info.class_name() == "android.widget.CheckBox"
            },
        },
        InfoRow {
            name: "itSetsCheckedStateBasedOnFlagsCorrectly: checked",
            node: || {
                let mut node = Node::new(Role::CheckBox);
                node.set_toggled(Toggled::True);
                node
            },
            holds: |info| info.is_checkable() && info.is_checked(),
        },
        InfoRow {
            // AccessKit reads mixed as checked: before API 36 a node info's checked state is one boolean.
            name: "itSetsCheckedStateBasedOnFlagsCorrectly: mixed",
            node: || {
                let mut node = Node::new(Role::CheckBox);
                node.set_toggled(Toggled::Mixed);
                node
            },
            holds: |info| info.is_checkable() && info.is_checked(),
        },
        InfoRow {
            name: "itSetsCheckedStateBasedOnFlagsCorrectly: switch off",
            node: || {
                let mut node = Node::new(Role::Switch);
                node.set_toggled(Toggled::False);
                node
            },
            holds: |info| info.is_checkable() && !info.is_checked(),
        },
        InfoRow {
            name: "itSetsCheckedStateBasedOnFlagsCorrectly: switch on",
            node: || {
                let mut node = Node::new(Role::Switch);
                node.set_toggled(Toggled::True);
                node
            },
            holds: |info| info.is_checkable() && info.is_checked(),
        },
        InfoRow {
            // AccessKit names every scroll view a list (Flutter: ScrollView, HorizontalScrollView).
            name: "itAddsScrollViewToClassName",
            node: || {
                let mut node = Node::new(Role::ScrollView);
                node.add_action(Action::ScrollUp);
                node.add_action(Action::ScrollDown);
                node
            },
            holds: |info| info.class_name() == "android.widget.ListView",
        },
        InfoRow {
            name: "itAddsProgressBarToClassName",
            node: || Node::new(Role::ProgressIndicator),
            holds: |info| info.class_name() == "android.widget.ProgressBar",
        },
        InfoRow {
            name: "itAddsComboBoxToClassName",
            node: || Node::new(Role::ComboBox),
            holds: |info| info.class_name() == "android.widget.Spinner" && info.can_open_popup(),
        },
        InfoRow {
            name: "itAddsMenuToClassName",
            node: || Node::new(Role::Menu),
            holds: |info| info.class_name() == "android.widget.Spinner" && info.can_open_popup(),
        },
        InfoRow {
            name: "itAddsMenuItemToClassName",
            node: || Node::new(Role::MenuItem),
            holds: |info| info.class_name() == "android.view.MenuItem",
        },
        InfoRow {
            name: "itAddsMenuItemCheckboxToClassName",
            node: || Node::new(Role::MenuItemCheckBox),
            holds: |info| info.class_name() == "android.view.MenuItem",
        },
        InfoRow {
            name: "itAddsMenuItemRadioToClassName",
            node: || Node::new(Role::MenuItemRadio),
            holds: |info| info.class_name() == "android.view.MenuItem",
        },
        InfoRow {
            name: "itAddsListViewToClassName",
            node: || Node::new(Role::List),
            holds: |info| info.class_name() == "android.widget.ListView",
        },
        InfoRow {
            name: "itAddsRadioGroupToClassName",
            node: || Node::new(Role::RadioGroup),
            holds: |info| info.class_name() == "android.widget.RadioGroup",
        },
        InfoRow {
            name: "itAddsRangeInfoToProgressBar",
            node: || {
                let mut node = Node::new(Role::ProgressIndicator);
                node.set_numeric_value(50.0);
                node.set_min_numeric_value(0.0);
                node.set_max_numeric_value(100.0);
                node
            },
            holds: |info| {
                info.class_name() == "android.widget.ProgressBar"
                    && info.range().is_some_and(|range| {
                        (range.min, range.max, range.current) == (0.0, 100.0, 50.0)
                    })
            },
        },
        InfoRow {
            // AccessKit carries numbers, not Flutter's strings: "50%" of 0.0–5.0 is the value 2.5.
            name: "itAddsRangeInfoToSlider_withPercentage",
            node: || {
                let mut node = Node::new(Role::Slider);
                node.set_numeric_value(2.5);
                node.set_min_numeric_value(0.0);
                node.set_max_numeric_value(5.0);
                node
            },
            holds: |info| {
                info.class_name() == "android.widget.SeekBar"
                    && info.range().is_some_and(|range| {
                        (range.min, range.max, range.current) == (0.0, 5.0, 2.5)
                    })
            },
        },
        InfoRow {
            name: "itAddsActionSetProgressForSlider",
            node: || {
                let mut node = Node::new(Role::Slider);
                node.set_numeric_value(2.5);
                node.set_min_numeric_value(0.0);
                node.set_max_numeric_value(5.0);
                node.add_action(Action::SetValue);
                node
            },
            holds: |info| {
                info.class_name() == "android.widget.SeekBar" && info.supports_set_progress()
            },
        },
        InfoRow {
            name: "itOmitsActionSetProgressForProgressBar",
            node: || {
                let mut node = Node::new(Role::ProgressIndicator);
                node.set_numeric_value(50.0);
                node.set_min_numeric_value(0.0);
                node.set_max_numeric_value(100.0);
                node
            },
            holds: |info| {
                info.class_name() == "android.widget.ProgressBar" && !info.supports_set_progress()
            },
        },
        InfoRow {
            // AccessKit: the URL is the node info's `targetUrl` extra (Flutter: a URLSpan on the description).
            name: "itCreatesURLSpanForlinkURL",
            node: || {
                let mut node = Node::new(Role::Link);
                node.set_label("Hello");
                node.set_url("https://flutter.dev");
                node
            },
            holds: |info| {
                info.content_description().as_deref() == Some("Hello")
                    && info.url() == Some("https://flutter.dev")
            },
        },
        InfoRow {
            name: "itAddsRangeInfoToProgressBar_missingMinAndMaxValue",
            node: || {
                let mut node = Node::new(Role::ProgressIndicator);
                node.set_numeric_value(50.0);
                node
            },
            holds: |info| {
                info.range().is_some_and(|range| {
                    (range.min, range.max, range.current)
                        == (f64::NEG_INFINITY, f64::INFINITY, 50.0)
                })
            },
        },
        InfoRow {
            name: "configureTappable: a button with the click action is clickable",
            node: || {
                let mut node = Node::new(Role::Button);
                node.add_action(Action::Click);
                node
            },
            holds: |info| info.has_click_action(),
        },
        InfoRow {
            // AccessKit #807, as itAddsClickActionToSliderNodeInfo differs: no click on a slider.
            name: "configureTappable: a slider has no click action, so it is not clickable",
            node: || {
                let mut node = Node::new(Role::Slider);
                node.add_action(Action::Focus);
                node.add_action(Action::Increment);
                node
            },
            holds: |info| !info.has_click_action(),
        },
        InfoRow {
            name: "itSetsHeadingWhenHeadingLevelIsPositive",
            node: || {
                let mut node = Node::new(Role::Heading);
                // Flutter's headingLevel 2: AccessKit counts from 0 (docs/a11y-core.md, one level rule).
                node.set_level(1);
                node.set_label("Level 2 heading");
                node
            },
            holds: |info| info.is_heading(),
        },
        InfoRow {
            name: "itSetsHeadingWhenHeadingLevelIsPositive: an h1, AccessKit's level 0, is a heading",
            node: || {
                let mut node = Node::new(Role::Heading);
                node.set_level(0);
                node.set_label("Level 1 heading");
                node
            },
            holds: |info| info.is_heading(),
        },
        InfoRow {
            name: "itSetsHeadingWhenHeadingLevelIsPositive: other nodes are not headings",
            node: || Node::new(Role::Label),
            holds: |info| !info.is_heading(),
        },
        InfoRow {
            name: "itSetsIdentifierCorrectly",
            node: || {
                let mut node = Node::new(Role::Button);
                node.set_author_id("identifier");
                node
            },
            holds: |info| info.view_id_resource_name() == "identifier",
        },
        InfoRow {
            name: "itSetsIdentifierCorrectly: a node without one has an empty resource id",
            node: || Node::new(Role::Button),
            holds: |info| info.view_id_resource_name().is_empty(),
        },
        InfoRow {
            name: "itDescribesTextFieldsWithTextAndHint",
            node: || {
                let mut node = Node::new(Role::TextInput);
                node.set_value("Hello, World");
                node.set_label("some label");
                node.set_placeholder("some hint");
                node
            },
            holds: |info| {
                info.text().as_deref() == Some("Hello, World")
                    && info.hint().as_deref() == Some("some label, some hint")
            },
        },
        InfoRow {
            name: "itDescribesTextFieldsWithTextAndHint: other nodes have no hint",
            node: || {
                let mut node = Node::new(Role::Button);
                node.set_label("OK");
                node
            },
            holds: |info| {
                info.hint().is_none() && info.content_description().as_deref() == Some("OK")
            },
        },
        InfoRow {
            name: "itSetsExpandedStateBasedOnFlagsCorrectly: not expandable",
            node: || Node::new(Role::Button),
            holds: |info| info.expanded_state().is_none(),
        },
        InfoRow {
            name: "itSetsExpandedStateBasedOnFlagsCorrectly: collapsed",
            node: || {
                let mut node = Node::new(Role::Button);
                node.set_expanded(false);
                node
            },
            holds: |info| info.expanded_state() == Some(EXPANDED_STATE_COLLAPSED),
        },
        InfoRow {
            name: "itSetsExpandedStateBasedOnFlagsCorrectly: expanded",
            node: || {
                let mut node = Node::new(Role::Button);
                node.set_expanded(true);
                node
            },
            holds: |info| info.expanded_state() == Some(EXPANDED_STATE_FULL),
        },
    ];
    for row in rows {
        let tree = accesskit_consumer::Tree::new(window(vec![(row.node)()], ROOT), true);
        let node = tree
            .state()
            .node_by_tree_local_id(NodeId(1), TreeId::ROOT)
            .expect("the window has its one child");
        assert!((row.holds)(&NodeWrapper(&node)), "{}", row.name);
    }
}

/// Touch exploration's hit tests.
#[test]
fn hover_hit_tests() {
    // itIgnoresUnfocusableNodeDuringHitTest: under the finger, a route scope (a group with nothing to read) and a
    // label over it; the label is hovered.
    let update = window(
        vec![bounded(Role::Group, [0.0, 0.0, 20.0, 20.0]), {
            let mut label = bounded(Role::Label, [0.0, 0.0, 20.0, 20.0]);
            label.set_value("label");
            label
        }],
        ROOT,
    );
    let mut adapter = active(&update);
    let events = hover(&mut adapter, &update, MOTION_ACTION_HOVER_ENTER, 10.0, 10.0);
    assert_eq!(
        events,
        Some(vec![QueuedEvent::Simple {
            virtual_view_id: 0,
            event_type: EVENT_VIEW_HOVER_ENTER
        }]),
        "itIgnoresUnfocusableNodeDuringHitTest"
    );
    assert_eq!(
        adapter.node_of(0),
        Some((NodeId(2), TreeId::ROOT)),
        "itIgnoresUnfocusableNodeDuringHitTest"
    );

    // itHoverOverOutOfBoundsDoesNotCrash: off every node, nothing is hovered.
    let update = window(vec![bounded(Role::Group, [0.0, 0.0, 20.0, 20.0])], ROOT);
    let mut adapter = active(&update);
    assert_eq!(
        hover(
            &mut adapter,
            &update,
            MOTION_ACTION_HOVER_ENTER,
            -10.0,
            -10.0
        ),
        Some(vec![]),
        "itHoverOverOutOfBoundsDoesNotCrash"
    );

    // itDoesNotCrashWhenHitTestingChildWithUninitializedTransform: a child without bounds (AccessKit has no node
    // without data: GPUI sends every child it names) is passed over, its parent hovered.
    let mut parent = bounded(Role::Group, [0.0, 0.0, 20.0, 20.0]);
    parent.set_label("parent");
    parent.set_children(vec![NodeId(2)]);
    let mut update = window(vec![parent], ROOT);
    update.nodes.push((NodeId(2), Node::new(Role::Label)));
    let mut adapter = active(&update);
    let events = hover(&mut adapter, &update, MOTION_ACTION_HOVER_ENTER, 10.0, 10.0);
    assert!(
        events.is_some(),
        "itDoesNotCrashWhenHitTestingChildWithUninitializedTransform"
    );
    assert_eq!(
        adapter.node_of(0),
        Some((NodeId(1), TreeId::ROOT)),
        "itDoesNotCrashWhenHitTestingChildWithUninitializedTransform"
    );
}

/// Accessibility focus: kept in the adapter, set or cleared before its event goes out (events are queued, raised
/// after the action returns).
#[test]
fn accessibility_focus() {
    let mut text = bounded(Role::Label, [0.0, 0.0, 20.0, 20.0]);
    text.set_value("some text");
    let mut other = bounded(Role::Label, [0.0, 30.0, 20.0, 50.0]);
    other.set_value("other");
    let update = window(vec![text, other], ROOT);
    let mut adapter = active(&update);
    let first = adapter.java_id(NodeId(1), TreeId::ROOT).expect("node 1");
    let second = adapter.java_id(NodeId(2), TreeId::ROOT).expect("node 2");

    let (events, _) = perform(&mut adapter, first, simple(ACTION_ACCESSIBILITY_FOCUS));
    assert_eq!(
        adapter.accessibility_focus(),
        Some(first),
        "itSetsFocusedNodeBeforeSendingEvent"
    );
    assert_eq!(
        events,
        Some(vec![
            QueuedEvent::InvalidateHost,
            QueuedEvent::Simple {
                virtual_view_id: first,
                event_type: EVENT_VIEW_ACCESSIBILITY_FOCUSED
            }
        ]),
        "itSetsFocusedNodeBeforeSendingEvent"
    );

    perform(
        &mut adapter,
        second,
        simple(ACTION_CLEAR_ACCESSIBILITY_FOCUS),
    );
    assert_eq!(
        adapter.accessibility_focus(),
        Some(first),
        "itPerformsClearAccessibilityFocusCorrectly: clearing another node keeps the focus"
    );
    let (events, _) = perform(
        &mut adapter,
        first,
        simple(ACTION_CLEAR_ACCESSIBILITY_FOCUS),
    );
    assert_eq!(
        adapter.accessibility_focus(),
        None,
        "itPerformsClearAccessibilityFocusCorrectly"
    );
    assert_eq!(
        events,
        Some(vec![
            QueuedEvent::InvalidateHost,
            QueuedEvent::Simple {
                virtual_view_id: first,
                event_type: EVENT_VIEW_ACCESSIBILITY_FOCUS_CLEARED
            }
        ]),
        "itClearsFocusedNodeBeforeSendingEvent"
    );
}

/// itCanPerformSetText: ACTION_SET_TEXT sets the field's value through GPUI, predicted in the adapter's tree.
#[test]
fn set_text() {
    let field = |actions: &[Action]| {
        let mut field = bounded(Role::TextInput, [0.0, 0.0, 20.0, 20.0]);
        for action in actions {
            field.add_action(*action);
        }
        window(vec![field], ROOT)
    };
    let update = field(&[Action::Focus, Action::SetValue]);
    let tree = accesskit_consumer::Tree::new(update.clone(), true);
    let node = tree
        .state()
        .node_by_tree_local_id(NodeId(1), TreeId::ROOT)
        .expect("the field");
    assert!(
        NodeWrapper(&node).supports_set_text(),
        "itCanPerformSetText: the node info offers it"
    );

    let mut adapter = active(&update);
    let id = adapter.java_id(NodeId(1), TreeId::ROOT).expect("the field");
    let set = PlatformActionInner::SetText {
        text: "some string".into(),
    };
    let (events, requests) = perform(&mut adapter, id, set);
    assert_eq!(
        requests,
        vec![ActionRequest {
            action: Action::SetValue,
            target_tree: TreeId::ROOT,
            target_node: NodeId(1),
            data: Some(ActionData::Value("some string".into())),
        }],
        "itCanPerformSetText"
    );
    let predicted = events
        .into_iter()
        .flatten()
        .any(|event| matches!(event, QueuedEvent::TextChanged { new, .. } if new == "some string"));
    assert!(
        predicted,
        "itCanPerformSetText: the adapter's tree has the text at once"
    );

    let mut adapter = active(&field(&[Action::Focus]));
    let id = adapter.java_id(NodeId(1), TreeId::ROOT).expect("the field");
    let set = PlatformActionInner::SetText { text: "x".into() };
    assert_eq!(
        perform(&mut adapter, id, set),
        (None, vec![]),
        "itCanPerformSetText: not on a field GPUI cannot set"
    );
}

/// AccessibilityBridge.performAction's ACTION_EXPAND and ACTION_COLLAPSE go to GPUI.
#[test]
fn expand_and_collapse() {
    let mut node = bounded(Role::Button, [0.0, 0.0, 20.0, 20.0]);
    node.set_expanded(false);
    node.add_action(Action::Expand);
    let update = window(vec![node], ROOT);
    for (name, action, expected) in [
        ("performAction ACTION_EXPAND", ACTION_EXPAND, Action::Expand),
        (
            "performAction ACTION_COLLAPSE",
            ACTION_COLLAPSE,
            Action::Collapse,
        ),
    ] {
        let mut adapter = active(&update);
        let id = adapter.java_id(NodeId(1), TreeId::ROOT).expect("node 1");
        let (events, requests) = perform(&mut adapter, id, simple(action));
        assert!(events.is_some(), "{name}");
        let asked: Vec<Action> = requests.iter().map(|request| request.action).collect();
        assert_eq!(asked, vec![expected], "{name}");
    }
}

/// sendFocusAccessibilityEvent: GPUI moving input focus (Flutter's `focus` message) raises `TYPE_VIEW_FOCUSED`.
#[test]
fn send_focus_accessibility_event() {
    let field = || {
        let mut field = bounded(Role::TextInput, [0.0, 0.0, 20.0, 20.0]);
        field.add_action(Action::Focus);
        field
    };
    let mut adapter = active(&window(vec![field()], ROOT));
    let events = adapter.update_if_active(|| window(vec![field()], NodeId(1)));
    let id = adapter.java_id(NodeId(1), TreeId::ROOT);
    let focused = events.is_some_and(|events| {
        events.0.iter().any(|event| {
            *event
                == QueuedEvent::Simple {
                    virtual_view_id: id.unwrap_or(-1),
                    event_type: EVENT_VIEW_FOCUSED,
                }
        })
    });
    assert!(focused, "sendFocusAccessibilityEvent");
}

/// A focused text field of one `TextRun` per line, as parallax-ext's `text_field_a11y` sends it, its caret or
/// selection at `selection` (characters).
fn text_field(lines: &[&str], selection: (usize, usize)) -> TreeUpdate {
    let runs: Vec<NodeId> = (0..lines.len() as u64)
        .map(|line| NodeId(10 + line))
        .collect();
    let mut field = bounded(Role::MultilineTextInput, [0.0, 0.0, 100.0, 50.0]);
    field.add_action(Action::Focus);
    field.add_action(Action::SetTextSelection);
    field.set_children(runs.clone());
    let position = |mut offset: usize| {
        for (line, text) in lines.iter().enumerate() {
            let length = text.chars().count();
            if offset <= length && (offset < length || line == lines.len() - 1) {
                return TextPosition {
                    node: runs[line],
                    character_index: offset,
                };
            }
            offset -= length;
        }
        unreachable!("the selection is inside the text")
    };
    field.set_text_selection(TextSelection {
        anchor: position(selection.0),
        focus: position(selection.1),
    });
    let mut update = window(vec![field], NodeId(1));
    for (id, text) in runs.into_iter().zip(lines) {
        let mut run = Node::new(Role::TextRun);
        run.set_value(*text);
        run.set_character_lengths(text.chars().map(|c| c.len_utf8() as u8).collect::<Vec<_>>());
        update.nodes.push((id, run));
    }
    update
}

fn traverse(granularity: jint, forward: bool) -> PlatformActionInner {
    PlatformActionInner::TraverseText {
        granularity,
        forward,
        extend_selection: false,
    }
}

/// Cursor movement and selection predicted for TalkBack (the adapter sets it in its copy of the tree before GPUI
/// moves it, and raises the change), on GPUI's text runs.
#[test]
fn predicted_text_selection() {
    struct Row {
        name: &'static str,
        lines: &'static [&'static str],
        selection: (usize, usize),
        action: fn() -> PlatformActionInner,
        /// The selection the adapter predicts, `None` when it does not handle the action.
        predicted: Option<(jint, jint)>,
    }
    let rows = [
        Row {
            name: "itCanPredictSetSelection",
            lines: &["some text"],
            selection: (0, 0),
            action: || PlatformActionInner::SetTextSelection {
                anchor: 1,
                focus: 3,
            },
            predicted: Some((1, 3)),
        },
        Row {
            name: "itCanPredictCursorMovementsWithGranularityCharacter: next",
            lines: &["some text"],
            selection: (0, 0),
            action: || traverse(MOVEMENT_GRANULARITY_CHARACTER, true),
            predicted: Some((1, 1)),
        },
        Row {
            name: "itCanPredictCursorMovementsWithGranularityCharacter: previous",
            lines: &["some text"],
            selection: (1, 1),
            action: || traverse(MOVEMENT_GRANULARITY_CHARACTER, false),
            predicted: Some((0, 0)),
        },
        Row {
            // AccessKit moves by Android's text segments: forward, the caret goes to the end of the next line it
            // reads (31); Flutter's prediction stops at the start of the third line (21 in its count).
            name: "itCanPredictCursorMovementsWithGranularityLine: next",
            lines: &["How are you\n", "I am fine\n", "Thank you"],
            selection: (14, 14),
            action: || traverse(MOVEMENT_GRANULARITY_LINE, true),
            predicted: Some((31, 31)),
        },
        Row {
            // Backward, AccessKit reads the line before the caret's and puts the caret at its start (0); Flutter's
            // prediction lands on the newline that ends the first line (11).
            name: "itCanPredictCursorMovementsWithGranularityLine: previous",
            lines: &["How are you\n", "I am fine\n", "Thank you"],
            selection: (21, 21),
            action: || traverse(MOVEMENT_GRANULARITY_LINE, false),
            predicted: Some((0, 0)),
        },
        Row {
            name: "itDoesNotFireSelectionEventWhenPredictCursorMovementsDoesNotChangeSelection",
            lines: &["some text"],
            selection: (0, 0),
            action: || traverse(MOVEMENT_GRANULARITY_CHARACTER, false),
            predicted: None,
        },
    ];
    for row in rows {
        let update = text_field(row.lines, row.selection);
        let mut adapter = active(&update);
        let id = adapter.java_id(NodeId(1), TreeId::ROOT).expect("the field");
        let (events, _) = perform(&mut adapter, id, (row.action)());
        let selection = events.into_iter().flatten().find_map(|event| match event {
            QueuedEvent::TextSelectionChanged { start, end, .. } => Some((start, end)),
            _ => None,
        });
        assert_eq!(selection, row.predicted, "{}", row.name);
    }
}

/// itAlsoFireSelectionEventWhenPredictCursorMovements: the predicted move raises the selection change with the
/// field's text.
#[test]
fn predicted_selection_event() {
    let update = text_field(&["some text"], (0, 0));
    let mut adapter = active(&update);
    let id = adapter.java_id(NodeId(1), TreeId::ROOT).expect("the field");
    let (events, requests) = perform(
        &mut adapter,
        id,
        traverse(MOVEMENT_GRANULARITY_CHARACTER, true),
    );
    let changed = events
        .into_iter()
        .flatten()
        .find(|event| matches!(event, QueuedEvent::TextSelectionChanged { .. }));
    assert_eq!(
        changed,
        Some(QueuedEvent::TextSelectionChanged {
            virtual_view_id: id,
            text: "some text".into(),
            start: 1,
            end: 1
        }),
        "itAlsoFireSelectionEventWhenPredictCursorMovements"
    );
    assert!(
        requests
            .iter()
            .any(|request| request.action == Action::SetTextSelection),
        "itAlsoFireSelectionEventWhenPredictCursorMovements: GPUI is asked to move the caret"
    );
}

const PLACEHOLDER: NodeId = NodeId(1);
/// Java's handle of the stitched View.
const VIEW: i32 = 7;

/// A window with one native view's placeholder (id 1, the top half), grafted at `graft` if given.
fn with_native_view(graft: Option<TreeId>) -> TreeUpdate {
    let mut placeholder = bounded(Role::Group, [0.0, 0.0, 100.0, 50.0]);
    placeholder.add_action(Action::Focus);
    if let Some(graft) = graft {
        placeholder.set_tree_id(graft);
    }
    let mut button = bounded(Role::Button, [0.0, 60.0, 100.0, 80.0]);
    button.set_label("OK");
    window(vec![placeholder, button], ROOT)
}

/// A scroll view with `count` rows in its set (GPUI's `aria_size_of_set`), each with its position.
fn list(count: usize, sideways: bool) -> TreeUpdate {
    let mut container = Node::new(Role::ScrollView);
    let actions = if sideways {
        [Action::ScrollLeft, Action::ScrollRight]
    } else {
        [Action::ScrollUp, Action::ScrollDown]
    };
    for action in actions {
        container.add_action(action);
    }
    container.set_size_of_set(count);
    let rows: Vec<NodeId> = (0..count as u64).map(|row| NodeId(10 + row)).collect();
    container.set_children(rows.clone());
    let mut update = window(vec![container], ROOT);
    for (position, id) in rows.into_iter().enumerate() {
        let mut row = Node::new(Role::ListItem);
        row.set_label(format!("Test {}", position + 1));
        row.set_position_in_set(position);
        update.nodes.push((id, row));
    }
    update
}

/// Collection info on lists and their rows: (name, list, node, expected collection, expected item).
#[test]
fn collections() {
    let rows = [
        (
            "itAddsCollectionInfoAPI32/33: one row is no collection",
            list(1, false),
            NodeId(1),
            None,
            None,
        ),
        (
            "itAddsCollectionInfoAPI32/33: two rows",
            list(2, false),
            NodeId(1),
            Some(Collection {
                rows: 2,
                columns: 1,
            }),
            None,
        ),
        (
            "itAddsCollectionInfoAPI32/33: sideways, one row of columns",
            list(2, true),
            NodeId(1),
            Some(Collection {
                rows: 1,
                columns: 2,
            }),
            None,
        ),
        (
            "itAddsCollectionItemInfoAPI32/33: the first row",
            list(2, false),
            NodeId(10),
            None,
            Some(CollectionItem { row: 0, column: 0 }),
        ),
        (
            "itAddsCollectionItemInfoAPI32/33: the second row",
            list(2, false),
            NodeId(11),
            None,
            Some(CollectionItem { row: 1, column: 0 }),
        ),
        (
            "itAddsCollectionItemInfoAPI32/33: a sideways list's second column",
            list(2, true),
            NodeId(11),
            None,
            Some(CollectionItem { row: 0, column: 1 }),
        ),
        (
            "itAddsCollectionItemInfoAPI32/33: a one-row list's row",
            list(1, false),
            NodeId(10),
            None,
            None,
        ),
    ];
    for (name, update, id, collection, item) in rows {
        let tree = accesskit_consumer::Tree::new(update, true);
        let node = tree
            .state()
            .node_by_tree_local_id(id, TreeId::ROOT)
            .expect("in the list");
        let info = NodeWrapper(&node);
        assert_eq!(
            (info.collection(), info.collection_item()),
            (collection, item),
            "{name}"
        );
    }
}

/// Native views stitched in (Flutter's hybrid composition rows) and grafted.
#[test]
fn native_views() {
    // itProducesPlatformViewNodeForHybridComposition: the placeholder stands for the View (its parent's node info
    // adds the View in its place: addChild(View), JNI).
    let stitched = Stitched(vec![(PLACEHOLDER, VIEW)]);
    let tree = accesskit_consumer::Tree::new(with_native_view(None), true);
    let state = tree.state();
    let node = |id| {
        state
            .node_by_tree_local_id(id, TreeId::ROOT)
            .expect("in the window")
    };
    assert_eq!(
        stitched.view_at(&node(PLACEHOLDER)),
        Some(VIEW),
        "itProducesPlatformViewNodeForHybridComposition"
    );
    assert_eq!(
        stitched.view_at(&node(NodeId(2))),
        None,
        "itProducesPlatformViewNodeForHybridComposition: other nodes"
    );
    // itDoesNotCrashWhenEmbeddedViewIsNull: a view without a View (a SurfaceControl) is not stitched: its
    // placeholder stays a virtual node. NativeViews leaves such views out of `Stitched`.
    assert_eq!(
        Stitched::default().view_at(&node(PLACEHOLDER)),
        None,
        "itDoesNotCrashWhenEmbeddedViewIsNull"
    );

    // Importance: (name, before, after, changes).
    let none = Stitched::default();
    let rows = [
        (
            "itMakesPlatformViewImportantForAccessibility",
            none.clone(),
            stitched.clone(),
            vec![(VIEW, Importance::Auto)],
        ),
        (
            // Hiding it with its descendants also clears an accessibility focus inside it (Android's
            // View.setImportantForAccessibility), which Flutter's bridge does by hand.
            "itMakesPlatformViewNoImportantForAccessibility, itUnfocusesPlatformViewWhenPlatformViewGoesAway",
            stitched.clone(),
            none.clone(),
            vec![(VIEW, Importance::NoHideDescendants)],
        ),
        (
            "an unchanged frame changes nothing",
            stitched.clone(),
            stitched.clone(),
            vec![],
        ),
        (
            "a placeholder that moves to a new node keeps its View important",
            stitched.clone(),
            Stitched(vec![(NodeId(9), VIEW)]),
            vec![],
        ),
    ];
    for (name, before, after, changes) in rows {
        assert_eq!(before.importance_changes(&after), changes, "{name}");
    }

    // Hovers: a stitched View under the finger gets the hover itself (GPUI's view is the overlay above it).
    let update = with_native_view(None);
    let mut adapter = active(&update);
    let is_native_view: IsNativeView = &|node| stitched.view_at(node).is_some();
    let hover = |adapter: &mut Adapter, action, y, is_native_view| {
        adapter.on_hover_event(
            &mut Activation(update.clone()),
            action,
            50.0,
            y,
            is_native_view,
        )
    };
    let entered = hover(
        &mut adapter,
        MOTION_ACTION_HOVER_ENTER,
        70.0,
        is_native_view,
    );
    let left = adapter
        .java_id(NodeId(2), TreeId::ROOT)
        .expect("the button");
    assert_eq!(
        entered,
        Some(Hover::Taken(QueuedEvents(vec![QueuedEvent::Simple {
            virtual_view_id: left,
            event_type: EVENT_VIEW_HOVER_ENTER,
        }]))),
        "itIgnoresPlatformViewsDuringHoverIfRequested: GPUI's own nodes are hovered"
    );
    assert_eq!(
        hover(&mut adapter, MOTION_ACTION_HOVER_MOVE, 25.0, is_native_view),
        Some(Hover::NativeView(QueuedEvents(vec![QueuedEvent::Simple {
            virtual_view_id: left,
            event_type: EVENT_VIEW_HOVER_EXIT,
        }]))),
        "itIgnoresPlatformViewsDuringHoverIfRequested: the View gets it, the node left gets its hover exit"
    );
    assert_eq!(
        hover(&mut adapter, MOTION_ACTION_HOVER_MOVE, 25.0, is_native_view),
        Some(Hover::NativeView(QueuedEvents(vec![]))),
        "itIgnoresPlatformViewsDuringHoverIfRequested: moving inside the View"
    );
    assert!(
        matches!(
            hover(&mut adapter, MOTION_ACTION_HOVER_MOVE, 25.0, NO_NATIVE_VIEWS),
            Some(Hover::Taken(events)) if !events.0.is_empty()
        ),
        "itFindsPlatformViewsDuringHoverByDefault: a placeholder without a View is hovered"
    );
}

/// A native view's grafted tree (`NativeView::set_accessibility_tree`) reaches TalkBack through the adapter: its
/// nodes are hovered and focused like GPUI's, and their actions go back to GPUI for the view's handler.
#[test]
fn grafted_tree() {
    let graft = TreeId(Uuid::from_u64_pair(1, 2));
    let update = with_native_view(Some(graft));
    let mut adapter = active(&update);
    let mut page = bounded(Role::Document, [0.0, 0.0, 100.0, 50.0]);
    page.set_children(vec![NodeId(1), NodeId(2)]);
    let mut heading = bounded(Role::Heading, [0.0, 0.0, 100.0, 20.0]);
    heading.set_label("Welcome");
    let mut button = bounded(Role::Button, [0.0, 25.0, 100.0, 45.0]);
    button.set_label("Sign in");
    button.add_action(Action::Click);
    button.add_action(Action::Focus);
    let events = adapter.update_if_active(|| TreeUpdate {
        nodes: vec![(ROOT, page), (NodeId(1), heading), (NodeId(2), button)],
        tree: Some(TreeInfo::new(ROOT)),
        tree_id: graft,
        focus: ROOT,
    });
    assert!(events.is_some(), "the graft changes the window's content");

    let hovered = hover(&mut adapter, &update, MOTION_ACTION_HOVER_ENTER, 50.0, 35.0);
    assert!(
        hovered.is_some_and(|events| !events.is_empty()),
        "the grafted button is hovered"
    );
    let id = adapter
        .java_id(NodeId(2), graft)
        .expect("the grafted button");
    let (events, requests) = perform(&mut adapter, id, simple(ACTION_CLICK));
    assert!(events.is_some(), "a click on the grafted button is handled");
    assert_eq!(
        requests,
        vec![ActionRequest {
            action: Action::Click,
            target_tree: graft,
            target_node: NodeId(2),
            data: None::<ActionData>,
        }],
        "the click goes to GPUI for the view's handler, in the graft's tree"
    );
}
