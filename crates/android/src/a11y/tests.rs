//! The ported adapter, driven on the host by GPUI-style `TreeUpdate`s: what each update, action and hover queues for
//! Java, and what each action asks GPUI to do. JNI (node infos, raising events) is checked on the emulator
//! (scripts/android-a11y-dump.sh). Each table names its rows; extend a table with a row per new case.

use accesskit::{
    Action, ActionData, ActionRequest, Live, Node, NodeId, Orientation, Rect, Role, ScrollUnit,
    TreeId, TreeInfo, TreeUpdate,
};
use jni::sys::jint;

use super::{
    Adapter, Hover,
    action::PlatformActionInner,
    event::{QueuedEvent, QueuedEvents, ScrollDimension, TextChange, text_change},
    support::*,
    util::*,
};

const ROOT: NodeId = NodeId(0);
const BUTTON: NodeId = NodeId(1);
const FIELD: NodeId = NodeId(2);
const SLIDER: NodeId = NodeId(3);
const LIST: NodeId = NodeId(4);
/// Added by rows, not in the base tree.
const STATUS: NodeId = NodeId(5);

/// The base tree, as GPUI sends a frame: a window with a button, a text field, a slider and a vertical scroll view,
/// stacked top to bottom in a 100 × 100 window. `change` edits the nodes before they go out.
fn tree(change: impl FnOnce(&mut Vec<(NodeId, Node)>), focus: NodeId) -> TreeUpdate {
    let bounds = |y0, y1| Rect::new(0.0, y0, 100.0, y1);
    let mut root = Node::new(Role::Window);
    root.set_children(vec![BUTTON, FIELD, SLIDER, LIST]);
    root.set_bounds(bounds(0.0, 100.0));
    let mut button = Node::new(Role::Button);
    button.set_label("OK");
    button.set_bounds(bounds(0.0, 20.0));
    button.add_action(Action::Click);
    button.add_action(Action::Focus);
    button.add_action(Action::CustomAction);
    button.push_custom_action(accesskit::CustomAction {
        id: 1,
        description: "Delete".into(),
    });
    let mut field = Node::new(Role::TextInput);
    field.set_label("Name");
    field.set_value("ab");
    field.set_bounds(bounds(30.0, 50.0));
    field.add_action(Action::Focus);
    let mut slider = Node::new(Role::Slider);
    slider.set_label("Volume");
    slider.set_numeric_value(5.0);
    slider.set_min_numeric_value(0.0);
    slider.set_max_numeric_value(10.0);
    slider.set_numeric_value_step(1.0);
    slider.set_bounds(bounds(60.0, 80.0));
    slider.add_action(Action::Focus);
    slider.add_action(Action::Increment);
    slider.add_action(Action::Decrement);
    slider.add_action(Action::SetValue);
    let mut list = Node::new(Role::ScrollView);
    list.set_orientation(Orientation::Vertical);
    list.set_scroll_y(0.0);
    list.set_scroll_y_min(0.0);
    list.set_scroll_y_max(100.0);
    list.set_bounds(bounds(85.0, 100.0));
    list.add_action(Action::ScrollDown);
    list.add_action(Action::ScrollUp);
    let mut nodes = vec![
        (ROOT, root),
        (BUTTON, button),
        (FIELD, field),
        (SLIDER, slider),
        (LIST, list),
    ];
    change(&mut nodes);
    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(ROOT)),
        tree_id: TreeId::ROOT,
        focus,
    }
}

fn node(nodes: &mut [(NodeId, Node)], id: NodeId) -> &mut Node {
    let (_, node) = nodes
        .iter_mut()
        .find(|(node_id, _)| *node_id == id)
        .expect("the base tree has every id the tests name");
    node
}

