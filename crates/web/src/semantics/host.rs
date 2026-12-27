// `place_semantics_host` ports `StyleManager.styleSemanticsHost` and `scaleSemanticsHost` from flutter/flutter
// engine/src/flutter/lib/web_ui/lib/src/engine/view_embedder/style_manager.dart, and the mode switch follows
// `EngineSemantics.semanticsEnabled` (semantics.dart) @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7).
// Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! The glue between gpui_web and the semantics tree: one [`WindowSemantics`] per window, which gpui_web hands GPUI's
//! accessibility calls (patch 0077's `A11yHost`). It shows the enabler, turns GPUI's tree on and off, follows the
//! canvas, feeds AccessKit's updates through `accesskit_consumer` into the [`Owner`] (with the native views'
//! placeholders, patch 0086, and the window's size for the root), and passes keys that land on focused semantics
//! elements on to GPUI's keyboard listeners.

use super::accessibility::AccessibilityAnnouncements;
use super::dom::{DomIds, Listener, SEMANTICS_HOST_TAG, create, place_on_canvas, set_style};
use super::helper::{EnablerKind, SemanticsEnabler};
use super::mode::{HostEvent, Phase, SemanticsMode, next_phase};
use super::node::{PlatformView, SemanticsNodeUpdate, semantics_id};
use super::owner::{Env, Owner};
use super::text_field::SemanticsTextEditingStrategy;
use accesskit_consumer::{NodeRef, Tree, TreeChangeHandler};
use gpui::A11yCallbacks;
use gpui::accesskit::{NodeId, TreeId, TreeUpdate};
use gpui_web::{A11yHost, A11yHostFactory, A11yHostWindow, A11yNativeView};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};

/// The app's switch for the web semantics tree, shared by every window (a GPUI global: [`set_semantics_mode`]).
#[derive(Clone, Default)]
pub struct Semantics(Rc<Shared>);

#[derive(Default)]
struct Shared {
    mode: Cell<SemanticsMode>,
    windows: RefCell<Vec<Weak<WindowSemantics>>>,
}

impl gpui::Global for Semantics {}

impl Semantics {
    pub fn new() -> Self {
        Self::default()
    }

    /// What `gpui_web::WebPlatform::set_a11y_host` takes: a semantics tree for each window it opens.
    pub fn host_factory(&self) -> A11yHostFactory {
        let shared = self.0.clone();
        Rc::new(move |window: A11yHostWindow| {
            let semantics = WindowSemantics::new(window, Rc::downgrade(&shared));
            shared.windows.borrow_mut().push(Rc::downgrade(&semantics));
            Box::new(HostHandle(semantics)) as Box<dyn A11yHost>
        })
    }

    pub fn mode(&self) -> SemanticsMode {
        self.0.mode.get()
    }

    /// The last trees of the window `id` (`WindowId::as_u64`): its own and those of the views grafted into it.
    #[cfg(feature = "inspect")]
    pub fn last_trees(&self, id: u64) -> Vec<TreeUpdate> {
        self.0
            .windows
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .find(|window| gpui_web::window_id_of(&window.window.canvas) == Some(id))
            .map(|window| window.last.borrow().values().cloned().collect())
            .unwrap_or_default()
    }

    /// Sets the mode for every window, open and to come.
    pub fn set_mode(&self, mode: SemanticsMode) {
        self.0.mode.set(mode);
        self.0
            .windows
            .borrow_mut()
            .retain(|window| window.strong_count() > 0);
        let windows: Vec<Rc<WindowSemantics>> = self
            .0
            .windows
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .collect();
        for window in windows {
            window.handle(HostEvent::Mode(mode), None);
        }
    }
}

/// Forces the web semantics tree on or off, or back to `Auto` (on once a screen reader activates the placeholder).
/// Does nothing (and logs) unless the app started through `parallax::run`, which installs [`Semantics`].
pub fn set_semantics_mode(cx: &mut gpui::App, mode: SemanticsMode) {
    match cx.try_global::<Semantics>() {
        Some(semantics) => semantics.set_mode(mode),
        None => log::warn!(
            "semantics: no Semantics global (the app did not start through parallax::run)"
        ),
    }
}

struct HostHandle(Rc<WindowSemantics>);

impl A11yHost for HostHandle {
    fn init(&self, callbacks: A11yCallbacks) {
        self.0.handle(HostEvent::Init, Some(Rc::new(callbacks)));
    }

