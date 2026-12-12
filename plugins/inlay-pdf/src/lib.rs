//! PDF pages in a Parallax app: PDFKit, Android's PdfRenderer, PDFium. Inlays on `parallax-inlay` (docs/inlay.md).

mod fallback;
mod generated;
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod hand;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod viewer;
#[cfg(target_family = "wasm")]
mod web;
#[cfg(target_os = "windows")]
mod windows;

pub use generated::*;