/// An adapter TalkBack has started reading: touch exploration over the button activated it (its tree is the base
/// one) and gave the button Java id 0. Every Java id after that is handed out in the order the adapter meets nodes.
fn active_adapter() -> Adapter {
    let mut adapter = Adapter::default();
    let events = adapter.on_hover_event(
        &mut Activation(tree(|_| {}, ROOT)),
        MOTION_ACTION_HOVER_ENTER,
        10.0,
        10.0,
        NO_NATIVE_VIEWS,
    );
    assert_eq!(
        events,
        Some(Hover::Taken(QueuedEvents(vec![QueuedEvent::Simple {
            virtual_view_id: 0,
            event_type: EVENT_VIEW_HOVER_ENTER
        }]))),
        "touch exploration activates the adapter"
    );
    adapter
}

fn simple(virtual_view_id: jint, event_type: jint) -> QueuedEvent {
    QueuedEvent::Simple {
        virtual_view_id,
        event_type,
    }
}

const CONTENT_CHANGED: QueuedEvent = QueuedEvent::WindowContentChanged {
    virtual_view_id: HOST_VIEW_ID,
};

#[test]
fn no_events_before_a_service_reads_the_tree() {
    let mut adapter = Adapter::default();
    assert!(adapter.update_if_active(|| tree(|_| {}, ROOT)).is_none());
}

#[test]
fn tree_updates_queue_events() {
    type Change = fn(&mut Vec<(NodeId, Node)>);
    // (name, edit to the base tree, focus, events queued). Java ids: the button is 0 (`active_adapter`), the next
    // node an event names is 1.
    let rows: Vec<(&str, Change, NodeId, Vec<QueuedEvent>)> = vec![
        ("nothing changed", |_| {}, ROOT, vec![]),
        (
            "label changed",
            |nodes| node(nodes, BUTTON).set_label("Cancel"),
            ROOT,
            vec![CONTENT_CHANGED],
        ),
        (
            "focus moved to the field",
            |_| {},
            FIELD,
            vec![CONTENT_CHANGED, simple(1, EVENT_VIEW_FOCUSED)],
        ),
        (
            "field value typed",
            |nodes| node(nodes, FIELD).set_value("abc"),
            ROOT,
            vec![
                CONTENT_CHANGED,
                QueuedEvent::TextChanged {
                    virtual_view_id: 1,
                    old: "ab".into(),
                    new: "abc".into(),
                },
            ],
        ),
        (
            "slider value changed",
            |nodes| node(nodes, SLIDER).set_numeric_value(7.0),
            ROOT,
            vec![
                CONTENT_CHANGED,
                QueuedEvent::RangeValueChanged {
                    virtual_view_id: 1,
                    event_type: EVENT_VIEW_SCROLLED,
                    range: Range {
                        current: 7.0,
                        min: 0.0,
                        max: 10.0,
                        step: Some(1.0),
                    },
                },
            ],
        ),
        (
            "list scrolled",
            |nodes| node(nodes, LIST).set_scroll_y(40.0),
            ROOT,
            vec![
                CONTENT_CHANGED,
                QueuedEvent::Scrolled {
                    virtual_view_id: 1,
                    x: None,
                    y: Some(ScrollDimension {
                        current: 40,
                        delta: 40,
                        max: Some(100),
                    }),
                },
            ],
        ),
        (
            "node removed",
            |nodes| {
                node(nodes, ROOT).set_children(vec![BUTTON, FIELD, SLIDER]);
                // AccessKit's rule for removing a child: the removed node is not sent.
                nodes.retain(|(id, _)| *id != LIST);
            },
            ROOT,
            vec![CONTENT_CHANGED],
        ),
        (
            "AccessKit #795: live region text changed",
            |nodes| {
                let button = node(nodes, BUTTON);
                button.set_live(Live::Polite);
                button.set_label("Saved");
            },
            ROOT,
            vec![
                CONTENT_CHANGED,
                QueuedEvent::WindowContentChanged { virtual_view_id: 0 },
            ],
        ),
        (
            "AccessKit #795: node turned into a live region",
            |nodes| node(nodes, BUTTON).set_live(Live::Assertive),
            ROOT,
            vec![
                CONTENT_CHANGED,
                QueuedEvent::WindowContentChanged { virtual_view_id: 0 },
            ],
        ),
        (
            "AccessKit #795: live region added",
            |nodes| {
                node(nodes, ROOT).set_children(vec![BUTTON, FIELD, SLIDER, LIST, STATUS]);
                let mut status = Node::new(Role::Label);
                status.set_live(Live::Polite);
                status.set_value("Saved");
                status.set_bounds(Rect::new(0.0, 20.0, 100.0, 30.0));
                nodes.push((STATUS, status));
            },
            ROOT,
            vec![
                CONTENT_CHANGED,
                QueuedEvent::WindowContentChanged { virtual_view_id: 1 },
            ],
        ),
        (
            "live region without text stays quiet",
            |nodes| {
                let button = node(nodes, BUTTON);
                button.set_live(Live::Polite);
                button.clear_label();
            },
            ROOT,
            vec![CONTENT_CHANGED],
        ),
    ];
    for (name, change, focus, expected) in rows {
        let mut adapter = active_adapter();
        let events = adapter.update_if_active(|| tree(change, focus));
        // AccessKit #798: an update that queues nothing returns no events at all.
        assert_eq!(
            events.map(|events| events.0),
            (!expected.is_empty()).then_some(expected),
            "{name}"
        );
    }
}