    fn tree_update(&self, update: TreeUpdate) {
        self.0.tree_update(update);
    }

    fn window_bounds_changed(&self) {
        self.0.follow_canvas();
    }

    fn native_views(&self, views: Vec<A11yNativeView>) {
        self.0.native_views(views);
    }
}

/// The tree while it is on.
struct Enabled {
    host_element: web_sys::HtmlElement,
    tree: SemanticsTree,
    device_pixel_ratio: f64,
    _keys: [Listener; 2],
}

impl Enabled {
    /// Places the host on the canvas again, and gives the root the canvas's box (the window; AccessKit's bounds are
    /// device pixels).
    fn follow_canvas(&mut self, canvas: &web_sys::HtmlCanvasElement) {
        // An app may move the canvas (an island, docs/web-islands.md): the host moves along, right after it, so
        // the tree stays where the canvas is in the page's reading order.
        let host: &web_sys::Node = self.host_element.as_ref();
        if host.previous_sibling().as_ref() != Some(canvas.as_ref())
            && let Some(parent) = canvas.parent_node()
            && let Err(error) = parent.insert_before(host, canvas.next_sibling().as_ref())
        {
            log::warn!("semantics: cannot move the tree after its canvas: {error:?}");
        }
        self.device_pixel_ratio = place_semantics_host(&self.host_element, canvas);
        let canvas_box = canvas.get_bounding_client_rect();
        self.tree.set_window_size(
            canvas_box.width() * self.device_pixel_ratio,
            canvas_box.height() * self.device_pixel_ratio,
        );
    }
}

impl Drop for Enabled {
    fn drop(&mut self) {
        self.tree.reset();
        self.host_element.remove();
    }
}

/// A window's semantics, one variant per [`Phase`].
enum HostState {
    Uninitialized,
    Waiting {
        callbacks: Rc<A11yCallbacks>,
        enabler: Option<SemanticsEnabler>,
    },
    Off {
        callbacks: Rc<A11yCallbacks>,
    },
    Enabled {
        callbacks: Rc<A11yCallbacks>,
        enabled: Box<Enabled>,
    },
}

impl HostState {
    fn phase(&self) -> Phase {
        match self {
            HostState::Uninitialized => Phase::Uninitialized,
            HostState::Waiting { .. } => Phase::Waiting,
            HostState::Off { .. } => Phase::Off,
            HostState::Enabled { .. } => Phase::Enabled,
        }
    }

    fn callbacks(&self) -> Option<Rc<A11yCallbacks>> {
        match self {
            HostState::Uninitialized => None,
            HostState::Waiting { callbacks, .. }
            | HostState::Off { callbacks }
            | HostState::Enabled { callbacks, .. } => Some(callbacks.clone()),
        }
    }
}

/// The canvas's resize observer and its callback.
type CanvasObserver = (web_sys::ResizeObserver, Closure<dyn FnMut(js_sys::Array)>);

pub struct WindowSemantics {
    window: A11yHostWindow,
    shared: Weak<Shared>,
    state: RefCell<HostState>,
    this: Weak<WindowSemantics>,
    /// The last tree update of the window and of each view grafted into it, for `cargo parallax inspect`.
    #[cfg(feature = "inspect")]
    last: RefCell<HashMap<TreeId, TreeUpdate>>,
    _resize_observer: Option<CanvasObserver>,
}

impl WindowSemantics {
    fn new(window: A11yHostWindow, shared: Weak<Shared>) -> Rc<Self> {
        Rc::new_cyclic(|this: &Weak<Self>| {
            let follow = this.clone();
            let closure = Closure::wrap(Box::new(move |_: js_sys::Array| {
                if let Some(semantics) = follow.upgrade() {
                    semantics.follow_canvas();
                }
            }) as Box<dyn FnMut(js_sys::Array)>);
            let resize_observer = web_sys::ResizeObserver::new(closure.as_ref().unchecked_ref())
                .ok()
                .map(|observer| {
                    observer.observe(&window.canvas);
                    (observer, closure)
                });
            Self {
                window,
                shared,
                state: RefCell::new(HostState::Uninitialized),
                this: this.clone(),
                #[cfg(feature = "inspect")]
                last: RefCell::default(),
                _resize_observer: resize_observer,
            }
        })
    }

    fn mode(&self) -> SemanticsMode {
        self.shared
            .upgrade()
            .map_or_else(SemanticsMode::default, |shared| shared.mode.get())
    }

