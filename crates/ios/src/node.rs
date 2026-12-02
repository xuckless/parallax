// Ported from AccessKit/accesskit platforms/ios/src/node.rs @ accesskit_ios-v0.1.2 (c88605b9), moved to objc2 0.6.
// Fixes from AccessKit main @ 0977e030: #782, #815, #873.
// Parallax changes, each marked "Flutter:" and ported from flutter/flutter engine/src/flutter/shell/platform/darwin/
// ios/framework/Source/SemanticsObject.mm @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7), Copyright 2014 The
// Flutter Authors, BSD-3-Clause, see third_party/flutter/LICENSE: scroll to visible and show on screen, a radio
// button as a button without a value, a slider swallowing activation, custom actions (custom_action.rs); plus native views in `accessibilityElements`
// and the text field element class (text_input.rs).
// Copyright 2026 The AccessKit Authors. MIT OR Apache-2.0, see third_party/accesskit/ and third_party/accesskit/PORTED.md.

// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

// Derived from the Flutter engine.
// Copyright 2013 The Flutter Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE.chromium file.

use accesskit::{Action, ActionData, ActionRequest, Live, Rect, Role, Toggled};
use accesskit_consumer::{FilterResult, Node, NodeId, Tree};
use objc2::{
    ClassType, DefinedClass, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool},
};
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSString};
use objc2_ui_kit::{
    UIAccessibilityContainerType, UIAccessibilityCustomAction, UIAccessibilityElement,
    UIAccessibilityExpandedStatus, UIAccessibilityScrollDirection, UIAccessibilityTraitAdjustable,
    UIAccessibilityTraitAllowsDirectInteraction, UIAccessibilityTraitButton,
    UIAccessibilityTraitHeader, UIAccessibilityTraitImage, UIAccessibilityTraitLink,
    UIAccessibilityTraitNone, UIAccessibilityTraitNotEnabled, UIAccessibilityTraitSearchField,
    UIAccessibilityTraitSelected, UIAccessibilityTraitStaticText, UIAccessibilityTraitToggleButton,
    UIAccessibilityTraitUpdatesFrequently, UIAccessibilityTraits, UIResponder,
};
use std::rc::{Rc, Weak};

use crate::{
    context::Context,
    custom_action::CustomAccessibilityAction,
    filters::{filter, filter_for_is_accessibility_element},
    text_input::TextInputNode,
    util::{to_cg_rect, to_screen_rect},
};

#[derive(Debug, PartialEq)]
enum Value {
    Bool(bool),
    Number(f64),
    String(String),
}

impl From<Value> for String {
    fn from(value: Value) -> Self {
        match value {
            Value::Bool(true) => "1".into(),
            Value::Bool(false) => "0".into(),
            Value::Number(n) => n.to_string(),
            Value::String(s) => s,
        }
    }
}

#[derive(Debug, PartialEq)]
enum FrameSource {
    ViewBounds,
    Rect(Rect),
    Zero,
}

// Focus comes first so the other actions can be checked on their own.
const NON_SCROLL_ACTIONS: [Action; 10] = [
    Action::Focus,
    Action::Click,
    Action::Increment,
    Action::Decrement,
    Action::Expand,
    Action::Collapse,
    Action::CustomAction,
    Action::ReplaceSelectedText,
    Action::SetTextSelection,
    Action::SetValue,
];

/// When a role gets the button trait.
enum ButtonTrait {
    Always,
    /// Parallax: only when the user picks it (a list box's option, a calendar's day).
    WhenClickable,
}

/// Role → when it is a button to VoiceOver. To make a role a button, add a row.
const BUTTON_ROLES: [(Role, ButtonTrait); 13] = [
    (Role::Button, ButtonTrait::Always),
    (Role::DefaultButton, ButtonTrait::Always),
    (Role::DisclosureTriangle, ButtonTrait::Always),
    (Role::CheckBox, ButtonTrait::Always),
    (Role::RadioButton, ButtonTrait::Always),
    (Role::Switch, ButtonTrait::Always),
    (Role::MenuItemCheckBox, ButtonTrait::Always),
    (Role::MenuItemRadio, ButtonTrait::Always),
    (Role::Tab, ButtonTrait::Always),
    // Parallax: a select's trigger and a menu item act as buttons (VoiceOver otherwise read them as plain text).
    (Role::ComboBox, ButtonTrait::Always),
    (Role::MenuItem, ButtonTrait::Always),
    (Role::ListBoxOption, ButtonTrait::WhenClickable),
    (Role::GridCell, ButtonTrait::WhenClickable),
];

/// Flutter: the roles iOS shows as a radio button (a button, selected when checked). Add a role here to give it
/// the same reading.
fn is_radio(role: Role) -> bool {
    matches!(role, Role::RadioButton | Role::MenuItemRadio)
}

pub(crate) struct NodeWrapper<'a>(pub(crate) &'a Node<'a>);

