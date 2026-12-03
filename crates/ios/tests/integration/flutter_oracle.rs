// Ported from flutter/flutter engine/src/flutter/shell/platform/darwin/ios/framework/Source/SemanticsObjectTest.mm
// and accessibility_bridge_test.mm @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter
// Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! Flutter's iOS accessibility tests as rows against parallax-ios (AGENTS.md porting rule 6). Each row is named
//! after its Flutter test and builds the AccessKit tree that matches Flutter's semantics nodes, then checks what the
//! Flutter test checks, through UIKit's accessibility methods. Which rows exist, which Flutter cases have no
//! AccessKit match, and where Parallax decided to differ: docs/ios-a11y-oracle.md.

use std::{cell::RefCell, ffi::c_void, rc::Rc};

use accesskit::{
    Action, ActionHandler, ActionRequest, ActivationHandler, Node, NodeId, Rect, Role, Toggled,
    Tree, TreeId, TreeUpdate,
};
use objc2::rc::{Retained, Weak, autoreleasepool};
use objc2::runtime::{AnyObject, Bool, NSObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSObjectProtocol, NSString};
use objc2_ui_kit::{
    UIAccessibilityTraitButton, UIAccessibilityTraitHeader, UIAccessibilityTraitNone,
    UIAccessibilityTraitNotEnabled, UIAccessibilityTraitSelected, UIAccessibilityTraitStaticText,
    UIAccessibilityTraitToggleButton, UIAccessibilityTraits, UIView, UIWindow,
};
use parallax_ios::Adapter;

use crate::harness::Test;
use crate::util::NoDeactivation;

/// One row per Flutter test: (Flutter test name, Parallax's check). Add a row for each Flutter case ported.
pub const TESTS: &[Test] = &[
    // SemanticsObjectTest.mm
    Test {
        name: "testAccessibilityHitTestFocusAtLeaf",
        run: hit_test_focus_at_leaf,
    },
    Test {
        name: "testAccessibilityHitTestNoFocusableItem",
        run: hit_test_no_focusable_item,
    },
    Test {
        name: "testAccessibilityHitTestOutOfRect",
        run: hit_test_out_of_rect,
    },
    Test {
        name: "testAccessibilityScrollToVisible",
        run: scroll_to_visible,
    },
    Test {
        name: "testAccessibilityScrollToVisibleWithChild",
        run: scroll_to_visible_with_child,
    },
    Test {
        name: "testPlainSemanticsObjectWithLabelHasStaticTextTrait",
        run: plain_label_is_static_text,
    },
    Test {
        name: "testPlainSemanticsObjectWithHeadingLevelHasHeaderTrait",
        run: heading_is_header,
    },
    Test {
        name: "testIntresetingSemanticsObjectWithLabelHasStaticTextTrait",
        run: labelled_container_has_no_trait,
    },
    Test {
        name: "testIntresetingSemanticsObjectWithLabelHasStaticTextTrait1",
        run: labelled_text_field_has_no_trait,
    },
    Test {
        name: "testIntresetingSemanticsObjectWithLabelHasStaticTextTrait2",
        run: labelled_button_is_button,
    },
    Test {
        name: "testFlutterSemanticsObjectHasIdentifier",
        run: has_identifier,
    },
    Test {
        name: "testFlutterSemanticsObjectHasLocale",
        run: has_locale,
    },
    Test {
        name: "testFlutterSemanticsObjectLocaleNil",
        run: locale_nil,
    },
    Test {
        name: "testSemanticsObjectContainerAccessibilityFrameCoversEntireScreen",
        run: root_frame_is_view,
    },
    Test {
        name: "testRootSemanticsObjectContainerAccessibilityContainerIsBridgeView",
        run: root_container_is_view,
    },
    Test {
        name: "testChildSemanticsObjectContainerAccessibilityContainerIsParentContainer",
        run: child_container_is_parent,
    },
    Test {
        name: "testShouldDispatchShowOnScreenActionForHeader",
        run: focused_header_shows_on_screen,
    },
    Test {
        name: "testFlutterSwitchSemanticsObjectMatchesUISwitch",
        run: switch_matches_ui_switch,
    },
    Test {
        name: "testFlutterSwitchSemanticsObjectMatchesUISwitchDisabled",
        run: disabled_switch_matches_ui_switch,
    },
    Test {
        name: "testFlutterSemanticsObjectOfRadioButton",
        run: radio_button_is_button_without_value,
    },
    Test {
        name: "testSemanticsObjectDeallocated",
        run: elements_are_released_with_the_adapter,
    },
    Test {
        name: "testFlutterSemanticsObjectReturnsNilContainerWhenBridgeIsNotAlive",
        run: dead_adapter_gives_nil_container,
    },
    Test {
        name: "testUIFocusSystemMethodsDoNotCrashWhenBridgeIsDead",
        run: dead_adapter_answers_without_crashing,
    },
    Test {
        name: "testAccessibilityHitTestSearchCanReturnPlatformView",
        run: hit_test_returns_native_view,
    },
    Test {
        name: "testFlutterPlatformViewSemanticsContainer",
        run: native_view_stands_at_its_placeholder,
    },
    Test {
        name: "testTextInputSemanticsObject",
        run: read_only_text_field_has_no_trait,
    },
    Test {
        name: "testTextInputSemanticsObject_canPerformAction",
        run: text_field_asks_surrogate_can_perform,
    },
    Test {
        name: "testTextInputSemanticsObject_editActions",
        run: text_field_forwards_edit_actions,
    },
    // Parallax's addition (crates/ios/src/text_input.rs): VoiceOver reads an unfocused password field as secure.
    Test {
        name: "parallax: an unfocused password field's surrogate is secure entry",
        run: unfocused_password_field_is_secure,
    },
    Test {
        name: "testSliderSemanticsObject",
        run: slider_swallows_activate,
    },
    // accessibility_bridge_test.mm
    Test {
        name: "testUpdateSemanticsEmpty",
        run: update_semantics_empty,
    },
    Test {
        name: "testUpdateSemanticsOneNode",
        run: update_semantics_one_node,
    },
    Test {
        name: "testScrollableSemanticsContainerReturnsCorrectChildren",
        run: container_returns_children,
    },
    Test {
        name: "testRadioButtonIsNotSwitchButton",
        run: radio_button_is_not_switch,
    },
    Test {
        name: "testSemanticsObjectAndContainerAccessAfterBridgeDestruction",
        run: dead_adapter_gives_nil_container,
    },
    Test {
        name: "testAccessibilityObjectDidBecomeFocused",
        run: focus_moves_no_keyboard_focus,
    },
    // SemanticsObjectContainer for a node with a value and a child to act on (no Flutter test: Flutter shows every
    // node with children this way).
    Test {
        name: "parallax: a select is an element beside its Clear button",
        run: select_beside_its_clear_button,
    },
    // accessibility_bridge.mm's custom actions and `onCustomAccessibilityAction:` (Flutter has no test for them).
    Test {
        name: "parallax: custom actions are UIAccessibilityCustomActions",
        run: custom_actions,
    },
];

