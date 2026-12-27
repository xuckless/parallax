//! What `cargo parallax dev` changes in the running app (docs/cli-dev.md).

use std::cell::RefCell;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use gpui::AsyncApp;
use parallax_widgets::dev;

use super::frames::{Frames, next_frame};
use crate::protocol::{Change, Failure, Shown};

/// Puts `change` into the app and waits for the frame that shows it.
pub(super) async fn show(
    change: Change,
    frames: &RefCell<Frames>,
    cx: &mut AsyncApp,
) -> Result<Shown, Failure> {
    let start = cx.background_executor().now();
    // What may not parse → the file it is, and what came of it: the app shows an error as the terminal does.
    let (file, read) = match change {
        Change::Theme { file, text } => {
            let read = cx.update(|cx| dev::set_theme_file(&text, cx));
            (file, read.map_err(|error| error.to_string()))
        }
        Change::Picture { path, base64 } => {
            let read = STANDARD
                .decode(base64)
                .map_err(|error| error.to_string())
                .and_then(|bytes| cx.update(|cx| dev::set_picture(&path, bytes, cx)));
            (path, read)
        }
        Change::Strings { strings } => {
            cx.update(|cx| dev::set_strings(strings, cx));
            return Ok(next_frame(start, frames, cx).await);
        }
        Change::Problem { file, problem } => {
            cx.update(|cx| dev::set_problem(&file, problem, cx));
            return Ok(Shown { after_ms: None });
        }
        Change::ReloadPage => return reload_page(cx),
    };
    let problem = read.as_ref().err().cloned();
    cx.update(|cx| dev::set_problem(&file, problem, cx));
    match read {
        Ok(()) => Ok(next_frame(start, frames, cx).await),
        Err(message) => Err(Failure::BadFile { message }),
    }
}

#[cfg(target_family = "wasm")]
fn reload_page(cx: &mut AsyncApp) -> Result<Shown, Failure> {
    // Once the answer is on its way: the reload ends the page's connection.
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(1))
            .await;
        if let Some(window) = web_sys::window()
            && let Err(error) = window.location().reload()
        {
            log::error!("cannot reload the page: {error:?}");
        }
    })
    .detach();
    Ok(Shown { after_ms: None })
}

#[cfg(not(target_family = "wasm"))]
fn reload_page(_: &mut AsyncApp) -> Result<Shown, Failure> {
    Err(Failure::NotAvailable {
        what: "reloading the page".into(),
        reason: "this app is no page; start it again".into(),
    })
}
