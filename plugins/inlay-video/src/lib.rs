//! Video in a Parallax app: AVPlayer, Media3, Media Foundation, GStreamer. Inlays on `parallax-inlay` (docs/inlay.md).

mod fallback;
mod generated;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_family = "wasm")]
mod web;
#[cfg(target_os = "windows")]
mod windows;

pub use generated::*;