// ---- fixture ----

const ROOT: NodeId = NodeId(0);

/// The tree a row's adapter gives on activation.
struct Initial(TreeUpdate);

impl ActivationHandler for Initial {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        Some(self.0.clone())
    }
}

/// Records every action VoiceOver's methods send (Flutter's `MockAccessibilityBridge::observations`).
struct Recorder(Rc<RefCell<Vec<ActionRequest>>>);

impl ActionHandler for Recorder {
    fn do_action(&mut self, request: ActionRequest) {
        self.0.borrow_mut().push(request);
    }
}

/// An adapter on a 400 × 800 point view (scale 1, so node bounds are points) in a window.
struct Fixture {
    _window: Retained<UIWindow>,
    view: Retained<UIView>,
    adapter: Adapter,
    actions: Rc<RefCell<Vec<ActionRequest>>>,
}

fn fixture(nodes: Vec<(NodeId, Node)>) -> Fixture {
    fixture_with(nodes, ROOT, Vec::new())
}

fn fixture_with(
    nodes: Vec<(NodeId, Node)>,
    focus: NodeId,
    native_views: Vec<(NodeId, Retained<UIView>)>,
) -> Fixture {
    let mtm = MainThreadMarker::new().expect("the harness runs rows on the main thread");
    let frame = CGRect::new(CGPoint::ZERO, CGSize::new(400., 800.));
    #[allow(deprecated, reason = "a test window needs no scene")]
    let window = UIWindow::initWithFrame(UIWindow::alloc(mtm), frame);
    let view = UIView::initWithFrame(UIView::alloc(mtm), frame);
    window.addSubview(&view);
    // After joining the window, which sets the screen's scale.
    view.setContentScaleFactor(1.);
    let actions = Rc::new(RefCell::new(Vec::new()));
    let update = TreeUpdate {
        nodes,
        tree: Some(Tree::new(ROOT)),
        tree_id: TreeId::ROOT,
        focus,
    };
    let adapter = unsafe {
        Adapter::new(
            Retained::as_ptr(&view).cast_mut().cast::<c_void>(),
            Initial(update),
            Recorder(Rc::clone(&actions)),
            NoDeactivation,
        )
    }
    .expect("a view on the main thread takes an adapter");
    adapter.set_native_views(native_views);
    Fixture {
        _window: window,
        view,
        adapter,
        actions,
    }
}

impl Fixture {
    /// The view's elements (activating the tree, as UIKit's first question does).
    fn elements(&self) -> Vec<Retained<AnyObject>> {
        // SAFETY: the adapter returns an autoreleased array, retained here inside the caller's pool.
        let array = unsafe { Retained::retain(self.adapter.accessibility_elements()) }
            .expect("the adapter always gives an array");
        array_items(&array)
    }

    /// The element whose node has `author_id` `id`, searched from the view's elements down.
    fn element(&self, id: &str) -> Retained<AnyObject> {
        find(self.elements(), id).expect("the row's tree holds the element it asks for")
    }

