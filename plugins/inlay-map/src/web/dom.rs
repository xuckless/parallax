//! Elements, their listeners, and calls web-sys has no stable binding for. The other web kinds' crates hold the parts
//! of this file they use (docs/inlay-media-web.md).

use std::ffi::c_void;
use std::ptr::NonNull;

use js_sys::{Array, Function, Reflect};
use parallax_inlay::Error;
use wasm_bindgen::prelude::*;
use web_sys::{Document, Event, EventTarget, HtmlElement};

/// Fills the slot GPUI gives a view.
pub const FILL: &str = "display:block;width:100%;height:100%;border:0";

pub fn document() -> Option<Document> {
    web_sys::window()?.document()
}

/// A new element of `kind`'s, in no document yet.
pub fn element<T: JsCast>(
    kind: &'static str,
    tag: &str,
    attributes: &[(&str, &str)],
) -> Result<T, Error> {
    let refused = |error: JsValue| Error::Create(kind, message(&error));
    let element = document()
        .ok_or_else(|| Error::Create(kind, "no document".into()))?
        .create_element(tag)
        .map_err(refused)?;
    for (name, value) in attributes {
        element.set_attribute(name, value).map_err(refused)?;
    }
    element
        .dyn_into()
        .map_err(|_| Error::Create(kind, format!("<{tag}> is something else here")))
}

/// What `RustInlay::view` gives GPUI: the inlay keeps `element` for as long as it lives.
pub fn pointer(element: &HtmlElement) -> Option<NonNull<c_void>> {
    Some(NonNull::from(element).cast())
}

/// Calls the method `name` of `object`, or fails as JavaScript does without one.
pub fn call(object: &JsValue, name: &str, arguments: &[&JsValue]) -> Result<JsValue, JsValue> {
    let method: Function = get(object, name)
        .dyn_into()
        .map_err(|_| JsValue::from_str(&format!("this browser has no {name}")))?;
    method.apply(object, &arguments.iter().copied().collect::<Array>())
}

/// A property; `undefined` where there is none.
pub fn get(object: &JsValue, name: &str) -> JsValue {
    Reflect::get(object, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

pub fn set(object: &JsValue, name: &str, value: &JsValue) {
    if let Err(error) = Reflect::set(object, &name.into(), value) {
        log::warn!("inlay: cannot set {name}: {}", message(&error));
    }
}

/// An error's `message`, or whatever else was thrown.
pub fn message(error: &JsValue) -> String {
    get(error, "message")
        .as_string()
        .or_else(|| error.as_string())
        .unwrap_or_else(|| format!("{error:?}"))
}

/// An event listener, removed when dropped.
pub struct Listener {
    target: EventTarget,
    event: &'static str,
    call: Closure<dyn Fn(Event)>,
}

impl Listener {
    pub fn new(target: &EventTarget, event: &'static str, call: impl Fn(Event) + 'static) -> Self {
        let call = Closure::new(call);
        target
            .add_event_listener_with_callback(event, call.as_ref().unchecked_ref())
            .ok();
        Self {
            target: target.clone(),
            event,
            call,
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.target
            .remove_event_listener_with_callback(self.event, self.call.as_ref().unchecked_ref())
            .ok();
    }
}