/// An action TalkBack performs on a node by its Java id, with what GPUI is asked and what Java is told.
struct ActionRow {
    name: &'static str,
    /// The node, by AccessKit id; the row gives it the next Java id by hovering it first.
    target: NodeId,
    action: PlatformActionInner,
    requests: Vec<(Action, Option<ActionData>)>,
    /// `None`: not handled (Java's `performAction` returns false).
    events: Option<Vec<QueuedEvent>>,
}

#[test]
fn actions_reach_gpui() {
    let simple_action = |action| PlatformActionInner::Simple { action };
    let rows = [
        ActionRow {
            name: "click a button",
            target: BUTTON,
            action: simple_action(ACTION_CLICK),
            requests: vec![(Action::Click, None)],
            events: Some(vec![simple(0, EVENT_VIEW_CLICKED)]),
        },
        ActionRow {
            name: "click a focusable field focuses it",
            target: FIELD,
            action: simple_action(ACTION_CLICK),
            requests: vec![(Action::Focus, None)],
            events: Some(vec![simple(1, EVENT_VIEW_CLICKED)]),
        },
        ActionRow {
            name: "focus",
            target: FIELD,
            action: simple_action(ACTION_FOCUS),
            requests: vec![(Action::Focus, None)],
            events: Some(vec![]),
        },
        ActionRow {
            name: "scroll a vertical list forward",
            target: LIST,
            action: simple_action(ACTION_SCROLL_FORWARD),
            requests: vec![(
                Action::ScrollDown,
                Some(ActionData::ScrollUnit(ScrollUnit::Page)),
            )],
            events: Some(vec![]),
        },
        ActionRow {
            name: "scroll a vertical list backward",
            target: LIST,
            action: simple_action(ACTION_SCROLL_BACKWARD),
            requests: vec![(
                Action::ScrollUp,
                Some(ActionData::ScrollUnit(ScrollUnit::Page)),
            )],
            events: Some(vec![]),
        },
        ActionRow {
            name: "accessibility focus stays in the adapter",
            target: FIELD,
            action: simple_action(ACTION_ACCESSIBILITY_FOCUS),
            requests: vec![],
            events: Some(vec![
                QueuedEvent::InvalidateHost,
                simple(1, EVENT_VIEW_ACCESSIBILITY_FOCUSED),
            ]),
        },
        ActionRow {
            name: "clear accessibility focus",
            target: FIELD,
            action: simple_action(ACTION_CLEAR_ACCESSIBILITY_FOCUS),
            requests: vec![],
            events: Some(vec![
                QueuedEvent::InvalidateHost,
                simple(1, EVENT_VIEW_ACCESSIBILITY_FOCUS_CLEARED),
            ]),
        },
        ActionRow {
            name: "AccessKit #807: scrolling a slider forward increments it",
            target: SLIDER,
            action: simple_action(ACTION_SCROLL_FORWARD),
            requests: vec![(Action::Increment, None)],
            events: Some(vec![]),
        },
        ActionRow {
            name: "AccessKit #807: scrolling a slider backward decrements it",
            target: SLIDER,
            action: simple_action(ACTION_SCROLL_BACKWARD),
            requests: vec![(Action::Decrement, None)],
            events: Some(vec![]),
        },
        ActionRow {
            name: "AccessKit #807: set progress sets the slider's value",
            target: SLIDER,
            action: PlatformActionInner::SetProgress { value: 3.0 },
            requests: vec![(Action::SetValue, Some(ActionData::NumericValue(3.0)))],
            events: Some(vec![]),
        },
        ActionRow {
            name: "AccessKit #807: set progress on a node without a value is not handled",
            target: LIST,
            action: PlatformActionInner::SetProgress { value: 3.0 },
            requests: vec![],
            events: None,
        },
        ActionRow {
            name: "a custom action's Android id asks GPUI for it",
            target: BUTTON,
            action: simple_action(FIRST_RESOURCE_ID + 1),
            requests: vec![(Action::CustomAction, Some(ActionData::CustomAction(1)))],
            events: Some(vec![]),
        },
        ActionRow {
            name: "a custom action the node lacks is not handled",
            target: BUTTON,
            action: simple_action(FIRST_RESOURCE_ID + 2),
            requests: vec![],
            events: None,
        },
        ActionRow {
            name: "another node's custom action is not handled",
            target: FIELD,
            action: simple_action(FIRST_RESOURCE_ID + 1),
            requests: vec![],
            events: None,
        },
        ActionRow {
            name: "unknown action is not handled",
            target: BUTTON,
            action: simple_action(1 << 30),
            requests: vec![],
            events: None,
        },
        ActionRow {
            name: "selection on a node without text ranges is not handled",
            target: FIELD,
            action: PlatformActionInner::SetTextSelection {
                anchor: 0,
                focus: 1,
            },
            requests: vec![],
            events: None,
        },
    ];
    for row in rows {
        let mut adapter = active_adapter();
        let y = match row.target {
            BUTTON => 10.0,
            FIELD => 40.0,
            SLIDER => 70.0,
            _ => 90.0,
        };
        // Hovering the target hands it its Java id (the button already has 0).
        let hovered = adapter.on_hover_event(
            &mut Activation(tree(|_| {}, ROOT)),
            MOTION_ACTION_HOVER_MOVE,
            10.0,
            y,
            NO_NATIVE_VIEWS,
        );
        let java_id = if row.target == BUTTON { 0 } else { 1 };
        assert!(hovered.is_some(), "{}: hover", row.name);
        let (events, requests) = perform(&mut adapter, java_id, row.action);
        assert_eq!(events, row.events, "{}", row.name);
        let expected: Vec<ActionRequest> = row
            .requests
            .into_iter()
            .map(|(action, data)| ActionRequest {
                action,
                target_tree: TreeId::ROOT,
                target_node: row.target,
                data,
            })
            .collect();
        assert_eq!(requests, expected, "{}", row.name);
    }
}

