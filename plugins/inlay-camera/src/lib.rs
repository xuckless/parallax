//! The camera in a Parallax app: preview, photos and code scanning. Inlays on `parallax-inlay` (docs/inlay.md).

mod fallback;
mod generated;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod scan;
#[cfg(target_family = "wasm")]
mod web;
#[cfg(target_os = "windows")]
mod windows;

pub use generated::*;