    fn hit_test(&self, x: f64, y: f64) -> Option<Retained<AnyObject>> {
        // The adapter takes screen points; the window sits at the screen's origin.
        let point = self.view.convertPoint_toView(CGPoint::new(x, y), None);
        // SAFETY: an autoreleased element or null, retained inside the caller's pool.
        unsafe { Retained::retain(self.adapter.hit_test(point).cast::<AnyObject>()) }
    }

    fn actions(&self) -> Vec<(Action, NodeId)> {
        self.actions
            .borrow()
            .iter()
            .map(|request| (request.action, request.target_node))
            .collect()
    }
}

fn array_items(array: &NSArray<NSObject>) -> Vec<Retained<AnyObject>> {
    array.iter().map(Retained::into_super).collect()
}

fn find(elements: Vec<Retained<AnyObject>>, id: &str) -> Option<Retained<AnyObject>> {
    elements.into_iter().find_map(|element| {
        if identifier(&element).as_deref() == Some(id) {
            return Some(element);
        }
        let children: Option<Retained<NSArray<NSObject>>> =
            unsafe { msg_send![&*element, accessibilityElements] };
        find(
            children
                .map(|children| array_items(&children))
                .unwrap_or_default(),
            id,
        )
    })
}

fn node(role: Role, id: &str) -> Node {
    let mut node = Node::new(role);
    node.set_author_id(id);
    node
}

fn labelled(role: Role, id: &str, label: &str) -> Node {
    let mut node = node(role, id);
    node.set_label(label);
    node
}

/// A `Label` node: AccessKit carries a label node's text as its value.
fn text(id: &str, text: &str) -> Node {
    let mut node = node(Role::Label, id);
    node.set_value(text);
    node
}

fn at(mut node: Node, x: f64, y: f64, width: f64, height: f64) -> Node {
    node.set_bounds(Rect::new(x, y, x + width, y + height));
    node
}

fn with_children(mut node: Node, children: &[u64]) -> Node {
    node.set_children(children.iter().copied().map(NodeId).collect::<Vec<_>>());
    node
}

fn window_root(children: &[u64]) -> Node {
    at(
        with_children(Node::new(Role::Window), children),
        0.,
        0.,
        400.,
        800.,
    )
}

// ---- UIKit's accessibility methods ----

fn traits(element: &AnyObject) -> UIAccessibilityTraits {
    unsafe { msg_send![element, accessibilityTraits] }
}

fn label(element: &AnyObject) -> Option<String> {
    let label: Option<Retained<NSString>> = unsafe { msg_send![element, accessibilityLabel] };
    label.map(|label| label.to_string())
}

fn value(element: &AnyObject) -> Option<String> {
    let value: Option<Retained<NSString>> = unsafe { msg_send![element, accessibilityValue] };
    value.map(|value| value.to_string())
}

fn identifier(element: &AnyObject) -> Option<String> {
    let identifier: Option<Retained<NSString>> =
        unsafe { msg_send![element, accessibilityIdentifier] };
    identifier.map(|identifier| identifier.to_string())
}

fn language(element: &AnyObject) -> Option<String> {
    let language: Option<Retained<NSString>> = unsafe { msg_send![element, accessibilityLanguage] };
    language.map(|language| language.to_string())
}

fn container(element: &AnyObject) -> Option<Retained<AnyObject>> {
    unsafe { msg_send![element, accessibilityContainer] }
}

fn frame(element: &AnyObject) -> CGRect {
    unsafe { msg_send![element, accessibilityFrame] }
}

fn activate(element: &AnyObject) -> bool {
    let activated: Bool = unsafe { msg_send![element, accessibilityActivate] };
    activated.as_bool()
}

fn same(a: &AnyObject, b: &AnyObject) -> bool {
    std::ptr::eq(a, b)
}

// SAFETY (every use): UIKit's constant traits.
fn trait_none() -> UIAccessibilityTraits {
    unsafe { UIAccessibilityTraitNone }
}

// ---- hit testing ----

/// Flutter's hit test tree: node 1 (0,0,200,200) holds 2 (0,0,100,100) and 3 (0,0,200,200), labelled or not.
fn hit_test_tree(labels: bool) -> Vec<(NodeId, Node)> {
    let make = |id: &str, size: f64| {
        let node = at(node(Role::Group, id), 0., 0., size, size);
        match labels {
            true => {
                let mut node = node;
                node.set_label(id);
                node
            }
            false => node,
        }
    };
    vec![
        (ROOT, window_root(&[1])),
        // Flutter's hit-test order lists 2 before 3, topmost first; AccessKit's children are paint order, last on
        // top, so the tree lists 3 before 2 for the same picture.
        (NodeId(1), with_children(make("1", 200.), &[3, 2])),
        (NodeId(2), make("2", 100.)),
        (NodeId(3), make("3", 200.)),
    ]
}

fn hit_test_focus_at_leaf() {
    autoreleasepool(|_| {
        let fixture = fixture(hit_test_tree(true));
        // Focus to object2 because it's the first object in hit test order
        let hit = fixture.hit_test(10., 10.).expect("a hit");
        assert_eq!(identifier(&hit).as_deref(), Some("2"));
    });
}

fn hit_test_no_focusable_item() {
    autoreleasepool(|_| {
        let fixture = fixture(hit_test_tree(false));
        assert!(fixture.hit_test(10., 10.).is_none());
    });
}