impl NodeWrapper<'_> {
    pub(crate) fn label(&self) -> Option<String> {
        if self.0.label_comes_from_value() {
            self.0.value()
        } else {
            self.0.label()
        }
    }

    fn hint(&self) -> Option<String> {
        self.0.description()
    }

    fn value(&self) -> Option<Value> {
        // Flutter (`testFlutterSemanticsObjectOfRadioButton`): a radio button is a button with no value; "0"/"1"
        // would make VoiceOver call it a switch. Its checked state reads as selected (`traits`).
        if is_radio(self.0.role()) {
            return None;
        }
        if let Some(toggled) = self.0.toggled() {
            return Some(Value::Bool(toggled != Toggled::False));
        }
        if self.0.label_comes_from_value() {
            return None;
        }
        if let Some(value) = self.0.value() {
            return Some(Value::String(value));
        }
        if let Some(value) = self.0.numeric_value() {
            return Some(Value::Number(value));
        }
        None
    }

    fn frame_source(&self) -> FrameSource {
        if let Some(rect) = self.0.bounding_box() {
            FrameSource::Rect(rect)
        } else if self.0.is_root() {
            FrameSource::ViewBounds
        } else {
            FrameSource::Zero
        }
    }

    fn supports_any_action(&self, actions: &[Action]) -> bool {
        let data = self.0.data();
        if actions.iter().any(|&action| data.supports_action(action)) {
            return true;
        }
        self.0.filtered_parent(&filter).is_some_and(|parent| {
            let parent = parent.data();
            actions
                .iter()
                .any(|&action| parent.child_supports_action(action))
        })
    }

    pub(crate) fn has_non_scroll_action(&self) -> bool {
        self.supports_any_action(&NON_SCROLL_ACTIONS)
    }

    pub(crate) fn has_non_scroll_non_focus_action(&self) -> bool {
        self.supports_any_action(&NON_SCROLL_ACTIONS[1..])
    }

    pub(crate) fn can_be_focused(&self) -> bool {
        self.0.has_label()
            || self.0.toggled().is_some()
            || self.0.has_value()
            || self.0.numeric_value().is_some()
            || self.0.has_description()
            || self.has_non_scroll_action()
    }

    fn traits(&self) -> UIAccessibilityTraits {
        // SAFETY (every block in this function): reading UIKit's constant traits, all present from iOS 17.
        let mut traits = match self.0.role() {
            Role::Link => unsafe { UIAccessibilityTraitLink },
            Role::Image => unsafe { UIAccessibilityTraitImage },
            Role::Label => unsafe { UIAccessibilityTraitStaticText },
            Role::Heading => unsafe { UIAccessibilityTraitHeader },
            Role::Slider | Role::SpinButton => unsafe { UIAccessibilityTraitAdjustable },
            Role::SearchInput => unsafe { UIAccessibilityTraitSearchField },
            _ => unsafe { UIAccessibilityTraitNone },
        };

        let button = BUTTON_ROLES
            .iter()
            .find(|(role, _)| *role == self.0.role())
            .is_some_and(|(_, when)| match when {
                ButtonTrait::Always => true,
                ButtonTrait::WhenClickable => self.0.is_clickable(&filter),
            });
        if button {
            traits |= unsafe { UIAccessibilityTraitButton };
        }

        if self.0.is_disabled() {
            traits |= unsafe { UIAccessibilityTraitNotEnabled };
        }

        match (is_radio(self.0.role()), self.0.toggled()) {
            (true, Some(Toggled::True)) => traits |= unsafe { UIAccessibilityTraitSelected },
            (true, _) | (false, None) => {}
            (false, Some(_)) => traits |= unsafe { UIAccessibilityTraitToggleButton },
        }

        if self.0.is_selected() == Some(true) {
            traits |= unsafe { UIAccessibilityTraitSelected };
        }

        if self.0.role() == Role::ProgressIndicator || self.0.live() != Live::Off {
            traits |= unsafe { UIAccessibilityTraitUpdatesFrequently };
        }

        if self.0.is_touch_transparent() {
            traits |= unsafe { UIAccessibilityTraitAllowsDirectInteraction };
        }

        // Flutter (`testPlainSemanticsObjectWithLabelHasStaticTextTrait`): a labelled leaf with no other trait,
        // not a text field, reads as static text.
        if traits == unsafe { UIAccessibilityTraitNone }
            && self.0.filtered_children(&filter).next().is_none()
            && self.0.has_label()
            && !self.0.is_text_input()
        {
            traits = unsafe { UIAccessibilityTraitStaticText };
        }

        traits
    }

    fn container_type(&self) -> UIAccessibilityContainerType {
        match self.0.role() {
            Role::Table | Role::Grid | Role::TreeGrid | Role::ListGrid => {
                UIAccessibilityContainerType::DataTable
            }
            Role::List | Role::ListBox | Role::DescriptionList | Role::Tree => {
                UIAccessibilityContainerType::List
            }
            Role::Article
            | Role::Banner
            | Role::Complementary
            | Role::ContentInfo
            | Role::Footer
            | Role::Form
            | Role::Main
            | Role::Navigation
            | Role::Region
            | Role::Search => UIAccessibilityContainerType::Landmark,
            Role::Group => UIAccessibilityContainerType::SemanticGroup,
            _ => UIAccessibilityContainerType::None,
        }
    }
}

#[derive(Debug)]
pub(crate) struct PlatformNodeIvars {
    context: Weak<Context>,
    node_id: NodeId,
}

