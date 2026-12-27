//! Each request, answered.

use std::cell::RefCell;
use std::time::Duration;

use gpui::{AnyWindowHandle, App, AppContext as _, AsyncApp, Bounds, Pixels, Window, point, px};
use parallax_widgets::inspector::{StackBoxes, measure_stacks};
use serde_json::{Value, json};

use super::frames::{Frames, POLL, SETTLE, still};
use super::selector::Selector;
use super::{change, input, logs, tree};
use crate::protocol::{
    Acted, Failure, LayoutBox, LayoutChild, MAX_WAIT_MS, Point, Rect, Request, Target, WindowInfo,
};

/// Does what `request` asks in the window `id`.
pub(super) async fn answer(
    request: Request,
    id: Option<u64>,
    frames: &RefCell<Frames>,
    cx: &mut AsyncApp,
) -> Result<Value, Failure> {
    // The three that need no window.
    let request = match request {
        Request::Windows => return Ok(json!(cx.update(windows))),
        Request::Logs { lines } => return Ok(json!(logs::last(lines)?)),
        Request::Change { change } => return Ok(json!(change::show(change, frames, cx).await?)),
        other => other,
    };
    let window = cx.update(|cx| pick_window(id, cx))?;
    let (at, handled) = match request {
        Request::Windows | Request::Logs { .. } | Request::Change { .. } => return Ok(Value::Null),
        Request::Tree { selector } => {
            let selector = selector.as_deref().map(Selector::parse).transpose()?;
            let root = with_window(window, cx, |window, cx| tree::window_tree(window, cx))??;
            return Ok(match selector {
                Some(selector) => json!(selector.find_one(&root)?),
                None => json!(root),
            });
        }
        Request::Layout => return Ok(json!(layout(window, cx).await?)),
        Request::Screenshot => {
            return Ok(json!(with_window(window, cx, |window, _| screenshot(
                window
            ))??));
        }
        Request::FrameTimes => {
            return Ok(json!(frames.borrow_mut().times(window.window_id())));
        }
        Request::WaitFor {
            selector,
            gone,
            timeout_ms,
        } => {
            wait_for(&selector, gone, timeout_ms, window, cx).await?;
            return Ok(Value::Null);
        }
        Request::WaitUntilIdle { timeout_ms } => {
            let timeout_ms = timeout_ms.min(MAX_WAIT_MS);
            let limit = Duration::from_millis(timeout_ms);
            return match still(window.window_id(), limit, frames, cx).await {
                true => Ok(Value::Null),
                false => Err(Failure::TimedOut {
                    what: "the window still draws new frames".into(),
                    timeout_ms,
                }),
            };
        }
        Request::Tap { at } => {
            let at = place(&at, window, cx)?;
            input::tap(pixels(at), window, cx).await?;
            (Some(at), true)
        }
        Request::LongPress { at } => {
            let at = place(&at, window, cx)?;
            input::long_press(pixels(at), window, cx).await?;
            (Some(at), true)
        }
        Request::Type { text, into } => {
            let at = into.map(|into| place(&into, window, cx)).transpose()?;
            if let Some(at) = at {
                input::tap(pixels(at), window, cx).await?;
                still(window.window_id(), SETTLE, frames, cx).await;
            }
            input::type_text(&text, window, cx).await?;
            (at, true)
        }
        Request::Scroll { at, right, down } => {
            let at = match at {
                Some(at) => place(&at, window, cx)?,
                None => with_window(window, cx, |window, _| {
                    let size = window.viewport_size();
                    Point {
                        x: f32::from(size.width) / 2.,
                        y: f32::from(size.height) / 2.,
                    }
                })?,
            };
            with_window(window, cx, |window, cx| {
                input::scroll(pixels(at), (right, down), window, cx)
            })?;
            (Some(at), true)
        }
        Request::Drag { from, to } => {
            let (from, to) = (place(&from, window, cx)?, place(&to, window, cx)?);
            input::drag(pixels(from), pixels(to), window, cx).await?;
            (Some(to), true)
        }
        Request::Key { key } => {
            let handled = with_window(window, cx, |window, cx| {
                Ok(input::press_key(input::keystroke(&key, cx)?, window, cx))
            })??;
            (None, handled)
        }
        Request::Back => (None, with_window(window, cx, input::back)?),
    };
    let settled = still(window.window_id(), SETTLE, frames, cx).await;
    Ok(json!(Acted {
        at,
        handled,
        settled
    }))
}

