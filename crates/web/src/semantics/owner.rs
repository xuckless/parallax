// `Owner` is ported from flutter/flutter engine/src/flutter/lib/web_ui/lib/src/engine/semantics/semantics.dart
// (`EngineSemanticsOwner`: `updateSemantics`, `_attachObject`, `_detachObject`, `_finalizeTree`, `reset`; and
// `SemanticsObject._updateRole`, `updateChildren`, `recomputeChildrenAdjustment`, `updateChildrenPositionAndSize`,
// `_visitDepthFirstInTraversalOrderCanSkipSubtree`; scrollable.dart's `_recomputeScrollPosition` and post-update
// scroll sync) @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors. BSD-3-Clause,
// see third_party/flutter/LICENSE.

//! The semantics tree's update loop: each update's nodes update themselves and their roles, then their children
//! (attached, detached, reordered), then positions; nodes no longer reachable are removed; then the post-update
//! work (focus, span sizes, scroll positions, owned nodes) runs, once every node is in place.
//!
//! Dropped: hot restart, the multi-view view id, the debug consistency checks, `identifiersToIds` (only
//! `controlsNodes` reads it, and GPUI resolves `controls` to node ids itself, patch 0109).
//!
//! Added: the platform views (which nodes are native views' placeholders, as the platform window says before each
//! update, patch 0086) and the root's size (GPUI's root node has no bounds: the root element takes the window's).

use super::accessibility::AccessibilityAnnouncements;
use super::behaviors::FocusRequest;
use super::children::plan_children;
use super::dom::DomIds;
use super::dom::{append, set_attribute};
use super::label::{SizedSpanResize, update_sizes};
use super::node::{ActionTarget, PlatformView, Rect, SemanticsAction, SemanticsNodeUpdate};
use super::object::{Field, SemanticsObject, children_adjustment};
use super::role::{EngineSemanticsRole, get_engine_semantics_role};
use super::roles::SemanticRole;
use super::text_field::{ActivateTextField, SemanticsTextEditingStrategy};
use gpui::accesskit::{ActionData, ActionRequest, NodeId};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};
use wasm_bindgen::JsCast;

/// What DOM events need from outside the tree: where actions go, the announcements, the IME mirror text fields
/// edit in, and the browser's OS.
pub struct Env {
    send: Box<dyn Fn(ActionRequest)>,
    pub announcements: Option<AccessibilityAnnouncements>,
    pub text_editing: Option<SemanticsTextEditingStrategy>,
    /// VoiceOver needs `left: 0; top: 0` set explicitly on untransformed elements (macOS and iOS browsers).
    pub is_mac_or_ios: bool,
    /// The window's element ids.
    pub(crate) ids: DomIds,
}

impl Env {
    pub fn new(
        send: Box<dyn Fn(ActionRequest)>,
        announcements: Option<AccessibilityAnnouncements>,
        text_editing: Option<SemanticsTextEditingStrategy>,
        is_mac_or_ios: bool,
    ) -> Self {
        Self::for_window(
            send,
            announcements,
            text_editing,
            is_mac_or_ios,
            DomIds::unscoped(),
        )
    }

    /// An environment for one of a page's windows, whose element ids name it.
    pub fn for_window(
        send: Box<dyn Fn(ActionRequest)>,
        announcements: Option<AccessibilityAnnouncements>,
        text_editing: Option<SemanticsTextEditingStrategy>,
        is_mac_or_ios: bool,
        ids: DomIds,
    ) -> Self {
        Self {
            send,
            announcements,
            text_editing,
            is_mac_or_ios,
            ids,
        }
    }

    /// `EnginePlatformDispatcher.invokeOnSemanticsAction`: the action as GPUI's AccessKit request.
    pub fn invoke_on_semantics_action(
        &self,
        target: ActionTarget,
        action: SemanticsAction,
        data: Option<ActionData>,
    ) {
        let Some(action) = action.accesskit() else {
            return log::warn!("semantics: {action:?} has no AccessKit action");
        };
        (self.send)(ActionRequest {
            action,
            target_tree: target.tree,
            target_node: target.node,
            data,
        });
    }
}