define_class!(
    // SAFETY: UIAccessibilityElement has no subclassing requirements; PlatformNode has no `Drop`.
    #[unsafe(super(UIAccessibilityElement, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    // Parallax prefix: the class can coexist with AccessKit's own `AccessKitNode` in one app.
    #[name = "ParallaxAccessKitNode"]
    #[ivars = PlatformNodeIvars]
    #[derive(Debug)]
    pub(crate) struct PlatformNode;

    unsafe impl NSObjectProtocol for PlatformNode {}

    #[allow(non_snake_case)]
    impl PlatformNode {
        #[unsafe(method_id(accessibilityContainer))]
        fn container(&self) -> Option<Retained<AnyObject>> {
            self.resolve_container()
        }

        // Explicit no-op. The container is computed dynamically in the
        // `accessibilityContainer` getter. If we let UIAccessibilityElement's
        // implementation stash the init-time placeholder, internal UIKit
        // paths can return it and bypass our getter override.
        // See https://github.com/flutter/flutter/issues/54366.
        #[unsafe(method(setAccessibilityContainer:))]
        fn set_container(&self, _container: Option<&AnyObject>) {}

        #[unsafe(method(isAccessibilityElement))]
        fn is_element(&self) -> bool {
            self.resolve(|node| filter_for_is_accessibility_element(node) == FilterResult::Include)
                .unwrap_or(false)
        }

        #[unsafe(method_id(accessibilityLabel))]
        fn label(&self) -> Option<Retained<NSString>> {
            self.resolve(|node| {
                let wrapper = NodeWrapper(node);
                wrapper.label().map(|s| NSString::from_str(&s))
            })
            .flatten()
        }

        #[unsafe(method_id(accessibilityHint))]
        fn hint(&self) -> Option<Retained<NSString>> {
            self.resolve(|node| {
                let wrapper = NodeWrapper(node);
                wrapper.hint().map(|s| NSString::from_str(&s))
            })
            .flatten()
        }

        #[unsafe(method_id(accessibilityValue))]
        fn value(&self) -> Option<Retained<NSString>> {
            self.resolve(|node| {
                let wrapper = NodeWrapper(node);
                wrapper
                    .value()
                    .map(|v| NSString::from_str(&String::from(v)))
            })
            .flatten()
        }

        #[unsafe(method(accessibilityTraits))]
        fn traits(&self) -> UIAccessibilityTraits {
            self.resolve(|node| NodeWrapper(node).traits())
                // SAFETY: reading UIKit's constant.
                .unwrap_or(unsafe { UIAccessibilityTraitNone })
        }

        #[unsafe(method(accessibilityFrame))]
        fn frame(&self) -> CGRect {
            self.resolve_with_context(|node, _, context| {
                let view = context.view.load()?;
                Some(match NodeWrapper(node).frame_source() {
                    FrameSource::Rect(rect) => to_cg_rect(&view, rect),
                    FrameSource::ViewBounds => to_screen_rect(&view, view.bounds()),
                    FrameSource::Zero => CGRect::ZERO,
                })
            })
            .flatten()
            .unwrap_or(CGRect::ZERO)
        }

        #[unsafe(method_id(accessibilityLanguage))]
        fn language(&self) -> Option<Retained<NSString>> {
            self.resolve(|node| node.language().map(NSString::from_str))
                .flatten()
        }

        #[unsafe(method(accessibilityExpandedStatus))]
        fn expanded_status(&self) -> UIAccessibilityExpandedStatus {
            self.resolve(|node| match node.data().is_expanded() {
                Some(true) => UIAccessibilityExpandedStatus::Expanded,
                Some(false) => UIAccessibilityExpandedStatus::Collapsed,
                None => UIAccessibilityExpandedStatus::Unsupported,
            })
            .unwrap_or(UIAccessibilityExpandedStatus::Unsupported)
        }

        #[unsafe(method(accessibilityActivate))]
        fn activate(&self) -> bool {
            self.resolve_with_context(|node, tree, context| {
                if !node.is_clickable(&filter) {
                    // Flutter: prevent sliders to receive a regular tap which will change the value (UIKit's
                    // fallback taps the element's centre, which moves a slider to the middle).
                    return node.role() == Role::Slider;
                }
                let Some((target_node, target_tree)) = tree.state().locate_node(node.id()) else {
                    return false;
                };
                context.do_action(ActionRequest {
                    action: Action::Click,
                    target_tree,
                    target_node,
                    data: None,
                });
                true
            })
            .unwrap_or(false)
        }

        #[unsafe(method(accessibilityIncrement))]
        fn increment(&self) {
            self.resolve_with_context(|node, tree, context| {
                if !node.supports_increment(&filter) {
                    return;
                }
                let Some((target_node, target_tree)) = tree.state().locate_node(node.id()) else {
                    return;
                };
                context.do_action(ActionRequest {
                    action: Action::Increment,
                    target_tree,
                    target_node,
                    data: None,
                });
            });
        }

        #[unsafe(method(accessibilityDecrement))]
        fn decrement(&self) {
            self.resolve_with_context(|node, tree, context| {
                if !node.supports_decrement(&filter) {
                    return;
                }
                let Some((target_node, target_tree)) = tree.state().locate_node(node.id()) else {
                    return;
                };
                context.do_action(ActionRequest {
                    action: Action::Decrement,
                    target_tree,
                    target_node,
                    data: None,
                });
            });
        }

        #[unsafe(method(accessibilityScroll:))]
        fn scroll(&self, direction: UIAccessibilityScrollDirection) -> Bool {
            // `UIAccessibilityScrollDirection` describes the direction the
            // scroll bar moves, while AccessKit's scroll actions describe the
            // direction the content (finger) moves, so the vertical cases are
            // inverted while the horizontal cases match directly.
            let action = match direction {
                UIAccessibilityScrollDirection::Right
                | UIAccessibilityScrollDirection::Previous => Action::ScrollRight,
                UIAccessibilityScrollDirection::Left | UIAccessibilityScrollDirection::Next => {
                    Action::ScrollLeft
                }
                UIAccessibilityScrollDirection::Up => Action::ScrollDown,
                UIAccessibilityScrollDirection::Down => Action::ScrollUp,
                _ => return Bool::NO,
            };
            self.resolve_with_context(|node, tree, context| {
                if !node.supports_action(action, &filter) {
                    return Bool::NO;
                }
                let Some((target_node, target_tree)) = tree.state().locate_node(node.id()) else {
                    return Bool::NO;
                };
                context.do_action(ActionRequest {
                    action,
                    target_tree,
                    target_node,
                    data: None,
                });
                Bool::YES
            })
            .unwrap_or(Bool::NO)
        }

        #[unsafe(method_id(accessibilityElements))]
        fn elements(&self) -> Option<Retained<NSArray<NSObject>>> {
            self.resolve_with_context(|node, _, context| {
                // If this node is itself a leaf accessibility element, hide
                // its descendants — they contribute to the node's label, not
                // independent focus targets.
                if filter_for_is_accessibility_element(node) == FilterResult::Include {
                    return NSArray::new();
                }
                // Parallax: a native view stands at its placeholder (Flutter's platform view semantics container).
                let children: Vec<Retained<NSObject>> = node
                    .filtered_children(|child| context.filter(child))
                    .filter_map(|child| context.element(&child))
                    .collect();
                NSArray::from_retained_slice(&children)
            })
        }

        #[unsafe(method(accessibilityContainerType))]
        fn container_type(&self) -> UIAccessibilityContainerType {
            self.resolve(|node| {
                let wrapper = NodeWrapper(node);
                wrapper.container_type()
            })
            .unwrap_or(UIAccessibilityContainerType::None)
        }

        #[unsafe(method(accessibilityElementDidBecomeFocused))]
        fn element_did_become_focused(&self) {
            let heading = self
                .resolve_with_context(|node, _, context| {
                    *context.platform_focus.borrow_mut() = Some(node.id());
                    node.role() == Role::Heading
                })
                .unwrap_or(false);
            // Flutter: a focused header shows on screen (`testShouldDispatchShowOnScreenActionForHeader`). Its
            // hidden case has no AccessKit match: a hidden node is never an element.
            if heading {
                self.show_on_screen();
            }
        }

        // Flutter: iOS calls this method when this item is swipe-to-focusd in VoiceOver.
        #[unsafe(method(accessibilityScrollToVisible))]
        fn scroll_to_visible(&self) -> bool {
            self.show_on_screen();
            true
        }

        // Flutter: iOS calls this method when this item is swipe-to-focusd in VoiceOver.
        #[unsafe(method(accessibilityScrollToVisibleWithChild:))]
        fn scroll_to_visible_with_child(&self, child: &AnyObject) -> bool {
            match child.downcast_ref::<PlatformNode>() {
                Some(child) => {
                    child.show_on_screen();
                    true
                }
                None => false,
            }
        }

        #[unsafe(method(accessibilityElementDidLoseFocus))]
        fn element_did_lose_focus(&self) {
            self.resolve_with_context(|node, _, context| {
                let mut platform_focus = context.platform_focus.borrow_mut();
                if *platform_focus == Some(node.id()) {
                    *platform_focus = None;
                }
            });
        }

        // Flutter: accessibility_bridge.mm's custom actions, one per AccessKit custom action (custom_action.rs).
        #[unsafe(method_id(accessibilityCustomActions))]
        fn custom_actions(&self) -> Option<Retained<NSArray<UIAccessibilityCustomAction>>> {
            self.resolve_with_context(|node, _, context| {
                let actions: Vec<Retained<UIAccessibilityCustomAction>> = node
                    .data()
                    .custom_actions()
                    .iter()
                    .map(|action| {
                        Retained::into_super(CustomAccessibilityAction::new(
                            action.id,
                            &action.description,
                            self,
                            context.mtm,
                        ))
                    })
                    .collect();
                NSArray::from_retained_slice(&actions)
            })
        }

        // Flutter: `onCustomAccessibilityAction:`, the target of every custom action of this element.
        #[unsafe(method(onCustomAccessibilityAction:))]
        fn on_custom_accessibility_action(&self, action: &CustomAccessibilityAction) -> bool {
            self.resolve_with_context(|node, tree, context| {
                if !node.supports_action(Action::CustomAction, &filter) {
                    return false;
                }
                let Some((target_node, target_tree)) = tree.state().locate_node(node.id()) else {
                    return false;
                };
                context.do_action(ActionRequest {
                    action: Action::CustomAction,
                    target_tree,
                    target_node,
                    data: Some(ActionData::CustomAction(action.uid())),
                });
                true
            })
            .unwrap_or(false)
        }

        #[unsafe(method_id(accessibilityIdentifier))]
        fn identifier(&self) -> Option<Retained<NSString>> {
            self.resolve(|node| node.author_id().map(NSString::from_str))
                .flatten()
        }
    }
);

