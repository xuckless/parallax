//! Gaps on top of upstream gpui_web: the semantics DOM for screen readers, ported from Flutter's web engine and driven
//! by GPUI's AccessKit tree. How it works: `docs/web-a11y.md`. Apps use only the switch, [`set_semantics_mode`] and
//! [`SemanticsMode`]; `parallax::run` installs the tree.

#![warn(missing_docs)]

// Hidden: the tree's parts, public only for the ported Flutter tests in tests/ and the facade.
#[doc(hidden)]
pub mod semantics;

#[doc(hidden)]
#[cfg(target_family = "wasm")]
pub use semantics::Semantics;
pub use semantics::SemanticsMode;
#[cfg(target_family = "wasm")]
pub use semantics::set_semantics_mode;