/// Work that waits until every node of an update is in place (Flutter's `addOneTimePostUpdateCallback`).
pub enum PostUpdate {
    Focus(FocusRequest),
    /// Measure and scale the queued sized spans, all at once (`_updateSizes`).
    UpdateSizes,
    /// Scroll a scrollable to its node's position and place its children.
    ScrollableSync(NodeId),
    /// Point `aria-owns` at the owned nodes' elements (and a platform view's element).
    Owns(NodeId),
    /// A route just created focuses its first node that takes focus, unless a node requested focus.
    RouteDefaultFocus(NodeId),
    /// A menu container `aria-owns` its menu items.
    MenuOwns(NodeId),
    /// An unlabelled container inside a menu is `role="none"`.
    MenuRole(NodeId),
    /// The IME mirror edits a text field that has focus.
    ActivateTextField(ActivateTextField),
}

/// What a role's update reaches outside its node.
pub struct UpdateCx<'a> {
    pub document: &'a web_sys::Document,
    pub env: &'a Rc<Env>,
    pub owner: &'a Weak<RefCell<Owner>>,
    pub post: &'a mut Vec<PostUpdate>,
    size_queue: &'a mut Vec<SizedSpanResize>,
    has_node_requesting_focus: &'a mut bool,
}

impl UpdateCx<'_> {
    /// Declares that a semantics node will explicitly request focus. This prevents others, dialogs in particular,
    /// from requesting autofocus, as focus can only be taken by one element. Explicit focus has higher precedence
    /// than autofocus.
    pub fn will_request_focus(&mut self) {
        *self.has_node_requesting_focus = true;
    }

    pub fn queue_size_update(&mut self, resize: SizedSpanResize) {
        if self.size_queue.is_empty() {
            self.post.push(PostUpdate::UpdateSizes);
        }
        self.size_queue.push(resize);
    }
}

/// The semantics tree of one window, and the host element it lives in.
pub struct Owner {
    document: web_sys::Document,
    /// The permanent element that hosts the semantics tree; its only child is the root's element.
    semantics_host: web_sys::HtmlElement,
    root_id: Option<NodeId>,
    root_element: Option<web_sys::HtmlElement>,
    tree: HashMap<NodeId, SemanticsObject>,
    /// Child → the parent it was attached to this update. Attachments take precedence over detachments.
    attachments: HashMap<NodeId, NodeId>,
    /// Objects detached this update: removed for good unless reattached.
    detachments: Vec<NodeId>,
    post_update: Vec<PostUpdate>,
    size_queue: Vec<SizedSpanResize>,
    /// Whether a node will explicitly request focus in this update (reset after it).
    has_node_requesting_focus: bool,
    /// The placeholders of the window's native views (with no grafted tree), as the platform window last said.
    platform_views: HashMap<NodeId, PlatformView>,
    /// The root node's rect when GPUI gives it none: the window's.
    window_rect: Rect,
    env: Rc<Env>,
    this: Weak<RefCell<Owner>>,
}

impl Owner {
    pub fn new(
        document: web_sys::Document,
        semantics_host: web_sys::HtmlElement,
        env: Rc<Env>,
    ) -> Rc<RefCell<Self>> {
        Rc::new_cyclic(|this| {
            RefCell::new(Self {
                document,
                semantics_host,
                root_id: None,
                root_element: None,
                tree: HashMap::new(),
                attachments: HashMap::new(),
                detachments: Vec::new(),
                post_update: Vec::new(),
                size_queue: Vec::new(),
                has_node_requesting_focus: false,
                platform_views: HashMap::new(),
                window_rect: Rect::default(),
                env,
                this: this.clone(),
            })
        })
    }

    pub fn semantics_host(&self) -> &web_sys::HtmlElement {
        &self.semantics_host
    }

    /// The object with `id`, for tests.
    pub fn object(&self, id: NodeId) -> Option<&SemanticsObject> {
        self.tree.get(&id)
    }

    /// How many nodes the tree has, for tests.
    pub fn node_count(&self) -> usize {
        self.tree.len()
    }

    /// The native views' placeholders from now on; returns the nodes that became or stopped being one, which the
    /// next update must include.
    pub fn set_platform_views(&mut self, views: HashMap<NodeId, PlatformView>) -> Vec<NodeId> {
        let old = std::mem::replace(&mut self.platform_views, views);
        let changed =
            |id: &NodeId, a: &HashMap<NodeId, PlatformView>, b: &HashMap<NodeId, PlatformView>| {
                a.get(id) != b.get(id)
            };
        let mut ids: Vec<NodeId> = old
            .keys()
            .chain(self.platform_views.keys())
            .filter(|id| changed(id, &old, &self.platform_views))
            .copied()
            .collect();
        ids.sort_by_key(|id| id.0);
        ids.dedup();
        ids
    }

