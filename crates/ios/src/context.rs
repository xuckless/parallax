// Ported from AccessKit/accesskit platforms/ios/src/context.rs @ accesskit_ios-v0.1.2 (c88605b9), moved to objc2 0.6.
// Parallax additions: `Embedded` (the views GPUI's window shows alongside the tree), `Context::filter`,
// `native_view` and `element`, and the text input kind in `get_or_create_platform_node`; Flutter's
// `SemanticsObjectContainer` (container.rs): `platform_containers`, `listed`, `container_of_child`.
// Copyright 2026 The AccessKit Authors. MIT OR Apache-2.0, see third_party/accesskit/ and third_party/accesskit/PORTED.md.

// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use accesskit::{ActionHandler, ActionRequest, TreeId};
use accesskit_consumer::{FilterResult, FullNodeId, NodeRef, Tree};
use hashbrown::HashMap;
// objc2 0.6 renamed `WeakId` to `Weak`; the alias keeps AccessKit's name, apart from `std::rc::Weak`.
use objc2::{
    MainThreadMarker,
    rc::{Retained, Weak as WeakId},
    runtime::AnyObject,
};
use objc2_foundation::NSObject;
use objc2_ui_kit::UIView;
use std::fmt::Debug;
use std::{cell::RefCell, rc::Rc};

use crate::{
    container::NodeContainer,
    filters::{Exposure, exposure, filter},
    node::PlatformNode,
    text_input::InactiveTextInput,
};

/// Parallax: the views GPUI's window shows alongside its tree, shared by every context an adapter makes.
pub(crate) struct Embedded {
    /// The view UIKit's text input talks to: a focused text field's element edits through it (text_input.rs).
    pub(crate) text_input_view: RefCell<Option<WeakId<UIView>>>,
    /// An unfocused text field's stand-in (Flutter's `FlutterInactiveTextInput`), given the field's value each time.
    pub(crate) inactive_text_input: Retained<InactiveTextInput>,
    /// Each native view's container, at its placeholder node in the root tree (Flutter's
    /// `FlutterPlatformViewSemanticsContainer`: the view stands where the node would).
    pub(crate) native_views: RefCell<Vec<(accesskit::NodeId, Retained<UIView>)>>,
}

impl Embedded {
    pub(crate) fn new(mtm: MainThreadMarker) -> Rc<Self> {
        Rc::new(Self {
            text_input_view: RefCell::new(None),
            inactive_text_input: InactiveTextInput::new(mtm),
            native_views: RefCell::new(Vec::new()),
        })
    }
}

pub(crate) trait ActionHandlerNoMut {
    fn do_action(&self, request: ActionRequest);
}

pub(crate) struct ActionHandlerWrapper<H: ActionHandler>(RefCell<H>);

impl<H: 'static + ActionHandler> ActionHandlerWrapper<H> {
    pub(crate) fn new(inner: H) -> Self {
        Self(RefCell::new(inner))
    }
}

impl<H: ActionHandler> ActionHandlerNoMut for ActionHandlerWrapper<H> {
    fn do_action(&self, request: ActionRequest) {
        self.0.borrow_mut().do_action(request)
    }
}

pub(crate) struct Context {
    pub(crate) view: WeakId<UIView>,
    pub(crate) tree: RefCell<Tree>,
    pub(crate) action_handler: Rc<dyn ActionHandlerNoMut>,
    platform_nodes: RefCell<HashMap<FullNodeId, Retained<PlatformNode>>>,
    /// Parallax: the container of each node shown beside its children (container.rs).
    platform_containers: RefCell<HashMap<FullNodeId, Retained<NodeContainer>>>,
    pub(crate) platform_focus: RefCell<Option<FullNodeId>>,
    pub(crate) mtm: MainThreadMarker,
    pub(crate) embedded: Rc<Embedded>,
}

impl Debug for Context {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Context")
            .field("view", &self.view)
            .field("tree", &self.tree)
            .field("action_handler", &"ActionHandler")
            .field("platform_nodes", &self.platform_nodes)
            .field("platform_focus", &self.platform_focus)
            .field("mtm", &self.mtm)
            .finish()
    }
}