    /// The one place the window's semantics change phase: [`next_phase`] decides, this leaves the old phase and
    /// enters the new one. `init` carries GPUI's callbacks with [`HostEvent::Init`].
    fn handle(&self, event: HostEvent, init: Option<Rc<A11yCallbacks>>) {
        let Ok(mut state) = self.state.try_borrow_mut() else {
            return log::warn!("semantics: {event:?} while the tree is busy; ignored");
        };
        let current = state.phase();
        let next = next_phase(current, event, self.mode());
        if next == current {
            return;
        }
        let Some(callbacks) = init.or_else(|| state.callbacks()) else {
            return;
        };
        // Leaving: a waiting placeholder goes with its enabler; an enabled tree is torn down (its `Drop` resets the
        // tree and removes its host element).
        if let HostState::Enabled {
            callbacks: old,
            enabled,
        } = std::mem::replace(&mut *state, HostState::Uninitialized)
        {
            drop(enabled);
            (old.deactivation)();
        }
        *state = match next {
            Phase::Uninitialized => HostState::Uninitialized,
            Phase::Off => HostState::Off { callbacks },
            Phase::Waiting => HostState::Waiting {
                enabler: self.show_enabler(),
                callbacks,
            },
            Phase::Enabled => match self.enable(&callbacks) {
                Some(enabled) => HostState::Enabled {
                    callbacks: callbacks.clone(),
                    enabled: Box::new(enabled),
                },
                None => HostState::Off { callbacks },
            },
        };
        let activation = match &*state {
            HostState::Enabled { callbacks, .. } => Some(callbacks.clone()),
            HostState::Uninitialized | HostState::Waiting { .. } | HostState::Off { .. } => None,
        };
        drop(state);
        // GPUI's activation returns a root-only tree and draws a frame, whose full tree arrives as an update.
        if let Some(initial) = activation.and_then(|callbacks| (callbacks.activation)()) {
            self.tree_update(initial);
        }
    }

    fn show_enabler(&self) -> Option<SemanticsEnabler> {
        // Flutter's `detectBrowserEngineByVendorAgent`: WebKit says so in `navigator.vendor`.
        let webkit = web_sys::window()
            .and_then(|window| {
                js_sys::Reflect::get(&window.navigator(), &JsValue::from_str("vendor")).ok()
            })
            .and_then(|vendor| vendor.as_string())
            .is_some_and(|vendor| vendor == "Apple Computer, Inc.");
        let kind = EnablerKind::for_browser(self.window.os, webkit);
        let this = self.this.clone();
        SemanticsEnabler::new(
            kind,
            &self.window.canvas,
            Rc::new(move || {
                if let Some(semantics) = this.upgrade() {
                    semantics.handle(HostEvent::PlaceholderActivated, None);
                }
            }),
        )
    }

    /// The host element over the canvas, its tree, and the key listeners.
    fn enable(&self, callbacks: &Rc<A11yCallbacks>) -> Option<Enabled> {
        let canvas = &self.window.canvas;
        let document = canvas.owner_document()?;
        let host_element = create(&document, SEMANTICS_HOST_TAG)?;
        canvas
            .parent_node()?
            .insert_before(&host_element, canvas.next_sibling().as_ref())
            .ok()?;
        // Parallax's semantics elements take no pointer events: GPUI's listeners are on the canvas, and assistive
        // technology activates elements by dispatching events at them (its hit tests ignore `pointer-events`).
        set_style(&host_element, "pointer-events", "none");
        let send_to = callbacks.clone();
        let os = self.window.os;
        // Every canvas names its window once open (gpui_web); one that does not is the page's only one.
        let ids = gpui_web::window_id_of(&self.window.canvas)
            .map_or_else(DomIds::unscoped, DomIds::window);
        let env = Rc::new(Env::for_window(
            Box::new(move |request| (send_to.action)(request)),
            AccessibilityAnnouncements::new(&document),
            Some(SemanticsTextEditingStrategy::for_window(
                self.window.key_target.clone(),
                ids.clone(),
            )),
            matches!(os, gpui::OperatingSystem::Mac | gpui::OperatingSystem::Ios),
            ids,
        ));
        let owner = Owner::new(document, host_element.clone(), env);
        let keys = ["keydown", "keyup"].map(|event_type| {
            let key_target = self.window.key_target.clone();
            // Keys that land on a focused semantics element go to GPUI's keyboard listeners (on its IME mirror) as
            // copies; a copy GPUI handled (`preventDefault`) stops the browser's own handling of the original (Tab
            // moving DOM focus).
            Listener::new(&host_element, event_type, move |event| {
                let copy = js_sys::Reflect::get(&event, &JsValue::from_str("constructor"))
                    .ok()
                    .and_then(|constructor| constructor.dyn_into::<js_sys::Function>().ok())
                    .and_then(|constructor| {
                        let arguments = js_sys::Array::of2(&JsValue::from(event.type_()), &event);
                        js_sys::Reflect::construct(&constructor, &arguments).ok()
                    })
                    .and_then(|copy| copy.dyn_into::<web_sys::Event>().ok());
                let Some(copy) = copy else {
                    return log::warn!("semantics: cannot copy a {} event", event.type_());
                };
                // `cancelable` is not part of the copied init dictionary's own properties, so it is set again.
                js_sys::Reflect::set(&copy, &JsValue::from_str("cancelable"), &JsValue::TRUE).ok();
                if !key_target.dispatch_event(&copy).unwrap_or(true) {
                    event.prevent_default();
                }
            })
        });
        let mut enabled = Enabled {
            host_element,
            tree: SemanticsTree::new(owner),
            // `follow_canvas` places the host and reads it.
            device_pixel_ratio: 0.0,
            _keys: keys,
        };
        enabled.follow_canvas(canvas);
        Some(enabled)
    }

