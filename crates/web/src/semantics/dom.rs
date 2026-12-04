//! The DOM edge of the semantics tree: making elements, setting styles, and event listeners that remove themselves.
//! Failures here (a detached document, a refused style) are logged, never fatal: the app keeps running without the
//! piece of semantics that failed.

use wasm_bindgen::{JsCast, closure::Closure};

/// Flutter's DOM names with its `flt-` prefix replaced by `px-` (Parallax), so a Flutter diff still lines up.
pub const SEMANTICS_TAG: &str = "px-semantics";
pub const SEMANTICS_HOST_TAG: &str = "px-semantics-host";
#[deprecated(since = "0.6.2", note = "ids name their window: `DomIds::node`")]
pub const NODE_ID_PREFIX: &str = "px-semantic-node-";

/// The `id`s a window's semantics elements take. They must be unique in the page, which may hold many GPUI windows
/// (gpui_web's islands), and GPUI's node ids repeat across windows, so each window's ids name it.
#[derive(Clone, Debug)]
pub struct DomIds {
    prefix: String,
}

impl DomIds {
    /// One window's ids: `px-<window>-semantic-node-<node>`, `px-<window>-text-editing-element`; `window` is
    /// `WindowId::as_u64` (`gpui_web::window_id_of` reads it off the window's canvas).
    pub fn window(window: u64) -> Self {
        Self {
            prefix: format!("px-{window}-"),
        }
    }

    /// Ids naming no window (`px-semantic-node-<node>`), for a page with one tree: the ported tests.
    pub fn unscoped() -> Self {
        Self {
            prefix: "px-".into(),
        }
    }

    /// The `id` attribute of a node's element (Flutter's `flt-semantic-node-<id>`).
    pub fn node(&self, id: gpui::accesskit::NodeId) -> String {
        format!("{}semantic-node-{}", self.prefix, id.0)
    }

    /// The `id` the IME mirror gets while it edits a field, which the field's `aria-owns` names.
    pub fn editing_element(&self) -> String {
        format!("{}text-editing-element", self.prefix)
    }
}

pub fn create(document: &web_sys::Document, tag: &str) -> Option<web_sys::HtmlElement> {
    match document
        .create_element(tag)
        .map(JsCast::dyn_into::<web_sys::HtmlElement>)
    {
        Ok(Ok(element)) => Some(element),
        Ok(Err(_)) | Err(_) => {
            log::warn!("semantics: cannot create a <{tag}>");
            None
        }
    }
}

pub fn set_style(element: &web_sys::HtmlElement, property: &str, value: &str) {
    if let Err(error) = element.style().set_property(property, value) {
        log::warn!("semantics: cannot set {property}: {error:?}");
    }
}

pub fn remove_style(element: &web_sys::HtmlElement, property: &str) {
    element.style().remove_property(property).ok();
}

pub fn set_attribute(element: &web_sys::Element, name: &str, value: &str) {
    if let Err(error) = element.set_attribute(name, value) {
        log::warn!("semantics: cannot set {name}: {error:?}");
    }
}

pub fn remove_attribute(element: &web_sys::Element, name: &str) {
    element.remove_attribute(name).ok();
}

pub fn append(parent: &impl AsRef<web_sys::Node>, child: &impl AsRef<web_sys::Node>) {
    if let Err(error) = parent.as_ref().append_child(child.as_ref()) {
        log::warn!("semantics: cannot append a child: {error:?}");
    }
}

/// `focusWithoutScroll`: focus that never scrolls the page to the (invisible) element.
pub fn focus_without_scroll(element: &web_sys::HtmlElement) {
    let options = web_sys::FocusOptions::new();
    options.set_prevent_scroll(true);
    element.focus_with_options(&options).ok();
}

/// An event listener that stays on its target until dropped.
pub struct Listener {
    target: web_sys::EventTarget,
    event: &'static str,
    capture: bool,
    closure: Closure<dyn FnMut(web_sys::Event)>,
}

impl Listener {
    pub fn new(
        target: &web_sys::EventTarget,
        event: &'static str,
        handler: impl FnMut(web_sys::Event) + 'static,
    ) -> Self {
        Self::add(target, event, false, handler)
    }

    /// Listens in the capture phase, before the event's target sees it.
    pub fn capture(
        target: &web_sys::EventTarget,
        event: &'static str,
        handler: impl FnMut(web_sys::Event) + 'static,
    ) -> Self {
        Self::add(target, event, true, handler)
    }

    fn add(
        target: &web_sys::EventTarget,
        event: &'static str,
        capture: bool,
        handler: impl FnMut(web_sys::Event) + 'static,
    ) -> Self {
        let closure = Closure::wrap(Box::new(handler) as Box<dyn FnMut(web_sys::Event)>);
        if let Err(error) = target.add_event_listener_with_callback_and_bool(
            event,
            closure.as_ref().unchecked_ref(),
            capture,
        ) {
            log::warn!("semantics: cannot listen to {event}: {error:?}");
        }
        Self {
            target: target.clone(),
            event,
            capture,
            closure,
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.target
            .remove_event_listener_with_callback_and_bool(
                self.event,
                self.closure.as_ref().unchecked_ref(),
                self.capture,
            )
            .ok();
    }
}

/// Places `element` (absolute, no transform of its own on its top left) on the canvas's top left, wherever the page
/// put the canvas: the canvas's box minus the element's own containing box, both from `getBoundingClientRect`.
pub fn place_on_canvas(element: &web_sys::HtmlElement, canvas: &web_sys::HtmlCanvasElement) {
    set_style(element, "left", "0px");
    set_style(element, "top", "0px");
    let origin = element.get_bounding_client_rect();
    let canvas_box = canvas.get_bounding_client_rect();
    set_style(
        element,
        "left",
        &format!("{}px", canvas_box.left() - origin.left()),
    );
    set_style(
        element,
        "top",
        &format!("{}px", canvas_box.top() - origin.top()),
    );
}