fn hit_test_out_of_rect() {
    autoreleasepool(|_| {
        let fixture = fixture(hit_test_tree(true));
        assert!(fixture.hit_test(300., 300.).is_none());
    });
}

// ---- show on screen ----

fn scroll_to_visible() {
    autoreleasepool(|_| {
        let fixture = fixture(vec![
            (ROOT, window_root(&[3])),
            (
                NodeId(3),
                at(labelled(Role::Button, "3", "three"), 0., 0., 200., 200.),
            ),
        ]);
        let element = fixture.element("3");
        let shown: Bool = unsafe { msg_send![&*element, accessibilityScrollToVisible] };
        assert!(shown.as_bool());
        assert_eq!(fixture.actions(), vec![(Action::ScrollIntoView, NodeId(3))]);
    });
}

fn scroll_to_visible_with_child() {
    autoreleasepool(|_| {
        let fixture = fixture(vec![
            (ROOT, window_root(&[3])),
            (
                NodeId(3),
                at(labelled(Role::Button, "3", "three"), 0., 0., 200., 200.),
            ),
        ]);
        let element = fixture.element("3");
        let shown: Bool =
            unsafe { msg_send![&*element, accessibilityScrollToVisibleWithChild: &*element] };
        assert!(shown.as_bool());
        assert_eq!(fixture.actions(), vec![(Action::ScrollIntoView, NodeId(3))]);
    });
}

fn focused_header_shows_on_screen() {
    autoreleasepool(|_| {
        let mut heading = at(labelled(Role::Heading, "1", "Title"), 0., 0., 100., 20.);
        heading.set_level(1);
        let fixture = fixture(vec![(ROOT, window_root(&[1])), (NodeId(1), heading)]);
        let element = fixture.element("1");
        let _: () = unsafe { msg_send![&*element, accessibilityElementDidBecomeFocused] };
        assert_eq!(fixture.actions(), vec![(Action::ScrollIntoView, NodeId(1))]);
    });
}

/// #815's rule kept: VoiceOver's cursor landing on an element sends nothing but show-on-screen for a header; it
/// never moves keyboard focus (Flutter's bridge only records the focused id, `AccessibilityObjectDidBecomeFocused`).
fn focus_moves_no_keyboard_focus() {
    autoreleasepool(|_| {
        let mut button = at(labelled(Role::Button, "1", "OK"), 0., 0., 100., 40.);
        button.add_action(Action::Focus);
        let fixture = fixture(vec![(ROOT, window_root(&[1])), (NodeId(1), button)]);
        let element = fixture.element("1");
        let _: () = unsafe { msg_send![&*element, accessibilityElementDidBecomeFocused] };
        assert_eq!(fixture.actions(), vec![]);
    });
}

// ---- traits, identity ----

fn single(node: Node) -> (Fixture, Retained<AnyObject>) {
    let fixture = fixture(vec![
        (ROOT, window_root(&[1])),
        (NodeId(1), at(node, 0., 0., 100., 40.)),
    ]);
    let element = fixture.element("1");
    (fixture, element)
}

fn plain_label_is_static_text() {
    autoreleasepool(|_| {
        // AccessKit leaves out `GenericContainer` nodes; a plain node is a `Group`.
        let (_fixture, element) = single(labelled(Role::Group, "1", "foo"));
        assert_eq!(traits(&element), unsafe { UIAccessibilityTraitStaticText });
    });
}

fn heading_is_header() {
    autoreleasepool(|_| {
        let mut heading = node(Role::Heading, "1");
        heading.set_level(2);
        heading.set_label("Header");
        let (_fixture, element) = single(heading);
        assert!(traits(&element) & unsafe { UIAccessibilityTraitHeader } != 0);
    });
}

fn labelled_container_has_no_trait() {
    autoreleasepool(|_| {
        let fixture = fixture(vec![
            (ROOT, window_root(&[1])),
            (
                NodeId(1),
                at(
                    with_children(labelled(Role::Group, "1", "foo"), &[2]),
                    0.,
                    0.,
                    100.,
                    40.,
                ),
            ),
            (
                NodeId(2),
                at(labelled(Role::Button, "2", "child"), 0., 0., 50., 40.),
            ),
        ]);
        let element = fixture.element("1");
        assert_eq!(traits(&element), trait_none());
    });
}

fn labelled_text_field_has_no_trait() {
    autoreleasepool(|_| {
        let (_fixture, element) = single(labelled(Role::TextInput, "1", "foo"));
        assert_eq!(
            traits(&element) & unsafe { UIAccessibilityTraitStaticText },
            0
        );
    });
}

fn labelled_button_is_button() {
    autoreleasepool(|_| {
        let (_fixture, element) = single(labelled(Role::Button, "1", "foo"));
        assert_eq!(traits(&element), unsafe { UIAccessibilityTraitButton });
    });
}

fn has_identifier() {
    autoreleasepool(|_| {
        let (_fixture, element) = single(labelled(Role::Button, "1", "foo"));
        assert_eq!(identifier(&element).as_deref(), Some("1"));
    });
}