    fn tree_update(&self, update: TreeUpdate) {
        let Ok(mut state) = self.state.try_borrow_mut() else {
            return log::warn!("semantics: a tree update while the tree is busy; dropped");
        };
        let HostState::Enabled { enabled, .. } = &mut *state else {
            return;
        };
        let current_ratio = web_sys::window().map_or(1.0, |window| window.device_pixel_ratio());
        if current_ratio != enabled.device_pixel_ratio {
            enabled.follow_canvas(&self.window.canvas);
        }
        #[cfg(feature = "inspect")]
        self.last
            .borrow_mut()
            .insert(update.tree_id, update.clone());
        enabled.tree.update(update);
    }

    /// The native views' placeholders for the next update, each reading its view's element through `aria-owns`
    /// (GPUI leaves grafted placeholders out: a grafted one's nodes are its children).
    fn native_views(&self, views: Vec<A11yNativeView>) {
        let Ok(mut state) = self.state.try_borrow_mut() else {
            return;
        };
        let HostState::Enabled { enabled, .. } = &mut *state else {
            return;
        };
        let views = views
            .into_iter()
            .map(|view| {
                (
                    view.node_id,
                    PlatformView {
                        dom_id: view.element.id(),
                    },
                )
            })
            .collect();
        enabled.tree.set_platform_views(views);
    }

    fn follow_canvas(&self) {
        let Ok(mut state) = self.state.try_borrow_mut() else {
            return;
        };
        match &mut *state {
            HostState::Enabled { enabled, .. } => enabled.follow_canvas(&self.window.canvas),
            HostState::Waiting {
                enabler: Some(enabler),
                ..
            } => enabler.follow_canvas(&self.window.canvas),
            HostState::Waiting { enabler: None, .. }
            | HostState::Uninitialized
            | HostState::Off { .. } => {}
        }
    }
}

impl Drop for WindowSemantics {
    fn drop(&mut self) {
        if let Some((observer, _)) = self._resize_observer.take() {
            observer.disconnect();
        }
    }
}

/// `styleSemanticsHost` and `scaleSemanticsHost`: the framework specifies semantics in physical pixels, but CSS uses
/// logical pixels. To compensate, an inverse scale is injected at the root level. The host is anchored at the
/// canvas's top left. Returns the device pixel ratio it scaled by.
fn place_semantics_host(host: &web_sys::HtmlElement, canvas: &web_sys::HtmlCanvasElement) -> f64 {
    let raw_ratio = web_sys::window().map_or(1.0, |window| window.device_pixel_ratio());
    let device_pixel_ratio = if raw_ratio > 0.0 && raw_ratio.is_finite() {
        raw_ratio
    } else {
        1.0
    };
    set_style(host, "position", "absolute");
    set_style(host, "transform-origin", "0 0 0");
    set_style(
        host,
        "transform",
        &format!("scale({})", 1.0 / device_pixel_ratio),
    );
    place_on_canvas(host, canvas);
    device_pixel_ratio
}

