//! The web's way in: a page can't listen, so it connects to the `cargo parallax run web --inspect` that serves it, on its
//! own origin. The server puts a token in the page's `<meta>`; it makes this page the one that answers, and opens nothing
//! by itself (docs/cli-inspect.md#security).

use gpui::App;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{MessageEvent, WebSocket};

use crate::Job;
use crate::protocol::{
    AppMessage, ClientMessage, PAGE_PATH, PAGE_TOKEN_META, PROTOCOL_VERSION, PageHello,
};

/// Connects, when the page's server inspects; for the life of the page.
pub(super) fn connect(jobs: async_channel::Sender<Job>, cx: &App) -> Result<(), String> {
    let failed = |error: JsValue| format!("no connection to the dev server: {error:?}");
    let window = web_sys::window().ok_or("no window")?;
    let token = window
        .document()
        .and_then(|document| {
            document
                .query_selector(&format!("meta[name={PAGE_TOKEN_META}]"))
                .ok()?
        })
        .and_then(|meta| meta.get_attribute("content"))
        .ok_or(
            "the page's server does not inspect; serve it with cargo parallax run web --inspect",
        )?;
    let location = window.location();
    let scheme = match location.protocol().map_err(failed)?.as_str() {
        "https:" => "wss",
        _ => "ws",
    };
    let host = location.host().map_err(failed)?;
    let socket = WebSocket::new(&format!("{scheme}://{host}{PAGE_PATH}")).map_err(failed)?;

    let hello = to_text(&PageHello {
        protocol: PROTOCOL_VERSION,
        token,
    });
    let opened = {
        let socket = socket.clone();
        Closure::<dyn FnMut()>::new(move || send(&socket, &hello))
    };
    socket.set_onopen(Some(opened.as_ref().unchecked_ref()));

    // The answers, back from GPUI's tasks to the socket, which only this thread's tasks may touch.
    let (answers, answered) = async_channel::unbounded::<String>();
    let received = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
        let message = event
            .data()
            .as_string()
            .and_then(|text| serde_json::from_str(&text).ok());
        let Some(ClientMessage::Request {
            id,
            window,
            request,
        }) = message
        else {
            return log::error!("cargo parallax inspect: a message the page can't read");
        };
        let answers = answers.clone();
        // Both channels live as long as the page.
        let _ = jobs.try_send(Job {
            window,
            request,
            reply: Box::new(move |outcome| {
                let _ = answers.try_send(to_text(&AppMessage::Reply { id, outcome }));
            }),
        });
    });
    socket.set_onmessage(Some(received.as_ref().unchecked_ref()));
    // The page's own: the browser drops both with it.
    opened.forget();
    received.forget();
    cx.spawn(async move |_| {
        while let Ok(text) = answered.recv().await {
            send(&socket, &text);
        }
    })
    .detach();
    Ok(())
}

fn send(socket: &WebSocket, text: &str) {
    if let Err(error) = socket.send_with_str(text) {
        log::error!("cargo parallax inspect: the dev server is gone: {error:?}");
    }
}

/// The messages are plain data; one that did not serialize would be an empty text, which the server refuses.
fn to_text(message: &impl serde::Serialize) -> String {
    serde_json::to_string(message).unwrap_or_default()
}
