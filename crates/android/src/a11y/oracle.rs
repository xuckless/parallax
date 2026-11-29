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
    Action, ActionData, ActionHandler, ActionRequest, ActivationHandler, Node, NodeId, Rect, Role,
    Tree, TreeId, TreeUpdate, Uuid,
};
use jni::sys::jint;

use super::{
    Adapter, PlatformAction,
    action::PlatformActionInner,
    event::QueuedEvent,
    node::IsNativeView,
    stitch::{Importance, Stitched},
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
        tree: Some(Tree::new(ROOT)),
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

struct Activation(TreeUpdate);

impl ActivationHandler for Activation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        Some(self.0.clone())
    }
}

#[derive(Default)]
struct Actions(Vec<ActionRequest>);

impl ActionHandler for Actions {
    fn do_action(&mut self, request: ActionRequest) {
        self.0.push(request);
    }
}

const NO_NATIVE_VIEWS: IsNativeView = &|_| false;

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
        .map(|events| events.0)
}

fn perform(
    adapter: &mut Adapter,
    java_id: jint,
    action: PlatformActionInner,
) -> (Option<Vec<QueuedEvent>>, Vec<ActionRequest>) {
    let mut actions = Actions::default();
    let events = adapter
        .perform_action(&mut actions, java_id, &PlatformAction(action))
        .map(|events| events.0);
    (events, actions.0)
}

fn simple(action: jint) -> PlatformActionInner {
    PlatformActionInner::Simple { action }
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

/// Native views stitched in (Flutter's hybrid composition rows) and grafted.
#[test]
fn native_views() {
    // itProducesPlatformViewNodeForHybridComposition: the placeholder stands for the View (its parent's node info
    // adds the View in its place: addChild(View), JNI).
    let stitched = Stitched::of([(PLACEHOLDER, VIEW, false)]);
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
    // placeholder stays a virtual node. NativeViews leaves such views out of `Stitched::of`.
    assert_eq!(
        Stitched::of([]).view_at(&node(PLACEHOLDER)),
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
            Stitched::of([(NodeId(9), VIEW, false)]),
            vec![],
        ),
        (
            "a grafted placeholder's View is not read: the graft is",
            stitched.clone(),
            Stitched::of([(PLACEHOLDER, VIEW, true)]),
            vec![(VIEW, Importance::NoHideDescendants)],
        ),
    ];
    for (name, before, after, changes) in rows {
        assert_eq!(before.importance_changes(&after), changes, "{name}");
    }

    // Hovers: a stitched View under the finger gets the hover itself (GPUI's view is the overlay above it).
    let update = with_native_view(None);
    let mut adapter = active(&update);
    let is_native_view: IsNativeView = &|node| stitched.view_at(node).is_some();
    let hovered = adapter.on_hover_event(
        &mut Activation(update.clone()),
        MOTION_ACTION_HOVER_ENTER,
        50.0,
        25.0,
        is_native_view,
    );
    assert!(
        hovered.is_none(),
        "itIgnoresPlatformViewsDuringHoverIfRequested"
    );
    let hovered = adapter.on_hover_event(
        &mut Activation(update.clone()),
        MOTION_ACTION_HOVER_ENTER,
        50.0,
        70.0,
        is_native_view,
    );
    assert!(
        hovered.is_some(),
        "itIgnoresPlatformViewsDuringHoverIfRequested: GPUI's own nodes"
    );
    let hovered = adapter.on_hover_event(
        &mut Activation(update.clone()),
        MOTION_ACTION_HOVER_MOVE,
        50.0,
        25.0,
        NO_NATIVE_VIEWS,
    );
    assert!(
        hovered.is_some_and(|events| !events.0.is_empty()),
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
        tree: Some(Tree::new(ROOT)),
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