#[test]
fn hover_follows_touch_exploration() {
    let mut adapter = active_adapter();
    let mut activation = Activation(tree(|_| {}, ROOT));
    // (name, motion action, y, events). The button (y 10) is Java id 0; the field (y 40) gets 1.
    let rows = [
        (
            "move within the button",
            MOTION_ACTION_HOVER_MOVE,
            15.0,
            vec![],
        ),
        (
            "move onto the field",
            MOTION_ACTION_HOVER_MOVE,
            40.0,
            vec![
                simple(1, EVENT_VIEW_HOVER_ENTER),
                simple(0, EVENT_VIEW_HOVER_EXIT),
            ],
        ),
        (
            "leave the view",
            MOTION_ACTION_HOVER_EXIT,
            40.0,
            vec![simple(1, EVENT_VIEW_HOVER_EXIT)],
        ),
        ("leave again", MOTION_ACTION_HOVER_EXIT, 40.0, vec![]),
    ];
    for (name, action, y, expected) in rows {
        let events = adapter.on_hover_event(&mut activation, action, 10.0, y, NO_NATIVE_VIEWS);
        assert_eq!(events, Some(Hover::Taken(QueuedEvents(expected))), "{name}");
    }
    assert!(
        adapter
            .on_hover_event(&mut activation, 0, 0.0, 0.0, NO_NATIVE_VIEWS)
            .is_none(),
        "a non-hover motion action is not handled"
    );
}

