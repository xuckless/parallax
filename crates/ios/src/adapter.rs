// Ported from AccessKit/accesskit platforms/ios/src/adapter.rs @ accesskit_ios-v0.1.2 (c88605b9), moved to objc2 0.6.
// Fixes from AccessKit main @ 0977e030: #862.
// Parallax additions: `Embedded` carried through every state, `set_text_input_view`, `set_native_views`, and
// native views stitched into `accessibility_elements` and `hit_test` (Flutter's platform view semantics container),
// and a root-only answer while the activation handler is busy drawing (`get_or_init_context`); a node shown
// beside its children stands as its container in `accessibility_elements` (container.rs).
// Copyright 2026 The AccessKit Authors. MIT OR Apache-2.0, see third_party/accesskit/ and third_party/accesskit/PORTED.md.

// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

// Derived from the Flutter engine.
// Copyright 2013 The Flutter Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE.chromium file.

use accesskit::{
    ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, Node as NodeProvider,
    NodeId, Role, TreeId, TreeInfo, TreeUpdate,
};
use accesskit_consumer::{FilterResult, Tree};
// objc2 0.6 renamed `WeakId` to `Weak`; the alias keeps AccessKit's name, apart from `std::rc::Weak`.
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::{Retained, Weak as WeakId},
    runtime::AnyObject,
    sel,
};
use objc2_core_foundation::CGPoint;
use objc2_foundation::{
    NSArray, NSNotification, NSNotificationCenter, NSNotificationName, NSObject,
};
use objc2_ui_kit::{
    UIAccessibilityBoldTextStatusDidChangeNotification,
    UIAccessibilityDarkerSystemColorsStatusDidChangeNotification,
    UIAccessibilityInvertColorsStatusDidChangeNotification, UIAccessibilityIsSpeakScreenEnabled,
    UIAccessibilityIsSwitchControlRunning, UIAccessibilityIsVoiceOverRunning,
    UIAccessibilityOnOffSwitchLabelsDidChangeNotification,
    UIAccessibilityReduceMotionStatusDidChangeNotification,
    UIAccessibilitySpeakScreenStatusDidChangeNotification,
    UIAccessibilitySwitchControlStatusDidChangeNotification,
    UIAccessibilityVideoAutoplayStatusDidChangeNotification,
    UIAccessibilityVoiceOverStatusDidChangeNotification, UIView,
};
use std::cell::RefCell;
use std::fmt::{Debug, Formatter};
use std::rc::{Rc, Weak};
use std::{ffi::c_void, ptr::null_mut};

use crate::{
    Error,
    context::{ActionHandlerNoMut, ActionHandlerWrapper, Context, Embedded},
    event::{EventGenerator, QueuedEvents, layout_event, screen_changed_event},
    filters::element_at_point,
    node::NodeWrapper,
    util::from_cg_point,
};

const PLACEHOLDER_ROOT_ID: NodeId = NodeId(0);

enum State {
    Inactive {
        view: WeakId<UIView>,
        action_handler: Rc<dyn ActionHandlerNoMut>,
        mtm: MainThreadMarker,
        embedded: Rc<Embedded>,
    },
    Placeholder {
        placeholder_context: Rc<Context>,
        action_handler: Rc<dyn ActionHandlerNoMut>,
    },
    Active(Rc<Context>),
}

impl Debug for State {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            State::Inactive {
                view,
                action_handler: _,
                mtm,
                embedded: _,
            } => f
                .debug_struct("Inactive")
                .field("view", view)
                .field("mtm", mtm)
                .finish(),
            State::Placeholder {
                placeholder_context,
                action_handler: _,
            } => f
                .debug_struct("Placeholder")
                .field("placeholder_context", placeholder_context)
                .finish(),
            State::Active(context) => f.debug_struct("Active").field("context", context).finish(),
        }
    }
}

struct PlaceholderActionHandler;

impl ActionHandler for PlaceholderActionHandler {
    fn do_action(&mut self, _request: ActionRequest) {}
}

fn any_assistive_tech_running() -> bool {
    UIAccessibilityIsVoiceOverRunning()
        || UIAccessibilityIsSwitchControlRunning()
        || UIAccessibilityIsSpeakScreenEnabled()
}