impl PlatformNode {
    pub(crate) fn into_ns_object(this: Retained<Self>) -> Retained<NSObject> {
        let element = Retained::into_super(this);
        let responder = Retained::into_super(element);
        Retained::into_super(responder)
    }

    pub(crate) fn into_any_object(this: Retained<Self>) -> Retained<AnyObject> {
        Retained::into_super(Self::into_ns_object(this))
    }

    pub(crate) fn new(
        context: &Rc<Context>,
        node_id: NodeId,
        text_input: bool,
    ) -> Option<Retained<Self>> {
        // UIAccessibilityElement's designated initializer is
        // `initWithAccessibilityContainer:`; plain `init` raises
        // NSInvalidArgumentException at runtime. Following Flutter's iOS
        // adapter, we pass the backing view as the init-time container
        // regardless of the node's real position in the tree, and report the
        // actual parent dynamically via the `accessibilityContainer` override.
        let view = context.view.load()?;
        let container = Retained::into_super(Retained::into_super(Retained::into_super(view)));
        // Parallax: a text field's element is the `TextInputNode` subclass (text_input.rs), which adds no ivars.
        let this = match text_input {
            true => TextInputNode::alloc_node(context.mtm),
            false => Self::alloc(context.mtm),
        }
        .set_ivars(PlatformNodeIvars {
            context: Rc::downgrade(context),
            node_id,
        });
        // SAFETY: `initWithAccessibilityContainer:` is UIAccessibilityElement's designated initializer, given a view.
        Some(unsafe { msg_send![super(this), initWithAccessibilityContainer: &*container] })
    }