    /// The window's size, the root's rect when GPUI gives it none; returns whether it changed.
    pub fn set_window_size(&mut self, width: f64, height: f64) -> bool {
        let rect = Rect {
            left: 0.0,
            top: 0.0,
            right: width,
            bottom: height,
        };
        std::mem::replace(&mut self.window_rect, rect) != rect
    }

    /// Updates the semantics tree from `updates` (each a node whose fields changed), `root_id` being the tree's root.
    pub fn update_semantics(&mut self, root_id: NodeId, updates: Vec<SemanticsNodeUpdate>) {
        if let Some(old_root) = self.root_id
            && old_root != root_id
        {
            self.detachments.push(old_root);
            if let Some(old_element) = self.root_element.take() {
                old_element.remove();
            }
        }
        self.root_id = Some(root_id);
        let ids: Vec<NodeId> = updates.iter().map(|update| update.id).collect();
        // First, update each object's information about itself. This information is later used to fix the
        // parent-child and sibling relationships between objects.
        for mut update in updates {
            let id = update.id;
            update.platform_view = self.platform_views.get(&id).cloned();
            if id == root_id && update.rect == Rect::default() {
                update.rect = self.window_rect;
            }
            self.tree
                .entry(id)
                .or_insert_with(|| SemanticsObject::new(id))
                .update_fields(update);
            self.update_role(id);
        }
        // Second, fix the tree structure. This is moved out into its own loop, because each object's own
        // information must be updated first.
        let mut nodes_with_dirty_positions_and_sizes = Vec::new();
        for id in &ids {
            self.update_children(*id);
            let Some(object) = self.tree.get_mut(id) else {
                continue;
            };
            let dirty = object.dirty;
            object.dirty = Default::default();
            if dirty.is(Field::Rect) || dirty.is(Field::ScrollPosition) || dirty.is(Field::Children)
            {
                nodes_with_dirty_positions_and_sizes.push(*id);
                self.recompute_children_adjustment(*id, &mut nodes_with_dirty_positions_and_sizes);
            }
        }
        let unique: HashSet<NodeId> = nodes_with_dirty_positions_and_sizes
            .iter()
            .copied()
            .collect();
        for id in unique {
            self.recompute_position_and_size(id);
        }
        if self.root_element.is_none()
            && let Some(element) = self.tree.get(&root_id).and_then(SemanticsObject::element)
        {
            append(&self.semantics_host, element);
            self.root_element = Some(element.clone());
        }
        self.finalize_tree();
    }

    /// `_updateRole`: detects the role that this semantics object corresponds to and asks it to update the DOM.
    fn update_role(&mut self, id: NodeId) {
        let is_root = self.root_id == Some(id);
        let Self {
            document,
            tree,
            env,
            this,
            post_update,
            size_queue,
            has_node_requesting_focus,
            ..
        } = self;
        let Some(object) = tree.get_mut(&id) else {
            return;
        };
        let mut cx = UpdateCx {
            document,
            env,
            owner: this,
            post: post_update,
            size_queue,
            has_node_requesting_focus,
        };
        let kind = get_engine_semantics_role(&object.node);
        if let Some(role) = &mut object.role {
            if role.kind.engine_role() == kind {
                // Already has a role assigned and the role is the same as before, so simply perform an update.
                role.update(&object.node, object.dirty, &mut cx);
                return;
            }
            // Role changed. This should be avoided as much as possible, but the web engine will attempt a best
            // with the switch by cleaning old ARIA role data and start anew.
            role.dispose(id, env);
        }
        let previous = object.role.take();
        let previously_focused = document.active_element();
        let had_subtree_focus = match (&previously_focused, &previous) {
            (Some(focused), Some(previous)) => previous.element.contains(Some(focused)),
            _ => false,
        };
        let Some(mut role) = SemanticRole::new(kind, &object.node, is_root, &mut cx) else {
            if let Some(previous) = previous {
                previous.element.remove();
                if self.root_element.as_ref() == Some(&previous.element) {
                    self.root_element = None;
                }
            }
            return;
        };
        // A new role takes every field as changed.
        role.update(&object.node, super::object::Dirty::ALL, &mut cx);
        // Reparent element.
        if let Some(previous) = previous {
            if let Some(parent) = previous.element.parent_node() {
                parent
                    .insert_before(&role.element, Some(&previous.element))
                    .ok();
            }
            let children = object.current_children_in_render_order.clone();
            for child in &children {
                if let Some(child_element) = tree.get(child).and_then(SemanticsObject::element) {
                    append(&role.element, child_element);
                }
            }
            previous.element.remove();
            if self.root_element.as_ref() == Some(&previous.element) {
                self.root_element = Some(role.element.clone());
            }
            if had_subtree_focus && let Some(focused) = previously_focused {
                let target = match role.element.contains(Some(&focused)) {
                    true => focused.dyn_into::<web_sys::HtmlElement>().ok(),
                    false => Some(role.element.clone()),
                };
                if let Some(target) = target {
                    super::dom::focus_without_scroll(&target);
                }
            }
        }
        if let Some(object) = self.tree.get_mut(&id) {
            object.role = Some(role);
        }
    }

