//! A web page in a Parallax app: WKWebView, Android's WebView, WebView2, WPE WebKit. Inlays on `parallax-inlay` (docs/inlay.md).

mod fallback;
mod generated;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod session;
#[cfg(target_family = "wasm")]
mod web;
#[cfg(target_os = "windows")]
mod windows;

pub use generated::*;