    /// Parallax: whether this element is a text field's (`TextInputNode`).
    pub(crate) fn is_text_input(&self) -> bool {
        self.isKindOfClass(TextInputNode::class())
    }

    /// Flutter's `showOnScreen`: asks the app to scroll the node into view (GPUI's `ScrollIntoView`, patch 0075).
    pub(crate) fn show_on_screen(&self) {
        self.resolve_with_context(|node, tree, context| {
            let Some((target_node, target_tree)) = tree.state().locate_node(node.id()) else {
                return;
            };
            context.do_action(ActionRequest {
                action: Action::ScrollIntoView,
                target_tree,
                target_node,
                data: None,
            });
        });
    }

    pub(crate) fn resolve<F, T>(&self, f: F) -> Option<T>
    where
        F: FnOnce(&Node) -> T,
    {
        let context = self.ivars().context.upgrade()?;
        let tree = context.tree.borrow();
        let tree_state = tree.state();
        let node = tree_state.node_by_id(self.ivars().node_id)?;
        Some(f(&node))
    }

    pub(crate) fn resolve_with_context<F, T>(&self, f: F) -> Option<T>
    where
        F: FnOnce(&Node, &Tree, &Rc<Context>) -> T,
    {
        let context = self.ivars().context.upgrade()?;
        let tree = context.tree.borrow();
        let tree_state = tree.state();
        let node = tree_state.node_by_id(self.ivars().node_id)?;
        Some(f(&node, &tree, &context))
    }

    fn resolve_container(&self) -> Option<Retained<AnyObject>> {
        let context = self.ivars().context.upgrade()?;
        let parent_id = {
            let tree = context.tree.borrow();
            let node = tree.state().node_by_id(self.ivars().node_id)?;
            node.parent().map(|p| p.id())
        };
        match parent_id {
            Some(parent_id) => context
                .get_or_create_platform_node(parent_id)
                .map(PlatformNode::into_any_object),
            None => {
                let view = context.view.load()?;
                Some(Retained::into_super(Retained::into_super(
                    Retained::into_super(view),
                )))
            }
        }
    }
}

// SAFETY (every `unsafe` block in these tests): reading UIKit's constant traits.
#[cfg(test)]
mod tests {
    use super::*;
    use accesskit::{Action, Node as NodeBuilder, NodeId, Rect, Toggled, Tree, TreeId, TreeUpdate};

    const ROOT_ID: NodeId = NodeId(0);

    fn build_tree(nodes: Vec<(NodeId, NodeBuilder)>) -> accesskit_consumer::Tree {
        let update = TreeUpdate {
            nodes,
            tree: Some(Tree::new(ROOT_ID)),
            tree_id: TreeId::ROOT,
            focus: ROOT_ID,
        };
        accesskit_consumer::Tree::new(update, false)
    }

    fn with_single<F, R>(node: &NodeBuilder, f: F) -> R
    where
        F: FnOnce(&Node) -> R,
    {
        let tree = build_tree(vec![(ROOT_ID, node.clone())]);
        let state = tree.state();
        let tree_node = state
            .node_by_tree_local_id(ROOT_ID, TreeId::ROOT)
            .expect("the test tree holds the node");
        f(&tree_node)
    }

    fn wrapper_value(node: &NodeBuilder) -> Option<Value> {
        with_single(node, |n| NodeWrapper(n).value())
    }

    fn wrapper_label(node: &NodeBuilder) -> Option<String> {
        with_single(node, |n| NodeWrapper(n).label())
    }