    /// Updates direct children of this node, in traversal order (the accessibility traversal is the DOM order of
    /// elements); hit-test order is the inverse z-index (the same list in AccessKit).
    fn update_children(&mut self, id: NodeId) {
        let Some(object) = self.tree.get(&id) else {
            return;
        };
        let next: Vec<NodeId> = object
            .node
            .children
            .iter()
            .copied()
            .filter(|child| self.tree.contains_key(child))
            .collect();
        let plan = plan_children(&object.current_children_in_render_order, &next);
        let Some(element) = object.element().cloned() else {
            return;
        };
        // The z-index determines hit testing; invert it because hit-test order is inverted with respect to paint
        // order.
        if next.len() > 1 {
            for (i, child) in next.iter().enumerate() {
                if let Some(child_element) = self.tree.get(child).and_then(SemanticsObject::element)
                {
                    super::dom::set_style(child_element, "z-index", &(next.len() - i).to_string());
                }
            }
        }
        self.detachments.extend(plan.detach);
        for (child, before) in plan.insert {
            let child_element = self
                .tree
                .get(&child)
                .and_then(SemanticsObject::element)
                .cloned();
            let before_element = before
                .and_then(|before| self.tree.get(&before))
                .and_then(SemanticsObject::element);
            if let Some(child_element) = child_element {
                element
                    .insert_before(&child_element, before_element.map(|e| e.as_ref()))
                    .ok();
            }
            self.attach_object(id, child);
        }
        if let Some(object) = self.tree.get_mut(&id) {
            object.current_children_in_render_order = next;
        }
    }

    /// Declares that `child` must be attached to `parent`.
    fn attach_object(&mut self, parent: NodeId, child: NodeId) {
        if let Some(object) = self.tree.get_mut(&child) {
            object.parent = Some(parent);
        }
        self.attachments.insert(child, parent);
    }

    /// If this element has children, computes the parent adjustment for each child.
    fn recompute_children_adjustment(&mut self, id: NodeId, dirty_nodes: &mut Vec<NodeId>) {
        let Some(object) = self.tree.get(&id) else {
            return;
        };
        let adjustment = children_adjustment(&object.node, object.scroll_adjustment);
        let children = object.node.children.clone();
        for child in children {
            if let Some(child_object) = self.tree.get_mut(&child)
                && child_object.adjustment_from_parent != adjustment
            {
                child_object.adjustment_from_parent = adjustment;
                dirty_nodes.push(child);
            }
        }
    }

    fn recompute_position_and_size(&self, id: NodeId) {
        if let Some(object) = self.tree.get(&id) {
            object.recompute_position_and_size(self.env.is_mac_or_ios);
        }
    }

    /// Computes the size and position of children.
    fn update_children_position_and_size(&mut self, id: NodeId) {
        let mut dirty_nodes = Vec::new();
        self.recompute_children_adjustment(id, &mut dirty_nodes);
        for node in dirty_nodes {
            self.recompute_position_and_size(node);
        }
    }

