//! Inlays: real OS views inside a Parallax app. An [`Inlay`] shows a *kind* (a switch, a map, a video, a glass tab
//! bar) as an ordinary element: GPUI lays it out, clips it, and covers it with whatever is painted later, through a
//! hole of any shape. Views are pooled, made ahead, measured once, and told of a frame's changes in one batch, so the
//! cost follows what is on screen. How it works: docs/inlay.md in the Parallax repository.
//!
//! Kinds come from plugins on this crate (`parallax-inlay-controls`, …), each one spec file from which `cargo
//! parallax inlays` generates the Rust, Swift and Kotlin ends (docs/inlay-specs.md).
//!
//! `windows`, `linux` and `web` are what Parallax's own kinds share there: hidden, and outside the API's promise
//! (docs/api-stability.md).

mod asset;
mod engine;
mod group;
mod hear;
mod host;
mod icon;
mod inlay;
mod kind;
#[cfg(target_os = "linux")]
#[doc(hidden)]
pub mod linux;
mod object;
mod paint;
pub mod value;
#[cfg(target_family = "wasm")]
#[doc(hidden)]
pub mod web;
#[cfg(target_os = "windows")]
#[doc(hidden)]
pub mod windows;
mod wire;

pub use asset::asset;
pub use group::InlayGroup;
pub use host::{Emitter, Peers, RustInlay};
pub use icon::Icon;
pub use inlay::{Inlay, InlayRef};
pub use kind::{
    Axes, Emit, Input, Keep, Kind, KindSpec, Layer, ObjectKind, RustFactory, ViewKind, ViewSpec,
};
pub use object::Object;
// The lifecycle table, the facade's: the native islands run on it too.
use parallax::life;
pub use parallax::life::Sight;
pub use wire::Id;

/// What can go wrong making or telling an inlay.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("this target has no OS view for `{0}`")]
    Unsupported(&'static str),
    #[error("the OS could not make a `{0}`: {1}")]
    Create(&'static str, String),
    #[error("the window cannot show the view: {0}")]
    Attach(String),
    #[error("the `{0}` inlay has no view now")]
    NotLive(&'static str),
}