fn has_locale() {
    autoreleasepool(|_| {
        let mut button = labelled(Role::Button, "1", "foo");
        button.set_language("es-MX");
        let (_fixture, element) = single(button);
        assert_eq!(language(&element).as_deref(), Some("es-MX"));
    });
}

fn locale_nil() {
    autoreleasepool(|_| {
        let (_fixture, element) = single(labelled(Role::Button, "1", "foo"));
        assert_eq!(language(&element), None);
    });
}

// ---- toggles ----

/// What a `UISwitch` reports to VoiceOver on iOS 17+: a toggle button, "1" or "0", not enabled when disabled.
/// Flutter builds a real `UISwitch`; a test binary run by `simctl spawn` has no accessibility runtime loaded, where
/// a `UISwitch` answers 0 and nil, so the row states the values VoiceOver's runtime gives it (hello's switch shows
/// the same through `idb`, docs/ios-a11y-checks.md).
fn ui_switch(on: bool, enabled: bool) -> (UIAccessibilityTraits, Option<String>) {
    // SAFETY: UIKit's constant traits.
    let traits = unsafe {
        let base = UIAccessibilityTraitButton | UIAccessibilityTraitToggleButton;
        if enabled {
            base
        } else {
            base | UIAccessibilityTraitNotEnabled
        }
    };
    (traits, Some(if on { "1" } else { "0" }.into()))
}

fn switch(toggled: Toggled, disabled: bool) -> Node {
    let mut switch = labelled(Role::Switch, "1", "foo");
    switch.set_toggled(toggled);
    switch.add_action(Action::Click);
    if disabled {
        switch.set_disabled();
    }
    switch
}

fn switch_matches_ui_switch() {
    autoreleasepool(|_| {
        for (on, toggled) in [(true, Toggled::True), (false, Toggled::False)] {
            let (_fixture, element) = single(switch(toggled, false));
            assert_eq!(
                (traits(&element), value(&element)),
                ui_switch(on, true),
                "on {on}"
            );
        }
    });
}

fn disabled_switch_matches_ui_switch() {
    autoreleasepool(|_| {
        let (_fixture, element) = single(switch(Toggled::True, true));
        assert_eq!((traits(&element), value(&element)), ui_switch(true, false));
    });
}

fn radio(toggled: Toggled) -> Node {
    let mut radio = labelled(Role::RadioButton, "1", "foo");
    radio.set_toggled(toggled);
    radio.add_action(Action::Click);
    radio
}

fn radio_button_is_button_without_value() {
    autoreleasepool(|_| {
        let (_fixture, element) = single(radio(Toggled::False));
        assert!(traits(&element) & unsafe { UIAccessibilityTraitButton } != 0);
        assert_eq!(value(&element), None);
    });
}

/// Parallax's addition to Flutter's rule: a checked radio button reads as selected, as UIKit's own options do.
fn radio_button_is_not_switch() {
    autoreleasepool(|_| {
        let (_fixture, element) = single(radio(Toggled::True));
        let (switch_traits, _) = ui_switch(true, true);
        assert_ne!(traits(&element), switch_traits);
        assert!(traits(&element) & unsafe { UIAccessibilityTraitSelected } != 0);
        assert_eq!(value(&element), None);
    });
}

fn slider_swallows_activate() {
    autoreleasepool(|_| {
        let mut slider = labelled(Role::Slider, "1", "Volume");
        slider.set_numeric_value(50.);
        let (fixture, element) = single(slider);
        assert!(activate(&element));
        assert_eq!(fixture.actions(), vec![]);
    });
}

// ---- containers and frames ----

fn root_frame_is_view() {
    autoreleasepool(|_| {
        let fixture = fixture(vec![(ROOT, labelled(Role::Window, "root", "Window"))]);
        let root = fixture.element("root");
        let view_frame = fixture.view.convertRect_toView(fixture.view.bounds(), None);
        assert_eq!(frame(&root), view_frame);
    });
}

fn root_container_is_view() {
    autoreleasepool(|_| {
        let fixture = fixture(vec![(ROOT, labelled(Role::Window, "root", "Window"))]);
        let root = fixture.element("root");
        let container = container(&root).expect("the root's container is the view");
        assert!(same(&container, &fixture.view));
    });
}

fn child_container_is_parent() {
    autoreleasepool(|_| {
        let fixture = fixture(vec![
            (ROOT, window_root(&[1])),
            (
                NodeId(1),
                at(
                    with_children(labelled(Role::Group, "1", "group"), &[2]),
                    0.,
                    0.,
                    200.,
                    200.,
                ),
            ),
            (
                NodeId(2),
                at(labelled(Role::Button, "2", "child"), 0., 0., 100., 40.),
            ),
        ]);
        let parent = fixture.element("1");
        let child = fixture.element("2");
        let container = container(&child).expect("a child's container is its parent");
        assert!(same(&container, &parent));
    });
}