/// Runs `f` on the window; [`Failure::NoWindow`] once it has closed.
pub(super) fn with_window<R>(
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
    f: impl FnOnce(&mut Window, &mut App) -> R,
) -> Result<R, Failure> {
    cx.update_window(window, |_, window, cx| f(window, cx))
        .map_err(|_| Failure::NoWindow {
            message: "the window has closed".into(),
        })
}

fn windows(cx: &mut App) -> Vec<WindowInfo> {
    let active = cx.active_window().map(|window| window.window_id());
    cx.windows()
        .into_iter()
        .filter_map(|handle| {
            let id = handle.window_id();
            handle
                .update(cx, |_, window, _| {
                    let size = window.viewport_size();
                    WindowInfo {
                        id: id.as_u64(),
                        title: window.window_title(),
                        active: active == Some(id),
                        width: size.width.into(),
                        height: size.height.into(),
                        scale: window.scale_factor(),
                    }
                })
                .ok()
        })
        .collect()
}

/// The window named, else the active one, else the only one.
fn pick_window(id: Option<u64>, cx: &mut App) -> Result<AnyWindowHandle, Failure> {
    let open = cx.windows();
    let found = match (id, &open[..]) {
        (Some(id), _) => open.iter().find(|w| w.window_id().as_u64() == id).copied(),
        (None, [only]) => Some(*only),
        (None, _) => cx.active_window(),
    };
    found.ok_or_else(|| {
        let named: Vec<String> = windows(cx)
            .iter()
            .map(|window| format!("{} ({:?})", window.id, window.title))
            .collect();
        Failure::NoWindow {
            message: match named.is_empty() {
                true => "the app has no window open".into(),
                false => format!("name the window, one of: {}", named.join(", ")),
            },
        }
    })
}

fn pixels(at: Point) -> gpui::Point<Pixels> {
    point(px(at.x), px(at.y))
}

fn rect(bounds: Bounds<Pixels>) -> Rect {
    Rect {
        x: bounds.origin.x.into(),
        y: bounds.origin.y.into(),
        width: bounds.size.width.into(),
        height: bounds.size.height.into(),
    }
}

/// The point `target` means now.
fn place(target: &Target, window: AnyWindowHandle, cx: &mut AsyncApp) -> Result<Point, Failure> {
    let selector = match target {
        Target::Point(at) => return Ok(*at),
        Target::Selector(selector) => selector,
    };
    let parsed = Selector::parse(selector)?;
    let root = with_window(window, cx, |window, cx| tree::window_tree(window, cx))??;
    let node = parsed.find_one(&root)?;
    node.visible
        .map(Rect::center)
        .ok_or_else(|| Failure::OutOfView {
            selector: selector.clone(),
        })
}

