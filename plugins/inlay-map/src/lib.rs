//! Maps in a Parallax app: MapKit, Google Maps, MapLibre. Inlays on `parallax-inlay` (docs/inlay.md).

mod fallback;
mod generated;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "windows")]
mod map;
#[cfg(target_os = "windows")]
#[path = "windows/screen.rs"]
mod screen;
#[cfg(target_family = "wasm")]
mod web;
#[cfg(target_os = "windows")]
mod windows;

pub use generated::*;
