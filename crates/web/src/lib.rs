//! Gaps on top of upstream gpui_web: the semantics DOM for screen readers ([`semantics`]), ported from Flutter's
//! web engine and driven by GPUI's AccessKit tree. How it works: `docs/web-a11y.md`.

pub mod semantics;

pub use semantics::SemanticsMode;
#[cfg(target_family = "wasm")]
pub use semantics::{Semantics, set_semantics_mode};