    fn wrapper_hint(node: &NodeBuilder) -> Option<String> {
        with_single(node, |n| NodeWrapper(n).hint())
    }

    fn node_traits(node: &NodeBuilder) -> UIAccessibilityTraits {
        with_single(node, |n| NodeWrapper(n).traits())
    }

    fn node_container_type(node: &NodeBuilder) -> UIAccessibilityContainerType {
        with_single(node, |n| NodeWrapper(n).container_type())
    }

    fn node_can_be_focused(nodes: Vec<(NodeId, NodeBuilder)>, target: NodeId) -> bool {
        let tree = build_tree(nodes);
        let state = tree.state();
        let node = state
            .node_by_tree_local_id(target, TreeId::ROOT)
            .expect("the test tree holds the node");
        NodeWrapper(&node).can_be_focused()
    }

    // ---- label ----

    #[test]
    fn label_when_it_comes_from_label() {
        let mut node = NodeBuilder::new(Role::Button);
        node.set_label("OK");
        assert_eq!(wrapper_label(&node), Some("OK".into()));
    }

    #[test]
    fn label_when_it_comes_from_value() {
        let mut node = NodeBuilder::new(Role::Label);
        node.set_value("Hello");
        assert_eq!(wrapper_label(&node), Some("Hello".into()));
    }

    #[test]
    fn label_absent() {
        let node = NodeBuilder::new(Role::Button);
        assert_eq!(wrapper_label(&node), None);
    }

    // ---- hint ----

    #[test]
    fn hint_present() {
        let mut node = NodeBuilder::new(Role::Button);
        node.set_description("Confirms the action");
        assert_eq!(wrapper_hint(&node), Some("Confirms the action".into()));
    }

    #[test]
    fn hint_absent() {
        let node = NodeBuilder::new(Role::Button);
        assert_eq!(wrapper_hint(&node), None);
    }

    // ---- value ----

    #[test]
    fn value_toggled_true() {
        let mut node = NodeBuilder::new(Role::CheckBox);
        node.set_toggled(Toggled::True);
        assert_eq!(wrapper_value(&node), Some(Value::Bool(true)));
    }

    #[test]
    fn value_toggled_false() {
        let mut node = NodeBuilder::new(Role::CheckBox);
        node.set_toggled(Toggled::False);
        assert_eq!(wrapper_value(&node), Some(Value::Bool(false)));
    }

    #[test]
    fn value_toggled_mixed() {
        let mut node = NodeBuilder::new(Role::CheckBox);
        node.set_toggled(Toggled::Mixed);
        assert_eq!(wrapper_value(&node), Some(Value::Bool(true)));
    }

    #[test]
    fn value_text_string() {
        let mut node = NodeBuilder::new(Role::TextInput);
        node.set_value("hello");
        assert_eq!(wrapper_value(&node), Some(Value::String("hello".into())));
    }

    #[test]
    fn value_is_none_when_value_is_for_label() {
        let mut node = NodeBuilder::new(Role::Label);
        node.set_value("hello");
        assert!(wrapper_value(&node).is_none());
    }

    #[test]
    fn value_numeric() {
        let mut node = NodeBuilder::new(Role::Slider);
        node.set_numeric_value(42.5);
        assert_eq!(wrapper_value(&node), Some(Value::Number(42.5)));
    }

    #[test]
    fn value_toggled_takes_priority() {
        let mut node = NodeBuilder::new(Role::CheckBox);
        node.set_toggled(Toggled::True);
        node.set_value("ignored");
        node.set_numeric_value(99.0);
        assert_eq!(wrapper_value(&node), Some(Value::Bool(true)));
    }

    #[test]
    fn value_string_over_numeric() {
        let mut node = NodeBuilder::new(Role::ProgressIndicator);
        node.set_value("text");
        node.set_numeric_value(1.0);
        assert_eq!(wrapper_value(&node), Some(Value::String("text".into())));
    }

    #[test]
    fn value_none() {
        let node = NodeBuilder::new(Role::Button);
        assert_eq!(wrapper_value(&node), None);
    }

    // ---- String::from(Value) ----

    #[test]
    fn rendered_value_bool_true_is_one() {
        assert_eq!(String::from(Value::Bool(true)), "1");
    }

    #[test]
    fn rendered_value_bool_false_is_zero() {
        assert_eq!(String::from(Value::Bool(false)), "0");
    }

    #[test]
    fn rendered_value_number_uses_display() {
        assert_eq!(String::from(Value::Number(42.5)), "42.5");
    }

    #[test]
    fn rendered_value_string_passthrough() {
        assert_eq!(String::from(Value::String("hello".into())), "hello");
    }

    // ---- can_be_focused ----

    #[test]
    fn focusable_button() {
        let mut node = NodeBuilder::new(Role::Button);
        node.set_label("OK");
        node.add_action(Action::Click);
        assert!(node_can_be_focused(vec![(ROOT_ID, node)], ROOT_ID));
    }

    #[test]
    fn window_not_focusable() {
        let node = NodeBuilder::new(Role::Window);
        assert!(!node_can_be_focused(vec![(ROOT_ID, node)], ROOT_ID));
    }

    // ---- traits ----