fn observed_notification_names() -> [&'static NSNotificationName; 9] {
    // SAFETY: reading UIKit's constant notification names.
    unsafe {
        [
            UIAccessibilityVoiceOverStatusDidChangeNotification,
            UIAccessibilitySwitchControlStatusDidChangeNotification,
            UIAccessibilitySpeakScreenStatusDidChangeNotification,
            UIAccessibilityInvertColorsStatusDidChangeNotification,
            UIAccessibilityReduceMotionStatusDidChangeNotification,
            UIAccessibilityBoldTextStatusDidChangeNotification,
            UIAccessibilityDarkerSystemColorsStatusDidChangeNotification,
            UIAccessibilityOnOffSwitchLabelsDidChangeNotification,
            UIAccessibilityVideoAutoplayStatusDidChangeNotification,
        ]
    }
}

type ActivationHandlerCell = RefCell<Box<dyn ActivationHandler>>;
type DeactivationHandlerCell = RefCell<Box<dyn DeactivationHandler>>;

/// Ensure `state` is `Active` or `Placeholder`. If currently `Inactive`,
/// call the activation handler outside the state borrow and commit the
/// resulting transition on re-borrow. If a re-entrant path moved us out
/// of `Inactive` while the handler was running, the existing state wins.
fn get_or_init_context(
    state: &RefCell<State>,
    activation_handler: &ActivationHandlerCell,
) -> Rc<Context> {
    let (view, action_handler, mtm, embedded) = {
        let state = state.borrow();
        match &*state {
            State::Active(context) => return Rc::clone(context),
            State::Placeholder {
                placeholder_context,
                ..
            } => return Rc::clone(placeholder_context),
            State::Inactive {
                view,
                action_handler,
                mtm,
                embedded,
            } => (
                view.clone(),
                Rc::clone(action_handler),
                *mtm,
                Rc::clone(embedded),
            ),
        }
    };

    // Parallax: `request_initial_tree` draws a frame (core patch 0094), during which UIKit may ask us again. The
    // handler is then borrowed: that inner question gets a root-only answer from a placeholder context that is not
    // kept, so the state stays `Inactive` for the outer call to commit its tree.
    let Ok(mut handler) = activation_handler.try_borrow_mut() else {
        return placeholder_context(view, mtm, embedded);
    };
    let initial = handler.request_initial_tree();
    drop(handler);

    let mut state = state.borrow_mut();
    match &*state {
        State::Active(context) => Rc::clone(context),
        State::Placeholder {
            placeholder_context,
            ..
        } => Rc::clone(placeholder_context),
        State::Inactive { .. } => match initial {
            Some(initial_state) => {
                let tree = Tree::new(initial_state, true);
                let context = Context::new(view, tree, action_handler, mtm, embedded);
                let result = Rc::clone(&context);
                *state = State::Active(context);
                result
            }
            None => {
                let placeholder_context = placeholder_context(view, mtm, embedded);
                let result = Rc::clone(&placeholder_context);
                *state = State::Placeholder {
                    placeholder_context,
                    action_handler,
                };
                result
            }
        },
    }
}

/// A context with only a root window node, for an app that has no tree yet.
fn placeholder_context(
    view: WeakId<UIView>,
    mtm: MainThreadMarker,
    embedded: Rc<Embedded>,
) -> Rc<Context> {
    let placeholder_update = TreeUpdate {
        nodes: vec![(PLACEHOLDER_ROOT_ID, NodeProvider::new(Role::Window))],
        tree: Some(TreeInfo::new(PLACEHOLDER_ROOT_ID)),
        tree_id: TreeId::ROOT,
        focus: PLACEHOLDER_ROOT_ID,
    };
    Context::new(
        view,
        Tree::new(placeholder_update, true),
        Rc::new(ActionHandlerWrapper::new(PlaceholderActionHandler {})),
        mtm,
        embedded,
    )
}

