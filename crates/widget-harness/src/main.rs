//! Dev-only widget harness (docs/widget-harness.md): `cargo run -p widget-harness`.
#![allow(
    clippy::type_complexity,
    reason = "the subject tables hold plain fn pointers, spelled out so each row reads alone"
)]

#[cfg(target_os = "linux")]
mod check;
#[cfg(target_os = "linux")]
mod choice_subject;
#[cfg(target_os = "linux")]
mod glass_page;
#[cfg(target_os = "linux")]
mod harness;
#[cfg(target_os = "linux")]
mod notes;
#[cfg(target_os = "linux")]
mod review;
#[cfg(target_os = "linux")]
mod subject;
#[cfg(target_os = "linux")]
mod subjects;
#[cfg(target_os = "linux")]
mod timeline;
#[cfg(target_os = "linux")]
mod twin;

#[cfg(target_os = "linux")]
use parallax::gpui::{Bounds, WindowBounds, WindowOptions, prelude::*, px, size};
#[cfg(target_os = "linux")]
use parallax::widgets::{Appearance, Theme};

#[cfg(target_os = "linux")]
fn main() -> Result<(), parallax::platform::Error> {
    // A check prints its findings and nothing else (without a display wgpu reports its unused EGL context as an error).
    let logs = if check::asked() {
        "error,wgpu_hal=off"
    } else {
        "info,zbus=warn,tracing=warn"
    };
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(logs)).init();
    // --list, --check, --all and --plate draw offscreen, then exit: no window, no display.
    if let Some(code) = check::command() {
        std::process::exit(code);
    }
    let report = std::env::args().any(|a| a == "--report");
    let shot = std::env::args().any(|a| a == "--shot");
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let script = arg("--script");
    let frame: f64 = arg("--frame").and_then(|f| f.parse().ok()).unwrap_or(0.);
    if let Some(path) = arg("--glass-shot") {
        if let Err(e) = twin::glass_shot(&path, 1.) {
            eprintln!("glass shot: {e}");
        }
        return Ok(());
    }
    parallax::run(move |cx| {
        if let Ok(behaviour) = parallax::platform::behaviour::device_behaviour() {
            Theme::neutral(Appearance::Dark, &behaviour).set(cx);
        }
        let bounds = Bounds::centered(None, size(px(1720.), px(1060.)), cx);
        let opened = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                app_id: Some("parallax-widget-harness".into()),
                ..Default::default()
            },
            move |window, cx| {
                let h = cx.new(|cx| harness::Harness::new(false, window, cx));
                // --glass or --<widget> (a registered subject's name, lower-cased) opens on that page.
                let page = h.update(cx, |h, _| {
                    h.pages().into_iter().find(|p| {
                        let flag = format!("--{}", h.page_name(*p).to_lowercase());
                        std::env::args().any(|a| a == flag)
                    })
                });
                if let Some(page) = page {
                    h.update(cx, |h, cx| h.set_page(page, window, cx));
                }
                // --review: the review page, one widget at a time with its verdict.
                if std::env::args().any(|a| a == "--review") {
                    h.update(cx, |h, cx| {
                        h.review = Some(crate::review::Review::load());
                        cx.notify();
                    });
                }
                if report || shot || script.is_some() {
                    // Lets the first frame lay the slider out, then runs every scripted motion's report.
                    let target = h.clone();
                    window.on_next_frame(move |window, cx| {
                        window.on_next_frame(move |window, cx| {
                            target.update(cx, |h, cx| {
                                if report {
                                    h.run_all_pub(window, cx);
                                }
                                if let Some(name) = &script {
                                    h.script_at(name, frame, window, cx);
                                }
                                if shot {
                                    h.send_pub(window, cx);
                                }
                            });
                        });
                        let _ = cx;
                    });
                }
                h
            },
        );
        // The window opens asynchronously; the detached task keeps the request alive.
        cx.spawn(async move |_| {
            if let Err(error) = opened.await {
                log::error!("harness: no window: {error}");
            }
        })
        .detach();
        cx.activate(true);
    })
}

/// The harness reads pixels through the Linux headless renderer (src/twin.rs); elsewhere it only says so.
#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("widget-harness runs on the Linux desktop only (docs/widget-harness.md)");
}