/// GPUI's AccessKit tree, followed by `accesskit_consumer`, and the DOM it is mirrored into.
pub struct SemanticsTree {
    owner: Rc<RefCell<Owner>>,
    tree: Option<Tree>,
    /// Nodes the next update must include although AccessKit did not change them: they became or stopped being a
    /// native view's placeholder, or are the root, whose size is the window's.
    pending: Vec<NodeId>,
}

impl SemanticsTree {
    pub fn new(owner: Rc<RefCell<Owner>>) -> Self {
        Self {
            owner,
            tree: None,
            pending: Vec::new(),
        }
    }

    /// Which nodes (ids in the window's tree) are native views' placeholders, from the next update on.
    pub fn set_platform_views(&mut self, views: HashMap<NodeId, PlatformView>) {
        let changed = self.owner.borrow_mut().set_platform_views(views);
        self.pending.extend(changed);
    }

    /// The window's size in device pixels: the root's rect when GPUI gives it none.
    pub fn set_window_size(&mut self, width: f64, height: f64) {
        if self.owner.borrow_mut().set_window_size(width, height)
            && let Some(tree) = &self.tree
        {
            self.pending.push(tree.state().root().locate().0);
        }
    }

    pub fn owner(&self) -> &Rc<RefCell<Owner>> {
        &self.owner
    }

    /// Applies one AccessKit update (the first carries the whole tree): the nodes it added or changed, and those
    /// focus moved between, update their DOM.
    pub fn update(&mut self, update: TreeUpdate) {
        let mut changed = match &mut self.tree {
            Some(tree) => {
                let mut changes = Changes::default();
                tree.update_and_process_changes(update, &mut changes);
                changes.ids
            }
            // Every node of a new tree, root first (grafted trees' nodes under their graft nodes).
            None => {
                let state = self.tree.insert(Tree::new(update, true)).state();
                let mut ids = Vec::new();
                let mut stack = vec![state.root()];
                while let Some(node) = stack.pop() {
                    ids.push(node.id());
                    stack.extend(node.children());
                }
                ids
            }
        };
        let Some(tree) = &self.tree else {
            return;
        };
        let state = tree.state();
        // The pending ones are the window's nodes (placeholders, the root).
        for id in self.pending.drain(..) {
            if let Some(node) = state.node_by_tree_local_id(id, TreeId::ROOT)
                && !changed.contains(&node.id())
            {
                changed.push(node.id());
            }
        }
        let updates: Vec<SemanticsNodeUpdate> = changed
            .iter()
            .filter_map(|id| state.node_by_id(*id))
            .map(|node| SemanticsNodeUpdate::from_node(&node, state))
            .collect();
        if updates.is_empty() {
            return;
        }
        let root_id = semantics_id(state.root().id());
        let Ok(mut owner) = self.owner.try_borrow_mut() else {
            return log::warn!("semantics: the tree is busy (a scroll event); update dropped");
        };
        owner.update_semantics(root_id, updates);
    }

    /// Removes the DOM tree; the next update starts a new one.
    pub fn reset(&mut self) {
        self.owner.borrow_mut().reset();
        self.tree = None;
    }
}

/// The nodes an AccessKit update changed: added, updated, and those focus moved from or to (their `isFocused`).
#[derive(Default)]
struct Changes {
    ids: Vec<accesskit_consumer::FullNodeId>,
}

impl Changes {
    /// The node, and the graft node above a grafted tree's root (its child is new).
    fn push(&mut self, node: &NodeRef) {
        let graft = node.parent().filter(NodeRef::is_graft);
        for id in std::iter::once(node.id()).chain(graft.map(|graft| graft.id())) {
            if !self.ids.contains(&id) {
                self.ids.push(id);
            }
        }
    }
}

impl TreeChangeHandler for Changes {
    fn node_added(&mut self, node: &NodeRef) {
        self.push(node);
    }

    fn node_updated(&mut self, _old_node: &NodeRef, new_node: &NodeRef) {
        self.push(new_node);
    }

    fn focus_moved(&mut self, old_node: Option<&NodeRef>, new_node: Option<&NodeRef>) {
        for node in [old_node, new_node].into_iter().flatten() {
            self.push(node);
        }
    }

    /// Removed nodes leave through their parents' children (`Owner::update_semantics` detaches them).
    fn node_removed(&mut self, _node: &NodeRef) {}
}