fn try_activate(
    state: &RefCell<State>,
    activation_handler: &ActivationHandlerCell,
) -> Option<QueuedEvents> {
    if !any_assistive_tech_running() {
        return None;
    }
    if !matches!(&*state.borrow(), State::Inactive { .. }) {
        return None;
    }
    let context = get_or_init_context(state, activation_handler);
    if !matches!(&*state.borrow(), State::Active(_)) {
        return None;
    }
    let focus_id = context.tree.borrow().state().focus().map(|node| node.id());
    focus_id.map(|id| QueuedEvents::new(context, vec![layout_event(Some(id))]))
}

fn try_deactivate(state: &RefCell<State>, deactivation_handler: &DeactivationHandlerCell) {
    let transitioned = {
        let mut state = state.borrow_mut();
        let (view, action_handler, mtm, embedded) = match &*state {
            State::Inactive { .. } => return,
            State::Placeholder {
                placeholder_context,
                action_handler,
            } => (
                placeholder_context.view.clone(),
                Rc::clone(action_handler),
                placeholder_context.mtm,
                Rc::clone(&placeholder_context.embedded),
            ),
            State::Active(context) => (
                context.view.clone(),
                Rc::clone(&context.action_handler),
                context.mtm,
                Rc::clone(&context.embedded),
            ),
        };
        *state = State::Inactive {
            view,
            action_handler,
            mtm,
            embedded,
        };
        true
    };
    if transitioned {
        deactivation_handler.borrow_mut().deactivate_accessibility();
    }
}

struct StatusObserverIvars {
    state: Weak<RefCell<State>>,
    activation_handler: Weak<ActivationHandlerCell>,
    deactivation_handler: Weak<DeactivationHandlerCell>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements; StatusObserver has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    // Parallax prefix: the class can coexist with AccessKit's own in one app.
    #[name = "ParallaxAccessKitAccessibilityStatusObserver"]
    #[ivars = StatusObserverIvars]
    struct StatusObserver;

    impl StatusObserver {
        #[unsafe(method(accessibilityStatusChanged:))]
        fn accessibility_status_changed(&self, _notification: &NSNotification) {
            let ivars = self.ivars();
            if any_assistive_tech_running() {
                if let (Some(state), Some(activation_handler)) =
                    (ivars.state.upgrade(), ivars.activation_handler.upgrade())
                {
                    let _ = get_or_init_context(&state, &activation_handler);
                }
            } else if let (Some(state), Some(deactivation_handler)) =
                (ivars.state.upgrade(), ivars.deactivation_handler.upgrade())
            {
                try_deactivate(&state, &deactivation_handler);
            }
        }
    }
);

impl StatusObserver {
    fn new(
        state: Weak<RefCell<State>>,
        activation_handler: Weak<ActivationHandlerCell>,
        deactivation_handler: Weak<DeactivationHandlerCell>,
        mtm: MainThreadMarker,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(StatusObserverIvars {
            state,
            activation_handler,
            deactivation_handler,
        });
        // SAFETY: NSObject's `init`, after the ivars are set.
        unsafe { msg_send![super(this), init] }
    }
}

/// An AccessKit adapter for an owned `UIView`.
///
/// The adapter bridges an AccessKit tree to UIKit's informal accessibility
/// container protocol. Because UIKit dispatches accessibility queries directly
/// to the view, the caller must own a `UIView` subclass and forward the
/// relevant messages to the adapter. The view must be retained for at least
/// as long as the adapter.
///
/// A typical setup looks like this:
///
/// 1. In the view's initializer, create an `Adapter` with
///    [`Adapter::new`], passing a pointer to the view and the required
///    handlers. Store the adapter alongside the view (e.g. in an
///    associated object or a Rust-side wrapper).
/// 2. Override `isAccessibilityElement` to return the result of
///    [`Adapter::is_accessibility_element`].
/// 3. Override `accessibilityElements` to return the result of
///    [`Adapter::accessibility_elements`].
/// 4. Override `accessibilityHitTest:withEvent:` to return the result of
///    [`Adapter::hit_test`].
/// 5. In `viewDidAppear:`, call [`Adapter::view_did_appear`] and raise
///    the returned events.
/// 6. Whenever the application's accessibility tree changes, call
///    [`Adapter::update_if_active`] and raise the returned events.
///
/// All adapter methods must be called on the main thread.
pub struct Adapter {
    state: Rc<RefCell<State>>,
    activation_handler: Rc<ActivationHandlerCell>,
    #[allow(dead_code)]
    deactivation_handler: Rc<DeactivationHandlerCell>,
    status_observer: Retained<StatusObserver>,
    embedded: Rc<Embedded>,
}