/// AccessKit #841: GPUI masks a password's value before the adapter sees it (patch 0081), and the adapter never
/// unmasks one: it reads the masked value as is, and its SET_TEXT prediction masks the text TalkBack or voice access
/// typed. Only GPUI's request carries the real text.
#[test]
fn password_is_never_exposed() {
    let masked = "\u{2022}".repeat(3);
    let update = tree(
        |nodes| {
            let field = node(nodes, FIELD);
            field.set_role(Role::PasswordInput);
            field.set_value(masked.as_str());
            field.add_action(Action::SetValue);
        },
        FIELD,
    );
    let mut adapter = Adapter::default();
    let hovered = adapter.on_hover_event(
        &mut Activation(update),
        MOTION_ACTION_HOVER_ENTER,
        10.0,
        40.0,
        NO_NATIVE_VIEWS,
    );
    assert!(
        hovered.is_some(),
        "touch exploration over the field activates the adapter"
    );
    let field = adapter.java_id(FIELD, TreeId::ROOT).expect("the field");
    let set = PlatformActionInner::SetText {
        text: "hunter2".into(),
    };
    let (events, requests) = perform(&mut adapter, field, set);
    assert_eq!(
        requests,
        vec![ActionRequest {
            action: Action::SetValue,
            target_tree: TreeId::ROOT,
            target_node: FIELD,
            data: Some(ActionData::Value("hunter2".into())),
        }],
        "GPUI gets the real text"
    );
    assert_eq!(
        events,
        Some(vec![
            CONTENT_CHANGED,
            QueuedEvent::TextChanged {
                virtual_view_id: field,
                old: masked,
                new: "\u{2022}".repeat(7),
            }
        ]),
        "the prediction is masked"
    );
}

/// A native view's grafted password reaches the adapter masked: GPUI masks every grafted tree (patch 0076 runs
/// patch 0081's rule on it), so the adapter, which keeps no masker of its own, holds only the mask. Drives GPUI's test
/// platform end to end: the graft, TalkBack's activation, then every tree update GPUI sent, in order.
#[gpui::test]
fn a_grafted_password_reaches_the_adapter_masked(cx: &mut gpui::TestAppContext) {
    struct Host(gpui::NativeView);
    impl gpui::Render for Host {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            use gpui::{ParentElement as _, Styled as _};
            gpui::div()
                .w(gpui::px(100.))
                .h(gpui::px(100.))
                .child(self.0.clone())
        }
    }
    let (host, ref mut cx) = cx.add_window_view(|window, cx| {
        // SAFETY: The test platform never reads the view it is given.
        Host(
            unsafe { gpui::NativeView::new(std::ptr::NonNull::dangling(), window, cx) }
                .expect("the test platform attaches native views"),
        )
    });
    cx.update(|_, cx| {
        let mut page = Node::new(Role::Document);
        page.set_children(vec![FIELD]);
        let mut field = Node::new(Role::PasswordInput);
        field.set_value("hunter2");
        field.add_action(Action::SetValue);
        let graft = TreeUpdate {
            nodes: vec![(ROOT, page), (FIELD, field)],
            tree: Some(TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            focus: ROOT,
        };
        host.read(cx)
            .0
            .clone()
            .set_accessibility_tree(Some(graft), cx)
            .expect("a whole tree");
    });
    cx.simulate_a11y_activation();
    let mut updates = cx.a11y_tree_updates().into_iter();
    let answer = updates.next().expect("the activation's answer");
    let mut adapter = Adapter::default();
    adapter.on_hover_event(
        &mut Activation(answer),
        MOTION_ACTION_HOVER_ENTER,
        -1.0,
        -1.0,
        NO_NATIVE_VIEWS,
    );
    let mut graft = None;
    for update in updates {
        if update.tree_id != TreeId::ROOT {
            graft = Some(update.tree_id);
        }
        adapter.update_if_active(|| update);
    }
    let graft = graft.expect("GPUI sent the grafted tree");
    let field = adapter.java_id(FIELD, graft).expect("the grafted field");
    let set = PlatformActionInner::SetText { text: "x".into() };
    let (events, _) = perform(&mut adapter, field, set);
    assert!(
        events.is_some_and(|events| events.iter().any(|event| matches!(
            event,
            QueuedEvent::TextChanged { old, .. } if *old == "\u{2022}".repeat(7)
        ))),
        "the adapter holds the grafted password as its mask"
    );
}

