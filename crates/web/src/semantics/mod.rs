//! The web semantics tree: a hidden ARIA DOM over GPUI's canvas, built from GPUI's AccessKit tree, so screen readers
//! read and drive a GPUI app in the browser. Ported from Flutter's web engine
//! (`lib/web_ui/lib/src/engine/semantics/`, see `third_party/flutter/PORTED.md`); `docs/web-a11y.md` explains it.
//!
//! The pure parts (which role a node takes, child moves, placements, the enabler's and the mode's decisions) build
//! and test on every target; the DOM parts only on the web.

pub mod children;
pub mod helper;
pub mod label;
pub mod mode;
pub mod node;
pub mod object;
pub mod role;

#[cfg(target_family = "wasm")]
pub mod accessibility;
#[cfg(target_family = "wasm")]
pub mod behaviors;
#[cfg(target_family = "wasm")]
pub mod dom;
#[cfg(target_family = "wasm")]
pub mod host;
#[cfg(target_family = "wasm")]
pub mod owner;
#[cfg(target_family = "wasm")]
pub mod roles;
#[cfg(target_family = "wasm")]
pub mod text_field;

pub use mode::SemanticsMode;

#[cfg(target_family = "wasm")]
pub use host::{Semantics, set_semantics_mode};