    /// Reconciles attachments and detachments, and after that runs the post-update work.
    fn finalize_tree(&mut self) {
        // Collect all nodes that need to be permanently removed, i.e. nodes that were detached from their parent,
        // but not reattached to another parent.
        let mut removals = Vec::new();
        for detachment_root in std::mem::take(&mut self.detachments) {
            // A detached node may or may not have some of its descendants reattached elsewhere. Walk the descendant
            // tree and find all descendants that were *NOT* reattached to a parent.
            let mut stack = vec![detachment_root];
            while let Some(node) = stack.pop() {
                if self.attachments.contains_key(&node) || removals.contains(&node) {
                    // Reparented: its subtree goes with it.
                    continue;
                }
                removals.push(node);
                if let Some(object) = self.tree.get(&node) {
                    stack.extend(object.node.children.iter().rev());
                }
            }
        }
        // Parallax: DOM focus inside a removed element (a closed dialog's button, a deleted row) would fall to
        // <body>, where no key reaches GPUI's listeners; it goes back to GPUI's IME mirror below, unless the update
        // focuses something else.
        let focused = self.document.active_element();
        let mut focus_removed = false;
        for removal in removals {
            if let Some(mut role) = self
                .tree
                .remove(&removal)
                .and_then(|mut object| object.role.take())
            {
                focus_removed |= role.element.contains(focused.as_ref().map(AsRef::as_ref));
                role.element.remove();
                role.dispose(removal, &self.env);
            }
        }
        self.attachments.clear();
        for job in std::mem::take(&mut self.post_update) {
            match job {
                PostUpdate::Focus(request) => request.run(),
                PostUpdate::UpdateSizes => update_sizes(std::mem::take(&mut self.size_queue)),
                PostUpdate::ScrollableSync(id) => self.scrollable_sync(id),
                PostUpdate::Owns(id) => self.update_owns(id),
                // Case 1: a node requested explicit focus. Nothing extra to do. Case 2: nothing requested
                // explicit focus. Focus on the first descendant.
                PostUpdate::RouteDefaultFocus(id) => {
                    if !self.has_node_requesting_focus {
                        self.set_default_focus(id);
                    }
                }
                PostUpdate::MenuOwns(id) => self.update_menu_item_ids(id),
                PostUpdate::MenuRole(id) => {
                    let has_menu_ancestor = self.has_menu_ancestor(id);
                    if let Some(object) = self.tree.get(&id)
                        && let Some(role) = &object.role
                    {
                        role.update_menu_role(&object.node, has_menu_ancestor);
                    }
                }
                PostUpdate::ActivateTextField(activation) => {
                    if self.tree.contains_key(&activation.id())
                        && let Some(strategy) = &self.env.text_editing
                    {
                        activation.run(strategy);
                    }
                }
            }
        }
        self.has_node_requesting_focus = false;
        let stranded = self
            .document
            .active_element()
            .is_none_or(|active| Some(active) == self.document.body().map(Into::into));
        if focus_removed
            && stranded
            && let Some(text_editing) = &self.env.text_editing
        {
            text_editing.focus_mirror();
        }
        // Last, once every element is in place and placed: custom action buttons follow their node's element.
        for role in self.tree.values().filter_map(|object| object.role.as_ref()) {
            role.place_custom_actions();
        }
    }

    /// `_setDefaultFocus`: visits the route's nodes depth first in traversal order until one takes the focus.
    fn set_default_focus(&self, route: NodeId) {
        let mut stack = vec![route];
        while let Some(id) = stack.pop() {
            let Some(object) = self.tree.get(&id) else {
                continue;
            };
            // A node without a role does not take focus; keep looking.
            if object
                .role
                .as_ref()
                .is_some_and(|role| role.focus_as_route_default(&object.node))
            {
                return;
            }
            stack.extend(object.current_children_in_render_order.iter().rev());
        }
    }

    /// `hasMenuAncestor`: whether any ancestor is a menu or a menu bar.
    fn has_menu_ancestor(&self, id: NodeId) -> bool {
        let mut current = self.tree.get(&id).and_then(|object| object.parent);
        while let Some(parent) = current.and_then(|id| self.tree.get(&id)) {
            if parent
                .role
                .as_ref()
                .is_some_and(|role| role.kind.engine_role().is_menu())
            {
                return true;
            }
            current = parent.parent;
        }
        false
    }

    /// `_updateMenuItemId`: starting from the menu's node, traverses the tree breadth first, collects the descendant
    /// menu items (not looking inside them), and sets `aria-owns` to them.
    fn update_menu_item_ids(&self, menu: NodeId) {
        let Some(element) = self.tree.get(&menu).and_then(SemanticsObject::element) else {
            return;
        };
        let is_menu_item = |object: &SemanticsObject| {
            object.role.as_ref().is_some_and(|role| {
                matches!(
                    role.kind.engine_role(),
                    EngineSemanticsRole::MenuItem
                        | EngineSemanticsRole::MenuItemCheckbox
                        | EngineSemanticsRole::MenuItemRadio
                )
            })
        };
        let mut ids = Vec::new();
        let mut queue: std::collections::VecDeque<NodeId> = self
            .tree
            .get(&menu)
            .map(|object| object.node.children.iter().copied().collect())
            .unwrap_or_default();
        while let Some(child) = queue.pop_front() {
            let Some(object) = self.tree.get(&child) else {
                continue;
            };
            match is_menu_item(object) {
                true => ids.push(self.env.ids.node(child)),
                false => queue.extend(object.node.children.iter().copied()),
            }
        }
        match ids.is_empty() {
            true => super::dom::remove_attribute(element, "aria-owns"),
            false => set_attribute(element, "aria-owns", &ids.join(" ")),
        }
    }