/// Waits until `selector` names something that shows, or nothing that does.
async fn wait_for(
    selector: &str,
    gone: bool,
    timeout_ms: u64,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Result<(), Failure> {
    let timeout_ms = timeout_ms.min(MAX_WAIT_MS);
    let parsed = Selector::parse(selector)?;
    let clock = cx.background_executor().clone();
    let start = clock.now();
    loop {
        let root = with_window(window, cx, |window, cx| tree::window_tree(window, cx))??;
        let shows = parsed.find_all(&root).iter().any(|n| n.visible.is_some());
        if shows != gone {
            return Ok(());
        }
        if clock.now().saturating_duration_since(start) >= Duration::from_millis(timeout_ms) {
            // What does show helps more than the time does; it says so when something was to come.
            return match parsed.find_one(&root) {
                Err(error @ Failure::NoMatch { .. }) if !gone => Err(error),
                _ => Err(Failure::TimedOut {
                    what: match gone {
                        true => format!("`{selector}` still shows"),
                        false => format!("`{selector}` does not show"),
                    },
                    timeout_ms,
                }),
            };
        }
        clock.timer(POLL).await;
    }
}

/// The stacks' boxes of the next frame.
async fn layout(window: AnyWindowHandle, cx: &mut AsyncApp) -> Result<Vec<LayoutBox>, Failure> {
    let (send, measured) = async_channel::bounded::<Vec<StackBoxes>>(1);
    with_window(window, cx, |window, cx| {
        measure_stacks(window, cx, move |boxes, _| {
            // The request may have been given up on.
            let _ = send.try_send(boxes);
        });
    })?;
    let clock = cx.background_executor().clone();
    let start = clock.now();
    let boxes = loop {
        match measured.try_recv() {
            Ok(boxes) => break boxes,
            Err(_) if clock.now().saturating_duration_since(start) < SETTLE => {
                clock.timer(POLL).await;
            }
            Err(_) => {
                return Err(Failure::NotAvailable {
                    what: "the layout".into(),
                    reason: "the window draws no frames: it is hidden or covered".into(),
                });
            }
        }
    };
    Ok(boxes
        .into_iter()
        .map(|stack| LayoutBox {
            bounds: rect(stack.bounds),
            padding: [
                stack.padding.top.into(),
                stack.padding.right.into(),
                stack.padding.bottom.into(),
                stack.padding.left.into(),
            ],
            gaps: stack.gaps.into_iter().map(rect).collect(),
            children: stack
                .children
                .into_iter()
                .map(|(bounds, overflow)| LayoutChild {
                    bounds: rect(bounds),
                    overflow: overflow.into(),
                })
                .collect(),
        })
        .collect())
}

/// Another way to a picture, by target. To add a target: a row.
const PICTURE_ELSEWHERE: &str = cfg_select! {
    target_os = "android" => "`adb exec-out screencap -p > shot.png`",
    target_os = "ios" => "`xcrun simctl io booted screenshot shot.png`",
    target_family = "wasm" => "the browser's own screenshot",
    target_os = "linux" => "`cargo parallax shot`, which starts the app anew",
    _ => "the system's own screenshot",
};

fn no_screenshot(reason: &str) -> Failure {
    Failure::NotAvailable {
        what: "a screenshot".into(),
        reason: format!("{reason}; use {PICTURE_ELSEWHERE}"),
    }
}

/// The last frame's pixels, read back from the renderer: macOS and Windows, the two GPUI has it for in an open window.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn screenshot(window: &Window) -> Result<crate::protocol::Screenshot, Failure> {
    use base64::Engine as _;
    let failed = |error: String| no_screenshot(&error);
    let pixels = window
        .render_to_image()
        .map_err(|error| failed(format!("{error:#}")))?;
    let size = pixels.size();
    let (width, height) = (size.width.0 as u32, size.height.0 as u32);
    let mut rgba = pixels.into_bytes();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let mut png = Vec::new();
    image::ImageEncoder::write_image(
        image::codecs::png::PngEncoder::new(&mut png),
        &rgba,
        width,
        height,
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|error| failed(error.to_string()))?;
    Ok(crate::protocol::Screenshot {
        width,
        height,
        png_base64: base64::engine::general_purpose::STANDARD.encode(png),
    })
}

/// GPUI's wgpu windows, and its iOS ones, have no way to read a frame back.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn screenshot(_window: &Window) -> Result<Value, Failure> {
    Err(no_screenshot(
        "GPUI can't read an open window's frame back on this target",
    ))
}