/// AccessKit #806: a slider whose values and step are all whole numbers is an integer `RangeInfo`, any other a float
/// one; range events carry the value as a percentage.
#[test]
fn range_info_follows_the_values() {
    let range = |current, min, max, step| Range {
        current,
        min,
        max,
        step,
    };
    // (name, range, RangeInfo type, current item index of 100).
    let rows = [
        (
            "whole values and step",
            range(7.0, 0.0, 10.0, Some(1.0)),
            RANGE_TYPE_INT,
            70,
        ),
        (
            "whole values, no step",
            range(3.0, 0.0, 4.0, None),
            RANGE_TYPE_INT,
            75,
        ),
        (
            "fractional value",
            range(0.5, 0.0, 1.0, None),
            RANGE_TYPE_FLOAT,
            50,
        ),
        (
            "fractional step",
            range(1.0, 0.0, 2.0, Some(0.5)),
            RANGE_TYPE_FLOAT,
            50,
        ),
        (
            "value outside the range",
            range(12.0, 0.0, 10.0, None),
            RANGE_TYPE_INT,
            0,
        ),
        ("empty range", range(1.0, 1.0, 1.0, None), RANGE_TYPE_INT, 0),
    ];
    for (name, range, range_type, item_index) in rows {
        assert_eq!(range.range_type(), range_type, "{name}: type");
        assert_eq!(range.current_item_index(), item_index, "{name}: item index");
    }
}

#[test]
fn text_change_ranges() {
    let utf16 = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
    let change = |from_index, removed_count, added_count| {
        Some(TextChange {
            from_index,
            removed_count,
            added_count,
        })
    };
    // (name, old, new, change). The arithmetic is Flutter's AccessibilityBridge.createTextChangedEvent.
    let rows = [
        ("unchanged", "abc", "abc", None),
        ("append", "ab", "abc", change(2, 0, 1)),
        ("delete last", "abc", "ab", change(2, 1, 0)),
        ("replace middle", "abc", "aXc", change(1, 1, 1)),
        ("insert in a run", "aa", "aaa", change(2, 0, 1)),
        (
            "AccessKit #813: typing into an empty field",
            "",
            "a",
            change(0, 0, 1),
        ),
        ("clearing a field", "ab", "", change(0, 2, 0)),
        (
            "emoji (two UTF-16 units)",
            "a",
            "a\u{1f44d}",
            change(1, 0, 2),
        ),
    ];
    for (name, old, new, expected) in rows {
        assert_eq!(text_change(&utf16(old), &utf16(new)), expected, "{name}");
    }
}

