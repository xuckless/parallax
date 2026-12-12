//! What the kinds' Rust on the web shares: elements, their listeners, and calls web-sys has no stable binding for
//! (docs/inlay-media-web.md).

use std::ffi::c_void;
use std::ptr::NonNull;

use js_sys::{Array, Function, Promise, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Document, Event, EventTarget, HtmlElement, Node};

use crate::Error;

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
    let refused = |error: JsValue| Error::CreationFailed(kind, message(&error));
    let element = document()
        .ok_or_else(|| Error::CreationFailed(kind, "no document".into()))?
        .create_element(tag)
        .map_err(refused)?;
    for (name, value) in attributes {
        element.set_attribute(name, value).map_err(refused)?;
    }
    element
        .dyn_into()
        .map_err(|_| Error::CreationFailed(kind, format!("<{tag}> is something else here")))
}

/// What `InlayImplementedInRust::view` gives GPUI: the inlay keeps `element` for as long as it lives.
pub fn pointer(element: &HtmlElement) -> Option<NonNull<c_void>> {
    Some(NonNull::from(element).cast())
}

/// Moves `child` into `parent`, its state with it where the browser can (`moveBefore`): elsewhere a moved iframe loads
/// its page again and a video leaves picture in picture. A video plays on either way. Whether it kept its state.
pub fn adopt(parent: &Node, child: &Node) -> bool {
    // It refuses a node that enters or leaves the document.
    if call(parent, "moveBefore", &[child, &JsValue::NULL]).is_ok() {
        return true;
    }
    if let Err(error) = parent.append_child(child) {
        log::error!("inlay: cannot move an element: {}", message(&error));
    }
    false
}

/// Keeps an element no view shows in the page: only there does an iframe live and a video play on.
pub fn park(child: &Node) -> bool {
    let Some((document, body)) =
        document().and_then(|document| Some((document.clone(), document.body()?)))
    else {
        return false;
    };
    // One holder for every parked element, made by the first.
    let holder = match document.query_selector("body > parallax-parked") {
        Ok(Some(holder)) => holder,
        _ => {
            let Ok(holder) = document.create_element("parallax-parked") else {
                return false;
            };
            holder.set_attribute("style", "display:none").ok();
            body.append_child(&holder).ok();
            holder
        }
    };
    adopt(&holder, child)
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

pub async fn sleep(ms: f64) {
    let woken = Promise::new(&mut |resolve, _| {
        if let Some(page) = web_sys::window() {
            page.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms as i32)
                .ok();
        }
    });
    JsFuture::from(woken).await.ok();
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
