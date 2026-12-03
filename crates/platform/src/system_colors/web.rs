//! The web's shell: a CSS system colour is read from a probe element's computed `color`, in the window's colour
//! scheme (`color-scheme: light` or `dark`, so `Canvas` and `CanvasText` follow GPUI's appearance); contrast is
//! `prefers-contrast: more`, watched with `matchMedia`. Browsers fire no event when the OS accent changes, so the
//! accent is re-read on each appearance or contrast change.

use futures::channel::mpsc::UnboundedSender;
use gpui::{App, Hsla, Window};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::closure::Closure;

use super::{Contrast, Scheme, Signal, convert};

const MORE_CONTRAST: &str = "(prefers-contrast: more)";

#[derive(Debug, Clone, Copy)]
pub(super) struct State;

/// Nothing to keep: every read asks the OS.
pub(super) const INITIAL: State = State;

/// `name` through a probe `<div>` in the document: `None` when the browser rejects the name (the style stays
/// empty) or has no document.
pub(super) fn read(window: &Window, _: &State, name: &str) -> Option<Hsla> {
    let document = web_sys::window()?.document()?;
    let probe = document
        .create_element("div")
        .ok()?
        .dyn_into::<web_sys::HtmlElement>()
        .ok()?;
    let style = probe.style();
    let scheme = match Scheme::of(window.appearance()) {
        Scheme::Light => "light",
        Scheme::Dark => "dark",
    };
    style.set_property("display", "none").ok()?;
    style.set_property("color-scheme", scheme).ok()?;
    style.set_property("color", name).ok()?;
    if style.get_property_value("color").ok()?.is_empty() {
        return None; // Not a colour this browser knows.
    }
    let parent = document.document_element()?;
    parent.append_child(&probe).ok()?;
    let computed = web_sys::window()?
        .get_computed_style(&probe)
        .ok()
        .flatten()
        .and_then(|computed| computed.get_property_value("color").ok());
    probe.remove();
    convert::css_color(&computed?)
}

pub(super) fn contrast(_: &Window, _: &State) -> Contrast {
    let more = web_sys::window()
        .and_then(|window| window.match_media(MORE_CONTRAST).ok().flatten())
        .is_some_and(|query| query.matches());
    match more {
        true => Contrast::More,
        false => Contrast::Standard,
    }
}

/// The `prefers-contrast` listener; dropping it removes the listener.
pub(super) struct Watch {
    listening: Option<(web_sys::MediaQueryList, Closure<dyn FnMut()>)>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        if let Some((query, listener)) = &self.listening {
            let _ = query
                .remove_event_listener_with_callback("change", listener.as_ref().unchecked_ref());
        }
    }
}

pub(super) fn watch(_: &Window, _: &App, send: UnboundedSender<Signal>) -> Watch {
    let listener = Closure::<dyn FnMut()>::new(move || {
        let _ = send.unbounded_send(Signal::Os(State));
    });
    let listening = web_sys::window()
        .and_then(|window| window.match_media(MORE_CONTRAST).ok().flatten())
        .filter(|query| {
            query
                .add_event_listener_with_callback("change", listener.as_ref().unchecked_ref())
                .is_ok()
        })
        .map(|query| (query, listener));
    Watch { listening }
}