    /// The scrollable's post-update work: scroll the element to the node's position, size the overflow, place the
    /// node and its children.
    fn scrollable_sync(&mut self, id: NodeId) {
        let Some(object) = self.tree.get_mut(&id) else {
            return;
        };
        let Some(role) = &object.role else {
            return;
        };
        let node = &object.node;
        // The overflow element first: the browser clamps a scroll position to the content there is (Flutter scrolls
        // first, so a first update's position is lost).
        role.update_scrollable_state(node);
        if node.is_vertical_scroll_container() || node.is_horizontal_scroll_container() {
            let dom_position = role.dom_scroll_position(node);
            if node.scroll_position as i32 != dom_position {
                role.scroll_to(node);
            }
            if let Some(previous) = role.previous_dom_scroll_position() {
                previous.set(role.dom_scroll_position(node));
            }
        }
        object.scroll_adjustment = role.update_scrollable_state(node);
        self.recompute_position_and_size(id);
        self.update_children_position_and_size(id);
    }

    /// `_recomputeScrollPosition`, on the scrollable's DOM `scroll` event: assistive technology scrolled it, so GPUI
    /// is asked to scroll to the same offset, and the children move with the DOM meanwhile.
    pub fn recompute_scroll_position(&mut self, id: NodeId) {
        let Some(object) = self.tree.get_mut(&id) else {
            return;
        };
        let Some(role) = &object.role else {
            return;
        };
        let node = &object.node;
        if !node.is_vertical_scroll_container() && !node.is_horizontal_scroll_container() {
            return;
        }
        let Some(previous) = role.previous_dom_scroll_position() else {
            return;
        };
        let dom_position = role.dom_scroll_position(node);
        if dom_position == previous.get() {
            return;
        }
        previous.set(dom_position);
        object.scroll_adjustment = role.update_scrollable_state(node);
        let offset = match node.is_vertical_scroll_container() {
            true => gpui::accesskit::Point {
                x: 0.0,
                y: f64::from(dom_position),
            },
            false => gpui::accesskit::Point {
                x: f64::from(dom_position),
                y: 0.0,
            },
        };
        let target = object.node.target;
        self.recompute_position_and_size(id);
        self.update_children_position_and_size(id);
        self.env.invoke_on_semantics_action(
            target,
            SemanticsAction::ScrollToOffset,
            Some(ActionData::SetScrollOffset(offset)),
        );
    }

    /// `aria-owns` from the node's owned ids, those that have elements (Flutter's `_updateTraversalParent`, from the
    /// parent's side), after a platform view's element unless the view is hidden (platform_view.dart: the
    /// traversal order; Safari has no `aria-owns`, webkit 223798, so there the view reads in DOM order).
    fn update_owns(&self, id: NodeId) {
        let Some(object) = self.tree.get(&id) else {
            return;
        };
        let Some(element) = object.element() else {
            return;
        };
        let platform_view = object
            .node
            .platform_view
            .as_ref()
            .filter(|_| !object.node.flags.is_hidden)
            .map(|view| view.dom_id.clone());
        let owned: Vec<String> = platform_view
            .into_iter()
            .chain(
                object
                    .node
                    .owns
                    .iter()
                    .filter(|owned| self.tree.get(owned).is_some_and(|o| o.role.is_some()))
                    .map(|owned| self.env.ids.node(*owned)),
            )
            .collect();
        match owned.is_empty() {
            true => super::dom::remove_attribute(element, "aria-owns"),
            false => set_attribute(element, "aria-owns", &owned.join(" ")),
        }
    }

    /// Removes the semantics tree from the page and collects all resources. The owner remains usable.
    pub fn reset(&mut self) {
        self.detachments = self.tree.keys().copied().collect();
        self.post_update.clear();
        self.finalize_tree();
        if let Some(root) = self.root_element.take() {
            root.remove();
        }
        self.tree.clear();
        self.root_id = None;
        self.size_queue.clear();
    }
}