impl Debug for Adapter {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Adapter")
            .field("state", &self.state)
            .finish()
    }
}

impl Adapter {
    /// Create a new iOS adapter. This function must be called on
    /// the main thread.
    ///
    /// All handlers will always be called on the main thread.
    ///
    /// # Safety
    ///
    /// `view` must be a valid, unreleased pointer to a `UIView`.
    ///
    /// # Errors
    ///
    /// [`Error::NullView`] for a null `view`, [`Error::NotMainThread`] off the main thread
    /// (AccessKit panics in both cases).
    pub unsafe fn new(
        view: *mut c_void,
        activation_handler: impl 'static + ActivationHandler,
        action_handler: impl 'static + ActionHandler,
        deactivation_handler: impl 'static + DeactivationHandler,
    ) -> Result<Self, Error> {
        // SAFETY: the caller passes a valid `UIView` pointer (or null, refused here).
        let view = unsafe { Retained::retain(view as *mut UIView) }.ok_or(Error::NullView)?;
        let view = WeakId::from_retained(&view);
        let mtm = MainThreadMarker::new().ok_or(Error::NotMainThread)?;
        let embedded = Embedded::new(mtm);

        let state = Rc::new(RefCell::new(State::Inactive {
            view,
            action_handler: Rc::new(ActionHandlerWrapper::new(action_handler)),
            mtm,
            embedded: Rc::clone(&embedded),
        }));
        let activation_handler: Rc<ActivationHandlerCell> =
            Rc::new(RefCell::new(Box::new(activation_handler)));
        let deactivation_handler: Rc<DeactivationHandlerCell> =
            Rc::new(RefCell::new(Box::new(deactivation_handler)));

        let status_observer = StatusObserver::new(
            Rc::downgrade(&state),
            Rc::downgrade(&activation_handler),
            Rc::downgrade(&deactivation_handler),
            mtm,
        );
        let center = NSNotificationCenter::defaultCenter();
        for name in observed_notification_names() {
            // SAFETY: the observer answers `accessibilityStatusChanged:`, and is removed in `drop`.
            unsafe {
                center.addObserver_selector_name_object(
                    &status_observer,
                    sel!(accessibilityStatusChanged:),
                    Some(name),
                    None,
                );
            }
        }

        Ok(Self {
            state,
            activation_handler,
            deactivation_handler,
            status_observer,
            embedded,
        })
    }

    /// Parallax: the view UIKit's text input talks to. While a text field node has focus, its element answers
    /// `UITextInput` through this view, so VoiceOver edits the field GPUI is editing (text_input.rs).
    pub fn set_text_input_view(&self, view: &UIView) {
        *self.embedded.text_input_view.borrow_mut() = Some(WeakId::new(view));
    }

    /// Parallax: the native views GPUI's window shows, each `(placeholder node, view)`. VoiceOver reads each view in
    /// its placeholder's place, in the tree's order (Flutter's `FlutterPlatformViewSemanticsContainer`). Call it
    /// before the tree update the placeholders arrive in.
    pub fn set_native_views(&self, views: Vec<(NodeId, Retained<UIView>)>) {
        *self.embedded.native_views.borrow_mut() = views;
    }

