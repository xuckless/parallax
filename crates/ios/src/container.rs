// Ported from flutter/flutter engine/src/flutter/shell/platform/darwin/ios/framework/Source/SemanticsObject.mm
// (`SemanticsObjectContainer`, and `SemanticsObject`'s `accessibilityContainer`) @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.
// Dropped: `accessibilityElementCount` / `accessibilityElementAtIndex:` / `indexOfAccessibilityElement:` (one
// `accessibilityElements` array, as AccessKit's elements answer); the frame is the view's, not the screen's.

//! The container VoiceOver walks for a node that is an element and has children it must reach (filters.rs,
//! `Exposure::ElementAndChildren`: a select with a Clear button, a toast with a close button). It stands at the
//! node's place among its parent's elements and holds the node's own element first, then the children
//! (`Context::listed`). Every other node keeps AccessKit's rule: an element hides its children, a container is no
//! element.

use accesskit_consumer::{FullNodeId, NodeRef};
use objc2::{
    DefinedClass, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool},
};
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol};
use objc2_ui_kit::{UIAccessibilityElement, UIAccessibilityScrollDirection, UIResponder};
use std::rc::{Rc, Weak};

use crate::{context::Context, util::to_screen_rect};

#[derive(Debug)]
pub(crate) struct NodeContainerIvars {
    context: Weak<Context>,
    node_id: FullNodeId,
}

define_class!(
    // SAFETY: UIAccessibilityElement has no subclassing requirements; the class has no `Drop`.
    #[unsafe(super(UIAccessibilityElement, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ParallaxAccessKitNodeContainer"]
    #[ivars = NodeContainerIvars]
    #[derive(Debug)]
    pub(crate) struct NodeContainer;

    unsafe impl NSObjectProtocol for NodeContainer {}

    #[allow(non_snake_case)]
    impl NodeContainer {
        #[unsafe(method(isAccessibilityElement))]
        fn is_element(&self) -> bool {
            false
        }

        // Flutter's `accessibilityElementAtIndex:`: the node's element at 0, then each child as its parent lists it.
        #[unsafe(method_id(accessibilityElements))]
        fn elements(&self) -> Option<Retained<NSArray<NSObject>>> {
            self.resolve(|node, context| {
                let elements: Vec<Retained<NSObject>> = context
                    .element(node)
                    .into_iter()
                    .chain(
                        node.filtered_children(|child| context.filter(child))
                            .filter_map(|child| context.listed(&child)),
                    )
                    .collect();
                Some(NSArray::from_retained_slice(&elements))
            })
        }

        // Flutter covers the whole screen, so a child drawn outside its parent stays reachable; GPUI's view is the
        // window's content.
        #[unsafe(method(accessibilityFrame))]
        fn frame(&self) -> CGRect {
            self.ivars()
                .context
                .upgrade()
                .and_then(|context| context.view.load())
                .map(|view| to_screen_rect(&view, view.bounds()))
                .unwrap_or(CGRect::ZERO)
        }

        #[unsafe(method_id(accessibilityContainer))]
        fn container(&self) -> Option<Retained<AnyObject>> {
            self.resolve(|node, context| context.container_of_child(node.id()))
        }

        // As PlatformNode's: the container is computed in the getter, never the init-time placeholder.
        #[unsafe(method(setAccessibilityContainer:))]
        fn set_container(&self, _container: Option<&AnyObject>) {}

        #[unsafe(method(accessibilityScroll:))]
        fn scroll(&self, direction: UIAccessibilityScrollDirection) -> Bool {
            match self.resolve(|node, context| context.get_or_create_platform_node(node.id())) {
                // SAFETY: PlatformNode answers `accessibilityScroll:` (node.rs) with a BOOL.
                Some(element) => unsafe { msg_send![&*element, accessibilityScroll: direction] },
                None => Bool::NO,
            }
        }
    }
);

impl NodeContainer {
    pub(crate) fn new(context: &Rc<Context>, node_id: FullNodeId) -> Option<Retained<Self>> {
        let view = context.view.load()?;
        let placeholder = Retained::into_super(Retained::into_super(Retained::into_super(view)));
        let this = Self::alloc(context.mtm).set_ivars(NodeContainerIvars {
            context: Rc::downgrade(context),
            node_id,
        });
        // SAFETY: `initWithAccessibilityContainer:` is UIAccessibilityElement's designated initializer, given a view
        // (as PlatformNode::new); the real container comes from the getter above.
        Some(unsafe { msg_send![super(this), initWithAccessibilityContainer: &*placeholder] })
    }

    /// Runs `f` on the node under the tree's borrow; `None` once the adapter or the node is gone.
    fn resolve<T>(&self, f: impl FnOnce(&NodeRef, &Rc<Context>) -> Option<T>) -> Option<T> {
        let context = self.ivars().context.upgrade()?;
        let tree = context.tree.borrow();
        let node = tree.state().node_by_id(self.ivars().node_id)?;
        f(&node, &context)
    }

    pub(crate) fn into_ns_object(this: Retained<Self>) -> Retained<NSObject> {
        Retained::into_super(Retained::into_super(Retained::into_super(this)))
    }
}
