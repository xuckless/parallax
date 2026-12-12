//! Maps in a Parallax app: MapKit, Google Maps, MapLibre. Inlays on `parallax-inlay` (docs/inlay.md).

mod fallback;
mod generated;
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod hand;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod map;
#[cfg_attr(target_os = "linux", path = "linux/screen.rs")]
#[cfg_attr(target_os = "windows", path = "windows/screen.rs")]
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod screen;
#[cfg(target_family = "wasm")]
mod web;
#[cfg(target_os = "windows")]
mod windows;

pub use generated::*;
