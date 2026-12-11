//! The web (docs/native-view-web.md): an `<iframe srcdoc>` showing the shared page, under GPUI's canvas. The page
//! is same-origin, so each of its frames writes its count to the iframe's `data-frames`, which the card reads.

use std::ptr::NonNull;

use parallax::gpui::{App, NativeView, Window, rgb};
use wasm_bindgen::JsCast as _;
use web_sys::HtmlElement;

use super::{GROUND, Native, PAGE};

/// The iframe's attributes: no border, filling its slot. To add one: a row.
const ATTRIBUTES: [(&str, &str); 3] = [
    ("title", "A web page drawing its own frames"),
    ("srcdoc", PAGE),
    (
        "style",
        "border:0;width:100%;height:100%;display:block;background:#0b0b0c",
    ),
];

pub fn make(window: &mut Window, cx: &mut App) -> Result<Native, String> {
    let js = |error: wasm_bindgen::JsValue| format!("{error:?}");
    let document = web_sys::window()
        .and_then(|page| page.document())
        .ok_or("no document")?;
    let frame: HtmlElement = document
        .create_element("iframe")
        .map_err(js)?
        .dyn_into()
        .map_err(|_| "<iframe> is not an HTMLElement")?;
    for (name, value) in ATTRIBUTES {
        frame.set_attribute(name, value).map_err(js)?;
    }
    // SAFETY: a live HtmlElement, borrowed for the call; GPUI keeps its own reference.
    let view = unsafe { NativeView::new(NonNull::from(&frame).cast(), window, cx) }
        .map_err(|error| format!("{error:#}"))?;
    view.set_background(rgb(GROUND), cx);
    view.set_accessibility_label("A web page drawing its own frames");
    let counted = frame.clone();
    Ok(Native {
        view,
        frames: Some(Box::new(move || {
            counted
                .get_attribute("data-frames")
                .and_then(|n| n.parse().ok())
                .unwrap_or(0)
        })),
        extra: None,
        _keep: Box::new(frame),
    })
}
