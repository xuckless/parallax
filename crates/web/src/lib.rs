//! Gaps on top of upstream gpui_web: the semantics DOM for screen readers, ported from Flutter's web engine and driven
//! by GPUI's AccessKit tree. How it works: `docs/web-a11y.md`. Apps use only the switch, [`set_semantics_mode`] and
//! [`SemanticsMode`]; `parallax::run` installs the tree.

#![warn(missing_docs)]

// Hidden: the tree's parts, public only for the ported Flutter tests in tests/ and the facade.
#[doc(hidden)]
pub mod semantics;

/// The canvas a GPUI window draws into, appended to `<body>` when the window opens: move it into the element the
/// window belongs in, for many windows on one page (docs/web-islands.md).
#[cfg(target_family = "wasm")]
pub use gpui_web::window_canvas;
#[doc(hidden)]
#[cfg(target_family = "wasm")]
pub use semantics::Semantics;
pub use semantics::SemanticsMode;
#[cfg(target_family = "wasm")]
pub use semantics::set_semantics_mode;