/// The window's accessibility state machine: one row per (state, event) → next, with how often GPUI's activation
/// and deactivation callbacks ran. `Host` is a plain number here (a `GlobalRef` to the view on Android).
#[test]
fn window_accessibility_transitions() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use super::A11y;

    #[derive(Clone, Copy)]
    enum Event {
        Bind,
        /// A provider call; `false`: the view could not be kept.
        Serve(bool),
        /// Touch exploration going off: the hover ends on an active adapter only.
        TouchExplorationEnded,
        Deactivate,
        Update,
    }
    #[derive(Debug, PartialEq)]
    enum State {
        Unbound,
        Inactive,
        Active,
    }
    use Event::*;
    // (name, events from Unbound, final state, activations, deactivations, whether the last event was answered:
    // served, or raised on the kept host).
    let rows = [
        (
            "unbound serves nothing",
            vec![Serve(true)],
            State::Unbound,
            0,
            0,
            false,
        ),
        ("bind", vec![Bind], State::Inactive, 0, 0, false),
        (
            "first provider call activates",
            vec![Bind, Serve(true)],
            State::Active,
            1,
            0,
            true,
        ),
        (
            "later calls keep the tree",
            vec![Bind, Serve(true), Serve(true)],
            State::Active,
            1,
            0,
            true,
        ),
        (
            "view not kept: stays inactive",
            vec![Bind, Serve(false)],
            State::Inactive,
            0,
            0,
            false,
        ),
        (
            "accessibility off deactivates",
            vec![Bind, Serve(true), Deactivate],
            State::Inactive,
            1,
            1,
            false,
        ),
        (
            "off while inactive: nothing",
            vec![Bind, Deactivate],
            State::Inactive,
            0,
            0,
            false,
        ),
        (
            "off while unbound: nothing",
            vec![Deactivate],
            State::Unbound,
            0,
            0,
            false,
        ),
        (
            "on again reactivates",
            vec![Bind, Serve(true), Deactivate, Serve(true)],
            State::Active,
            2,
            1,
            true,
        ),
        (
            "touch exploration off while inactive does not activate",
            vec![Bind, TouchExplorationEnded],
            State::Inactive,
            0,
            0,
            false,
        ),
        (
            "touch exploration off while active ends the hover",
            vec![Bind, Serve(true), TouchExplorationEnded],
            State::Active,
            1,
            0,
            true,
        ),
        (
            "update while inactive raises nothing",
            vec![Bind, Update],
            State::Inactive,
            0,
            0,
            false,
        ),
        (
            "update while active raises on the host",
            vec![Bind, Serve(true), Update],
            State::Active,
            1,
            0,
            true,
        ),
    ];
    for (name, events, expected, activations, deactivations, answered) in rows {
        let counts = Arc::new([AtomicUsize::new(0), AtomicUsize::new(0)]);
        let mut a11y = A11y::<u8>::Unbound;
        let mut last = false;
        for event in events {
            last = match event {
                Bind => {
                    let (on, off) = (counts.clone(), counts.clone());
                    a11y.bind(gpui::A11yCallbacks {
                        activation: Box::new(move || {
                            on[0].fetch_add(1, Ordering::SeqCst);
                            Some(tree(|_| {}, ROOT))
                        }),
                        action: Box::new(|_| {}),
                        deactivation: Box::new(move || {
                            off[1].fetch_add(1, Ordering::SeqCst);
                        }),
                    });
                    false
                }
                // A provider call answers through the adapter; a hover is the one answer that needs no JNI.
                Serve(kept) => match a11y.serve(|| kept.then_some(7)) {
                    Some((adapter, handlers)) => {
                        let hovered = adapter.on_hover_event(
                            handlers,
                            MOTION_ACTION_HOVER_MOVE,
                            1.0,
                            1.0,
                            NO_NATIVE_VIEWS,
                        );
                        hovered.is_some()
                    }
                    None => false,
                },
                TouchExplorationEnded => a11y.active().is_some_and(|(adapter, handlers)| {
                    adapter
                        .on_hover_event(
                            handlers,
                            MOTION_ACTION_HOVER_EXIT,
                            0.0,
                            0.0,
                            NO_NATIVE_VIEWS,
                        )
                        .is_some()
                }),
                Deactivate => {
                    a11y.deactivate();
                    false
                }
                Update => {
                    let changed = tree(|nodes| node(nodes, BUTTON).set_label("Cancel"), ROOT);
                    a11y.update(changed).is_some_and(|(_, host)| host == 7)
                }
            };
        }
        let state = match a11y {
            A11y::Unbound => State::Unbound,
            A11y::Inactive(_) => State::Inactive,
            A11y::Active { .. } => State::Active,
        };
        assert_eq!(state, expected, "{name}");
        assert_eq!(
            counts[0].load(Ordering::SeqCst),
            activations,
            "{name}: activations"
        );
        assert_eq!(
            counts[1].load(Ordering::SeqCst),
            deactivations,
            "{name}: deactivations"
        );
        assert_eq!(last, answered, "{name}: answered");
    }
}