/// A select (a combo box with a value) whose Clear button is its child, as parallax-widgets draws it.
fn select_with_clear() -> Fixture {
    let mut select = at(
        with_children(labelled(Role::ComboBox, "select", "City"), &[2]),
        0.,
        0.,
        200.,
        50.,
    );
    select.set_value("Nairobi");
    select.add_action(Action::Click);
    select.add_action(Action::Focus);
    let mut clear = at(labelled(Role::Button, "clear", "Clear"), 150., 0., 50., 50.);
    clear.add_action(Action::Click);
    fixture(vec![
        (ROOT, window_root(&[1])),
        (NodeId(1), select),
        (NodeId(2), clear),
    ])
}

fn is_element(element: &AnyObject) -> bool {
    let is: Bool = unsafe { msg_send![element, isAccessibilityElement] };
    is.as_bool()
}

fn select_beside_its_clear_button() {
    autoreleasepool(|_| {
        let fixture = select_with_clear();
        let select = fixture.element("select");
        let clear = fixture.element("clear");
        assert!(is_element(&select) && is_element(&clear));
        assert_eq!(
            (label(&select).as_deref(), value(&select).as_deref()),
            (Some("City"), Some("Nairobi"))
        );
        // One container holds the select's element first, then the button.
        let holder = container(&select).expect("the select's container");
        let clears = container(&clear).expect("the button's container");
        assert!(same(&clears, &holder));
        assert!(!is_element(&holder));
        // The container sits where the select would, in the root's element.
        let root = fixture.elements().into_iter().next().expect("the root");
        assert!(same(&container(&holder).expect("its container"), &root));
        let elements: Retained<NSArray<NSObject>> =
            unsafe { msg_send![&*holder, accessibilityElements] };
        let ids: Vec<_> = array_items(&elements).iter().map(|e| identifier(e)).collect();
        assert_eq!(ids, vec![Some("select".into()), Some("clear".into())]);
        // VoiceOver's touch and double tap reach each one.
        let hit = |x, y| fixture.hit_test(x, y).and_then(|hit| identifier(&hit));
        assert_eq!(hit(50., 25.).as_deref(), Some("select"));
        assert_eq!(hit(175., 25.).as_deref(), Some("clear"));
        assert!(activate(&clear));
        assert_eq!(fixture.actions(), vec![(Action::Click, NodeId(2))]);
    });
}

fn update_semantics_empty() {
    autoreleasepool(|_| {
        let fixture = fixture(vec![(ROOT, Node::new(Role::Window))]);
        let elements = fixture.elements();
        assert!(elements.iter().all(|element| label(element).is_none()));
    });
}

fn update_semantics_one_node() {
    autoreleasepool(|_| {
        let fixture = fixture(vec![
            (ROOT, window_root(&[1])),
            (NodeId(1), at(text("1", "foo"), 0., 0., 10., 10.)),
        ]);
        // The view's one element is the root (Flutter's root container); the node is its element.
        assert_eq!(fixture.elements().len(), 1);
        let node = fixture.element("1");
        assert_eq!(label(&node).as_deref(), Some("foo"));
        assert_eq!(frame(&node).size, CGSize::new(10., 10.));
    });
}

fn container_returns_children() {
    autoreleasepool(|_| {
        let mut list = at(
            with_children(labelled(Role::List, "1", "Rows"), &[2, 3]),
            0.,
            0.,
            400.,
            200.,
        );
        list.add_action(Action::ScrollDown);
        list.set_clips_children();
        let fixture = fixture(vec![
            (ROOT, window_root(&[1])),
            (NodeId(1), list),
            (
                NodeId(2),
                at(labelled(Role::ListItem, "2", "Row 1"), 0., 0., 400., 40.),
            ),
            (
                NodeId(3),
                at(labelled(Role::ListItem, "3", "Row 2"), 0., 40., 400., 40.),
            ),
        ]);
        let list = fixture.element("1");
        let is_element: Bool = unsafe { msg_send![&*list, isAccessibilityElement] };
        assert!(!is_element.as_bool());
        let rows: Retained<NSArray<NSObject>> = unsafe { msg_send![&*list, accessibilityElements] };
        let labels: Vec<_> = array_items(&rows).iter().map(|row| label(row)).collect();
        assert_eq!(labels, vec![Some("Row 1".into()), Some("Row 2".into())]);
    });
}

// ---- lifetime ----

fn dead_adapter_gives_nil_container() {
    let element = autoreleasepool(|_| {
        let fixture = fixture(vec![
            (ROOT, window_root(&[1])),
            (
                NodeId(1),
                at(labelled(Role::Button, "1", "foo"), 0., 0., 10., 10.),
            ),
        ]);
        fixture.element("1")
    });
    assert!(container(&element).is_none());
    assert!(label(&element).is_none());
}

fn dead_adapter_answers_without_crashing() {
    let element = autoreleasepool(|_| {
        let fixture = fixture(vec![
            (ROOT, window_root(&[1])),
            (
                NodeId(1),
                at(labelled(Role::Button, "1", "foo"), 0., 0., 10., 10.),
            ),
        ]);
        fixture.element("1")
    });
    assert_eq!(traits(&element), trait_none());
    assert!(!activate(&element));
    assert_eq!(frame(&element), CGRect::ZERO);
    let _: () = unsafe { msg_send![&*element, accessibilityElementDidBecomeFocused] };
    let _: () = unsafe { msg_send![&*element, accessibilityElementDidLoseFocus] };
}