    /// If and only if the tree has been initialized, call the provided function
    /// and apply the resulting update. Note: If the caller's implementation of
    /// [`ActivationHandler::request_initial_tree`] initially returned `None`,
    /// the [`TreeUpdate`] returned by the provided function must contain
    /// a full tree.
    ///
    /// If a [`QueuedEvents`] instance is returned, the caller must call
    /// [`QueuedEvents::raise`] on it.
    pub fn update_if_active(
        &self,
        update_factory: impl FnOnce() -> TreeUpdate,
    ) -> Option<QueuedEvents> {
        if matches!(&*self.state.borrow(), State::Inactive { .. }) {
            return None;
        }
        let update = update_factory();
        let mut state = self.state.borrow_mut();
        match &mut *state {
            State::Inactive { .. } => None,
            State::Placeholder {
                placeholder_context,
                action_handler,
            } => {
                let tree = Tree::new(update, true);
                let context = Context::new(
                    placeholder_context.view.clone(),
                    tree,
                    Rc::clone(action_handler),
                    placeholder_context.mtm,
                    Rc::clone(&placeholder_context.embedded),
                );
                let focus_id = context.tree.borrow().state().focus().map(|node| node.id());
                let queued_events = focus_id.map(|id| {
                    let events = vec![screen_changed_event(Some(id))];
                    QueuedEvents::new(Rc::clone(&context), events)
                });
                *state = State::Active(context);
                queued_events
            }
            State::Active(context) => {
                let mut event_generator = EventGenerator::new(context.clone());
                {
                    let mut tree = context.tree.borrow_mut();
                    tree.update_and_process_changes(update, &mut event_generator);
                }
                Some(event_generator.into_result())
            }
        }
    }

    /// Called when the host view has just appeared on screen. If an assistive
    /// technology is running, this proactively builds the accessibility tree.
    ///
    /// If a [`QueuedEvents`] instance is returned, the caller must call
    /// [`QueuedEvents::raise`] on it.
    pub fn view_did_appear(&self) -> Option<QueuedEvents> {
        try_activate(&self.state, &self.activation_handler)
    }

    // UIAccessibilityContainer methods

    /// Indicates whether the view itself is an accessibility element.
    /// This corresponds to `isAccessibilityElement`.
    pub fn is_accessibility_element(&self) -> bool {
        let _ = get_or_init_context(&self.state, &self.activation_handler);
        false
    }

    /// Returns all accessibility elements in the container.
    /// This corresponds to `accessibilityElements`.
    pub fn accessibility_elements(&self) -> *mut NSArray<NSObject> {
        let context = get_or_init_context(&self.state, &self.activation_handler);
        let tree = context.tree.borrow();
        let state = tree.state();
        let node = state.root();

        let platform_nodes = if context.filter(&node) == FilterResult::Include {
            context
                .listed(&node)
                .into_iter()
                .collect::<Vec<Retained<NSObject>>>()
        } else {
            node.filtered_children(|node| context.filter(node))
                .filter_map(|node| context.listed(&node))
                .collect::<Vec<Retained<NSObject>>>()
        };

        let array = NSArray::from_retained_slice(&platform_nodes);
        Retained::autorelease_return(array)
    }

    // UIAccessibilityHitTest methods

    /// Returns the accessibility element at the specified point.
    /// This corresponds to `accessibilityHitTest:withEvent:`.
    pub fn hit_test(&self, point: CGPoint) -> *mut NSObject {
        let context = get_or_init_context(&self.state, &self.activation_handler);
        let view = match context.view.load() {
            Some(view) => view,
            None => return null_mut(),
        };
        let tree = context.tree.borrow();
        let tree_state = tree.state();
        let root = tree_state.root();
        let Some(point) = from_cg_point(&view, &root, point) else {
            return null_mut();
        };
        // Parallax: a native view under the point is the element, as Flutter's hit test returns its platform view.
        if let Some(view) = root
            .node_at_point(point, &|node| context.filter(node))
            .and_then(|node| context.native_view(&node))
        {
            return Retained::autorelease_return(view) as *mut _;
        }
        let Some(node) = element_at_point(root, point) else {
            return null_mut();
        };
        // Flutter (`testAccessibilityHitTestNoFocusableItem`, `…OutOfRect`): nothing VoiceOver could focus is a
        // miss, not the window.
        if !NodeWrapper(&node).can_be_focused() {
            return null_mut();
        }
        match context.get_or_create_platform_node(node.id()) {
            Some(platform_node) => Retained::autorelease_return(platform_node) as *mut _,
            None => null_mut(),
        }
    }
}

impl Drop for Adapter {
    fn drop(&mut self) {
        let center = NSNotificationCenter::defaultCenter();
        let observer: &AnyObject = &self.status_observer;
        // SAFETY: the observer was added in `new`; removing it is always allowed.
        unsafe { center.removeObserver(observer) };
    }
}