    #[test]
    fn traits_button() {
        let node = NodeBuilder::new(Role::Button);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitButton } != 0);
    }

    #[test]
    fn traits_default_button() {
        let node = NodeBuilder::new(Role::DefaultButton);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitButton } != 0);
    }

    #[test]
    fn traits_disclosure_triangle() {
        let node = NodeBuilder::new(Role::DisclosureTriangle);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitButton } != 0);
    }

    #[test]
    fn traits_checkbox_is_button_and_toggle() {
        let mut node = NodeBuilder::new(Role::CheckBox);
        node.set_toggled(Toggled::False);
        let t = node_traits(&node);
        assert!(t & unsafe { UIAccessibilityTraitButton } != 0);
        assert!(t & unsafe { UIAccessibilityTraitToggleButton } != 0);
    }

    #[test]
    fn traits_switch_is_button_and_toggle() {
        let mut node = NodeBuilder::new(Role::Switch);
        node.set_toggled(Toggled::True);
        let t = node_traits(&node);
        assert!(t & unsafe { UIAccessibilityTraitButton } != 0);
        assert!(t & unsafe { UIAccessibilityTraitToggleButton } != 0);
    }

    #[test]
    fn traits_button_for_options_and_cells_that_click() {
        for (role, clickable, button) in [
            (Role::ListBoxOption, true, true),
            (Role::ListBoxOption, false, false),
            (Role::GridCell, true, true),
            (Role::GridCell, false, false),
        ] {
            let mut node = NodeBuilder::new(role);
            if clickable {
                node.add_action(Action::Click);
            }
            let has = node_traits(&node) & unsafe { UIAccessibilityTraitButton } != 0;
            assert_eq!(has, button, "{role:?} clickable {clickable}");
        }
    }

    #[test]
    fn traits_button_mapped_roles() {
        for role in [
            Role::RadioButton,
            Role::Switch,
            Role::MenuItemCheckBox,
            Role::MenuItemRadio,
            Role::Tab,
            Role::ComboBox,
            Role::MenuItem,
        ] {
            let node = NodeBuilder::new(role);
            assert!(
                node_traits(&node) & unsafe { UIAccessibilityTraitButton } != 0,
                "role {role:?}",
            );
        }
    }

    #[test]
    fn traits_toggled_true_and_mixed_set_toggle_button() {
        for toggled in [Toggled::True, Toggled::Mixed] {
            let mut node = NodeBuilder::new(Role::CheckBox);
            node.set_toggled(toggled);
            assert!(
                node_traits(&node) & unsafe { UIAccessibilityTraitToggleButton } != 0,
                "toggled {toggled:?}",
            );
        }
    }

    #[test]
    fn traits_link() {
        let node = NodeBuilder::new(Role::Link);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitLink } != 0);
    }

    #[test]
    fn traits_image() {
        let node = NodeBuilder::new(Role::Image);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitImage } != 0);
    }

    #[test]
    fn traits_label() {
        let node = NodeBuilder::new(Role::Label);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitStaticText } != 0);
    }

    #[test]
    fn traits_heading() {
        let node = NodeBuilder::new(Role::Heading);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitHeader } != 0);
    }

    /// An h1 (`aria_level(1)`) is AccessKit's level 0 (docs/a11y-core.md, one level rule): still a header.
    #[test]
    fn traits_heading_first_level() {
        let mut node = NodeBuilder::new(Role::Heading);
        node.set_level(0);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitHeader } != 0);
    }

    #[test]
    fn traits_slider() {
        let node = NodeBuilder::new(Role::Slider);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitAdjustable } != 0);
    }

    #[test]
    fn traits_spin_button() {
        let node = NodeBuilder::new(Role::SpinButton);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitAdjustable } != 0);
    }

    #[test]
    fn traits_search_input() {
        let node = NodeBuilder::new(Role::SearchInput);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitSearchField } != 0);
    }

    #[test]
    fn traits_disabled() {
        let mut node = NodeBuilder::new(Role::Button);
        node.set_disabled();
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitNotEnabled } != 0);
    }

    #[test]
    fn traits_selected() {
        let mut node = NodeBuilder::new(Role::Tab);
        node.set_selected(true);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitSelected } != 0);
    }

    #[test]
    fn traits_selected_false_does_not_set_selected() {
        let mut node = NodeBuilder::new(Role::Tab);
        node.set_selected(false);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitSelected } == 0);
    }

    #[test]
    fn traits_plain_button_has_no_modifiers() {
        let node = NodeBuilder::new(Role::Button);
        let t = node_traits(&node);
        assert!(t & unsafe { UIAccessibilityTraitButton } != 0);
        assert!(t & unsafe { UIAccessibilityTraitNotEnabled } == 0);
        assert!(t & unsafe { UIAccessibilityTraitSelected } == 0);
        assert!(t & unsafe { UIAccessibilityTraitToggleButton } == 0);
        assert!(t & unsafe { UIAccessibilityTraitUpdatesFrequently } == 0);
        assert!(t & unsafe { UIAccessibilityTraitAllowsDirectInteraction } == 0);
    }

    #[test]
    fn traits_disabled_and_selected_accumulate() {
        let mut node = NodeBuilder::new(Role::Button);
        node.set_disabled();
        node.set_selected(true);
        let t = node_traits(&node);
        assert!(t & unsafe { UIAccessibilityTraitButton } != 0);
        assert!(t & unsafe { UIAccessibilityTraitNotEnabled } != 0);
        assert!(t & unsafe { UIAccessibilityTraitSelected } != 0);
    }

    #[test]
    fn traits_live_region() {
        let mut node = NodeBuilder::new(Role::Label);
        node.set_live(Live::Polite);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitUpdatesFrequently } != 0);
    }

    #[test]
    fn traits_live_off_not_updating() {
        let mut node = NodeBuilder::new(Role::Label);
        node.set_live(Live::Off);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitUpdatesFrequently } == 0);
    }

    #[test]
    fn traits_progress_indicator_updates_frequently() {
        let node = NodeBuilder::new(Role::ProgressIndicator);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitUpdatesFrequently } != 0);
    }

    #[test]
    fn traits_combined() {
        let mut node = NodeBuilder::new(Role::CheckBox);
        node.set_toggled(Toggled::False);
        node.set_disabled();
        let t = node_traits(&node);
        assert!(t & unsafe { UIAccessibilityTraitButton } != 0);
        assert!(t & unsafe { UIAccessibilityTraitToggleButton } != 0);
        assert!(t & unsafe { UIAccessibilityTraitNotEnabled } != 0);
    }

    #[test]
    fn traits_touch_transparent() {
        let mut node = NodeBuilder::new(Role::Image);
        node.set_touch_transparent();
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitAllowsDirectInteraction } != 0);
    }

    #[test]
    fn traits_none_for_group() {
        let node = NodeBuilder::new(Role::Group);
        assert_eq!(node_traits(&node), unsafe { UIAccessibilityTraitNone });
    }

    // ---- container_type ----

    #[test]
    fn container_type_data_table_roles() {
        for role in [Role::Table, Role::Grid, Role::TreeGrid, Role::ListGrid] {
            let node = NodeBuilder::new(role);
            assert_eq!(
                node_container_type(&node),
                UIAccessibilityContainerType::DataTable,
                "role {role:?}",
            );
        }
    }

    #[test]
    fn container_type_list_roles() {
        for role in [Role::List, Role::ListBox, Role::DescriptionList, Role::Tree] {
            let node = NodeBuilder::new(role);
            assert_eq!(
                node_container_type(&node),
                UIAccessibilityContainerType::List,
                "role {role:?}",
            );
        }
    }

    #[test]
    fn container_type_landmark_roles() {
        for role in [
            Role::Article,
            Role::Banner,
            Role::Complementary,
            Role::ContentInfo,
            Role::Footer,
            Role::Form,
            Role::Main,
            Role::Navigation,
            Role::Region,
            Role::Search,
        ] {
            let node = NodeBuilder::new(role);
            assert_eq!(
                node_container_type(&node),
                UIAccessibilityContainerType::Landmark,
                "role {role:?}",
            );
        }
    }

    #[test]
    fn container_type_semantic_group_for_group() {
        let node = NodeBuilder::new(Role::Group);
        assert_eq!(
            node_container_type(&node),
            UIAccessibilityContainerType::SemanticGroup,
        );
    }

    #[test]
    fn container_type_none_for_button() {
        let node = NodeBuilder::new(Role::Button);
        assert_eq!(
            node_container_type(&node),
            UIAccessibilityContainerType::None,
        );
    }

    // ---- frame_source ----

    fn node_frame_source(nodes: Vec<(NodeId, NodeBuilder)>, target: NodeId) -> FrameSource {
        let tree = build_tree(nodes);
        let state = tree.state();
        let node = state
            .node_by_tree_local_id(target, TreeId::ROOT)
            .expect("the test tree holds the node");
        NodeWrapper(&node).frame_source()
    }

    #[test]
    fn frame_source_uses_bounding_box_when_present() {
        let mut node = NodeBuilder::new(Role::Button);
        node.set_bounds(Rect {
            x0: 1.0,
            y0: 2.0,
            x1: 3.0,
            y1: 4.0,
        });
        assert_eq!(
            node_frame_source(vec![(ROOT_ID, node)], ROOT_ID),
            FrameSource::Rect(Rect {
                x0: 1.0,
                y0: 2.0,
                x1: 3.0,
                y1: 4.0,
            }),
        );
    }

    #[test]
    fn frame_source_root_without_bounds_uses_view_bounds() {
        let node = NodeBuilder::new(Role::Window);
        assert_eq!(
            node_frame_source(vec![(ROOT_ID, node)], ROOT_ID),
            FrameSource::ViewBounds,
        );
    }

    #[test]
    fn frame_source_non_root_without_bounds_is_zero() {
        const CHILD_ID: NodeId = NodeId(1);
        let mut root = NodeBuilder::new(Role::Window);
        root.set_children(vec![CHILD_ID]);
        let child = NodeBuilder::new(Role::Button);
        assert_eq!(
            node_frame_source(vec![(ROOT_ID, root), (CHILD_ID, child)], CHILD_ID),
            FrameSource::Zero,
        );
    }

    #[test]
    fn frame_source_bounding_box_takes_priority_on_root() {
        let mut node = NodeBuilder::new(Role::Window);
        node.set_bounds(Rect {
            x0: 0.0,
            y0: 0.0,
            x1: 10.0,
            y1: 10.0,
        });
        assert!(matches!(
            node_frame_source(vec![(ROOT_ID, node)], ROOT_ID),
            FrameSource::Rect(_),
        ));
    }
}