fn elements_are_released_with_the_adapter() {
    let weak = autoreleasepool(|_| {
        let fixture = fixture(vec![
            (ROOT, window_root(&[1])),
            (
                NodeId(1),
                at(labelled(Role::Button, "1", "foo"), 0., 0., 10., 10.),
            ),
        ]);
        Weak::from_retained(&fixture.element("1"))
    });
    assert!(weak.load().is_none());
}

// ---- native views ----

fn native_view(mtm: MainThreadMarker) -> Retained<UIView> {
    UIView::initWithFrame(
        UIView::alloc(mtm),
        CGRect::new(CGPoint::ZERO, CGSize::new(100., 100.)),
    )
}

/// Flutter's platform view tree: node 1 holds the platform view's node 2 (0,0,100,100) and 3 (0,0,200,200); the
/// platform view is on top.
fn native_view_tree() -> Vec<(NodeId, Node)> {
    let mut placeholder = at(labelled(Role::Group, "2", "native"), 0., 0., 100., 100.);
    placeholder.add_action(Action::Focus);
    vec![
        (ROOT, window_root(&[1])),
        (
            NodeId(1),
            at(
                with_children(labelled(Role::Group, "1", "1"), &[3, 2]),
                0.,
                0.,
                200.,
                200.,
            ),
        ),
        (NodeId(2), placeholder),
        (
            NodeId(3),
            at(labelled(Role::Button, "3", "3"), 0., 0., 200., 200.),
        ),
    ]
}

fn hit_test_returns_native_view() {
    autoreleasepool(|_| {
        let mtm = MainThreadMarker::new().expect("main thread");
        let view = native_view(mtm);
        let fixture = fixture_with(native_view_tree(), ROOT, vec![(NodeId(2), view.clone())]);
        let hit = fixture.hit_test(10., 10.).expect("a hit");
        assert!(same(&hit, &view));
    });
}

fn native_view_stands_at_its_placeholder() {
    let weak = autoreleasepool(|_| {
        let mtm = MainThreadMarker::new().expect("main thread");
        let view = native_view(mtm);
        let fixture = fixture_with(native_view_tree(), ROOT, vec![(NodeId(2), view.clone())]);
        // The labelled parent, with a child to act on, stands beside its children in its container (Flutter's
        // `SemanticsObjectContainer`).
        let parent = fixture.element("1");
        let holder = container(&parent).expect("the parent's container");
        let children: Retained<NSArray<NSObject>> =
            unsafe { msg_send![&*holder, accessibilityElements] };
        let children = array_items(&children);
        assert_eq!(children.len(), 3);
        assert!(same(&children[0], &parent));
        assert_eq!(identifier(&children[1]).as_deref(), Some("3"));
        assert!(
            same(&children[2], &view),
            "the view stands where its placeholder is, in order"
        );
        Weak::from_retained(&view)
    });
    // The adapter does not keep the view alive past its window.
    assert!(weak.load().is_none());
}

// ---- text fields ----

/// The calls the recording surrogate saw, by selector.
type Calls = RefCell<Vec<Sel>>;

define_class!(
    #[unsafe(super(UIView, objc2_ui_kit::UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ParallaxOracleSurrogate"]
    #[ivars = Calls]
    struct Surrogate;

    unsafe impl NSObjectProtocol for Surrogate {}

    impl Surrogate {
        #[unsafe(method(canPerformAction:withSender:))]
        fn can_perform_action(&self, action: Sel, _sender: Option<&AnyObject>) -> bool {
            self.ivars().borrow_mut().push(sel!(canPerformAction:withSender:));
            action == sel!(copy:)
        }

        #[unsafe(method(copy:))]
        fn copy(&self, _sender: Option<&AnyObject>) {
            self.ivars().borrow_mut().push(sel!(copy:));
        }

        #[unsafe(method(cut:))]
        fn cut(&self, _sender: Option<&AnyObject>) {
            self.ivars().borrow_mut().push(sel!(cut:));
        }

        #[unsafe(method(paste:))]
        fn paste(&self, _sender: Option<&AnyObject>) {
            self.ivars().borrow_mut().push(sel!(paste:));
        }

        #[unsafe(method(selectAll:))]
        fn select_all(&self, _sender: Option<&AnyObject>) {
            self.ivars().borrow_mut().push(sel!(selectAll:));
        }

        #[unsafe(method(delete:))]
        fn delete(&self, _sender: Option<&AnyObject>) {
            self.ivars().borrow_mut().push(sel!(delete:));
        }
    }
);

impl Surrogate {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(RefCell::new(Vec::new()));
        unsafe { msg_send![super(this), init] }
    }
}

/// A read-only text field labelled "foo", focused (so its surrogate is the window's text input view, here the
/// recorder; Flutter mocks `textInputSurrogate` instead).
fn focused_text_field(surrogate: &Surrogate) -> (Fixture, Retained<AnyObject>) {
    let mut field = labelled(Role::TextInput, "1", "foo");
    field.set_read_only();
    field.add_action(Action::Focus);
    let fixture = fixture_with(
        vec![
            (ROOT, window_root(&[1])),
            (NodeId(1), at(field, 0., 0., 100., 40.)),
        ],
        NodeId(1),
        Vec::new(),
    );
    fixture.adapter.set_text_input_view(surrogate);
    let element = fixture.element("1");
    (fixture, element)
}