/// GPUI patch 0108's form setters as node-info decisions (Parallax's; no Flutter test): one row per setter.
#[test]
fn form_states_reach_the_node_info() {
    type Row = (
        &'static str,
        Role,
        fn(&mut Node),
        fn(&super::node::NodeWrapper) -> bool,
    );
    let rows: [Row; 6] = [
        (
            "has_popup: a button that opens a menu can open a popup",
            Role::Button,
            |n| n.set_has_popup(accesskit::HasPopup::Menu),
            |info| info.can_open_popup(),
        ),
        (
            "a plain button cannot",
            Role::Button,
            |_| {},
            |info| !info.can_open_popup(),
        ),
        (
            "invalid: content invalid",
            Role::Button,
            |n| n.set_invalid(accesskit::Invalid::True),
            |info| info.is_content_invalid(),
        ),
        (
            "valid: not",
            Role::Button,
            |_| {},
            |info| !info.is_content_invalid(),
        ),
        (
            "required: field required",
            Role::Button,
            |n| n.set_required(),
            |info| info.is_field_required(),
        ),
        (
            "an alert dialog is a dialog",
            Role::AlertDialog,
            |_| {},
            |info| info.class_name() == "android.app.Dialog",
        ),
    ];
    for (name, role, build, holds) in rows {
        let mut node = Node::new(role);
        build(&mut node);
        let mut root = Node::new(Role::Window);
        root.set_children(vec![BUTTON]);
        let update = TreeUpdate {
            nodes: vec![(ROOT, root), (BUTTON, node)],
            tree: Some(TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            focus: ROOT,
        };
        let tree = accesskit_consumer::Tree::new(update, true);
        let node = tree
            .state()
            .node_by_tree_local_id(BUTTON, TreeId::ROOT)
            .expect("the window has its button");
        assert!(holds(&super::node::NodeWrapper(&node)), "{name}");
    }
}

/// GPUI patch 0120's custom actions as node-info actions (Flutter's `configureCustomActions` id scheme): one row per
/// custom id, with the Android action id the node info lists for it (`None`: left out).
#[test]
fn custom_actions_reach_the_node_info() {
    let rows = [
        ("id 0 is the first resource id", 0, Some(FIRST_RESOURCE_ID)),
        ("id 7 sits 7 above it", 7, Some(FIRST_RESOURCE_ID + 7)),
        ("a negative id would collide: left out", -1, None),
        ("an id past jint's end: left out", jint::MAX, None),
    ];
    for (name, id, expected) in rows {
        let mut node = Node::new(Role::Button);
        node.push_custom_action(accesskit::CustomAction {
            id,
            description: "Delete".into(),
        });
        let mut root = Node::new(Role::Window);
        root.set_children(vec![BUTTON]);
        let update = TreeUpdate {
            nodes: vec![(ROOT, root), (BUTTON, node)],
            tree: Some(TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            focus: ROOT,
        };
        let tree = accesskit_consumer::Tree::new(update, true);
        let node = tree
            .state()
            .node_by_tree_local_id(BUTTON, TreeId::ROOT)
            .expect("the window has its button");
        let listed: Vec<(jint, String)> = super::node::NodeWrapper(&node)
            .custom_actions()
            .map(|(android, label)| (android, label.to_owned()))
            .collect();
        let expected: Vec<(jint, String)> = expected
            .map(|android| (android, "Delete".to_owned()))
            .into_iter()
            .collect();
        assert_eq!(listed, expected, "{name}");
    }
}