impl Context {
    pub(crate) fn new(
        view: WeakId<UIView>,
        tree: Tree,
        action_handler: Rc<dyn ActionHandlerNoMut>,
        mtm: MainThreadMarker,
        embedded: Rc<Embedded>,
    ) -> Rc<Self> {
        Rc::new(Self {
            view,
            tree: RefCell::new(tree),
            action_handler,
            platform_nodes: RefCell::new(HashMap::new()),
            platform_containers: RefCell::new(HashMap::new()),
            platform_focus: RefCell::new(None),
            mtm,
            embedded,
        })
    }

    pub(crate) fn get_or_create_platform_node(
        self: &Rc<Self>,
        id: FullNodeId,
    ) -> Option<Retained<PlatformNode>> {
        // Parallax: a text field's element is a `UITextInput` (text_input.rs). A node whose role changed between
        // text field and not gets a new element of the other kind.
        let text_input = self
            .tree
            .borrow()
            .state()
            .node_by_id(id)
            .is_some_and(|node| node.is_text_input());
        if let Some(result) = self.platform_nodes.borrow().get(&id)
            && result.is_text_input() == text_input
        {
            return Some(result.clone());
        }

        let result = PlatformNode::new(self, id, text_input)?;
        self.platform_nodes.borrow_mut().insert(id, result.clone());
        Some(result)
    }

    /// Parallax: AccessKit's `filter`, keeping every native view's placeholder (its view is an element).
    pub(crate) fn filter(&self, node: &NodeRef) -> FilterResult {
        match self.native_view(node) {
            Some(_) => FilterResult::Include,
            None => filter(node),
        }
    }

    /// Parallax: the native view's container shown at `node`, if `node` is a placeholder.
    pub(crate) fn native_view(&self, node: &NodeRef) -> Option<Retained<UIView>> {
        let (local_id, tree_id) = node.locate();
        if tree_id != TreeId::ROOT {
            return None;
        }
        let native_views = self.embedded.native_views.borrow();
        let (_, view) = native_views.iter().find(|(id, _)| *id == local_id)?;
        Some(view.clone())
    }

    /// Parallax: the element UIKit gets for `node` among its parent's elements: the native view at a placeholder,
    /// else the node's own element.
    pub(crate) fn element(self: &Rc<Self>, node: &NodeRef) -> Option<Retained<NSObject>> {
        match self.native_view(node) {
            Some(view) => Some(Retained::into_super(Retained::into_super(view))),
            None => self
                .get_or_create_platform_node(node.id())
                .map(PlatformNode::into_ns_object),
        }
    }

    /// Parallax: what stands for `node` among its parent's elements (Flutter's `accessibilityElementAtIndex:`): its
    /// container when it is an element beside its children, else `element`.
    pub(crate) fn listed(self: &Rc<Self>, node: &NodeRef) -> Option<Retained<NSObject>> {
        if self.native_view(node).is_some() || exposure(node) != Exposure::ElementAndChildren {
            return self.element(node);
        }
        if let Some(container) = self.platform_containers.borrow().get(&node.id()) {
            return Some(NodeContainer::into_ns_object(container.clone()));
        }
        let container = NodeContainer::new(self, node.id())?;
        self.platform_containers
            .borrow_mut()
            .insert(node.id(), container.clone());
        Some(NodeContainer::into_ns_object(container))
    }

    /// Parallax: the `accessibilityContainer` of what stands for node `id` (Flutter's `SemanticsObject` and
    /// `SemanticsObjectContainer` getters): the object that lists it, i.e. the container of a parent shown beside
    /// its children, else the parent's element, or the view at the root.
    pub(crate) fn container_of_child(
        self: &Rc<Self>,
        id: FullNodeId,
    ) -> Option<Retained<AnyObject>> {
        let tree = self.tree.borrow();
        let node = tree.state().node_by_id(id)?;
        match node.filtered_parent(&|node: &NodeRef| self.filter(node)) {
            Some(parent) => self.listed(&parent).map(Retained::into_super),
            None => {
                let view = self.view.load()?;
                Some(Retained::into_super(Retained::into_super(
                    Retained::into_super(view),
                )))
            }
        }
    }

    pub(crate) fn remove_platform_node(&self, id: FullNodeId) -> Option<Retained<PlatformNode>> {
        self.platform_containers.borrow_mut().remove(&id);
        let mut platform_nodes = self.platform_nodes.borrow_mut();
        platform_nodes.remove(&id)
    }

    pub(crate) fn do_action(&self, request: ActionRequest) {
        self.action_handler.do_action(request);
    }
}