fn read_only_text_field_has_no_trait() {
    autoreleasepool(|_| {
        let mut field = labelled(Role::TextInput, "1", "foo");
        field.set_read_only();
        let (_fixture, element) = single(field);
        assert_eq!(traits(&element), trait_none());
        let conforms: Bool = unsafe {
            msg_send![&*element, conformsToProtocol: objc2::runtime::AnyProtocol::get(c"UITextInput").expect("UIKit has UITextInput")]
        };
        assert!(
            conforms.as_bool(),
            "a text field's element is a UITextInput"
        );
    });
}

fn unfocused_password_field_is_secure() {
    autoreleasepool(|_| {
        for (role, secure) in [(Role::PasswordInput, true), (Role::TextInput, false)] {
            let (_fixture, element) = single(labelled(role, "1", "foo"));
            let is_secure: Bool = unsafe { msg_send![&*element, isSecureTextEntry] };
            assert_eq!(is_secure.as_bool(), secure, "{role:?}");
        }
    });
}

fn text_field_asks_surrogate_can_perform() {
    autoreleasepool(|_| {
        let mtm = MainThreadMarker::new().expect("main thread");
        let surrogate = Surrogate::new(mtm);
        let (_fixture, element) = focused_text_field(&surrogate);
        let copy: Bool = unsafe {
            msg_send![&*element, canPerformAction: sel!(copy:), withSender: Option::<&AnyObject>::None]
        };
        let paste: Bool = unsafe {
            msg_send![&*element, canPerformAction: sel!(paste:), withSender: Option::<&AnyObject>::None]
        };
        assert!(copy.as_bool());
        assert!(!paste.as_bool());
        assert_eq!(surrogate.ivars().borrow().len(), 2);
    });
}

fn text_field_forwards_edit_actions() {
    autoreleasepool(|_| {
        let mtm = MainThreadMarker::new().expect("main thread");
        let surrogate = Surrogate::new(mtm);
        let (_fixture, element) = focused_text_field(&surrogate);
        let none = Option::<&AnyObject>::None;
        unsafe {
            let _: () = msg_send![&*element, copy: none];
            let _: () = msg_send![&*element, cut: none];
            let _: () = msg_send![&*element, paste: none];
            let _: () = msg_send![&*element, selectAll: none];
            let _: () = msg_send![&*element, delete: none];
        }
        assert_eq!(
            *surrogate.ivars().borrow(),
            vec![
                sel!(copy:),
                sel!(cut:),
                sel!(paste:),
                sel!(selectAll:),
                sel!(delete:)
            ]
        );
    });
}

// ---- custom actions ----

/// A row with GPUI's custom actions lists one `UIAccessibilityCustomAction` each, named by its description and
/// targeting the row's element; performing one sends GPUI `CustomAction` with its id. A node without any lists none.
fn custom_actions() {
    autoreleasepool(|_| {
        let mut row = labelled(Role::ListItem, "1", "Message");
        row.add_action(Action::CustomAction);
        for (id, description) in [(1, "Delete"), (2, "Archive")] {
            row.push_custom_action(accesskit::CustomAction {
                id,
                description: description.into(),
            });
        }
        let (fixture, element) = single(row);
        let actions: Option<Retained<NSArray<NSObject>>> =
            unsafe { msg_send![&*element, accessibilityCustomActions] };
        let actions = array_items(&actions.expect("a row with custom actions lists them"));
        let names: Vec<String> = actions
            .iter()
            .map(|action| {
                let name: Retained<NSString> = unsafe { msg_send![&**action, name] };
                name.to_string()
            })
            .collect();
        assert_eq!(names, ["Delete", "Archive"]);
        for action in &actions {
            let target: Option<Retained<AnyObject>> = unsafe { msg_send![&**action, target] };
            let selector: Sel = unsafe { msg_send![&**action, selector] };
            let target = target.expect("the row's element is alive");
            assert!(same(&target, &element), "the action targets its element");
            assert_eq!(selector, sel!(onCustomAccessibilityAction:));
            let performed: Bool =
                unsafe { msg_send![&*target, onCustomAccessibilityAction: &**action] };
            assert!(performed.as_bool());
        }
        let sent: Vec<(Action, Option<accesskit::ActionData>)> = fixture
            .actions
            .borrow()
            .iter()
            .map(|request| (request.action, request.data.clone()))
            .collect();
        assert_eq!(
            sent,
            [1, 2].map(|id| (
                Action::CustomAction,
                Some(accesskit::ActionData::CustomAction(id))
            ))
        );

        let (_fixture, plain) = single(labelled(Role::ListItem, "1", "Message"));
        let none: Option<Retained<NSArray<NSObject>>> =
            unsafe { msg_send![&*plain, accessibilityCustomActions] };
        assert_eq!(none.map(|actions| actions.count()), Some(0));
    });
}
