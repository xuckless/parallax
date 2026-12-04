//! The platform surface a viewport draws into, one module per target (`target`, its rows below; the targets and what
//! each shows: docs/plugin-3d.md). Every module has the same items:
//!
//! - `Host::attach(window, cx, link)`: make the platform view and attach it as a `NativeView`.
//! - `Host::ready()`: whether the platform has a surface to draw into now (only Android's comes and goes).
//! - `Host::create_surface(instance)`: a [`Drawable`] on it.
//! - `Host::surface_configured()`: called after a surface's first configure (and each one wgpu asked for again).
//! - `Keep`: what a wgpu surface holds of the platform window under it.
//! - `backends()`: the wgpu backends that can present there, in the order to try them.
//!
//! A new target: a module with the same items and its row here.

use std::cell::RefCell;
use std::rc::Weak;

#[cfg_attr(target_os = "android", path = "host/android.rs")]
#[cfg_attr(any(target_os = "macos", target_os = "ios"), path = "host/apple.rs")]
#[cfg_attr(target_os = "linux", path = "host/wayland.rs")]
#[cfg_attr(target_family = "wasm", path = "host/web.rs")]
#[cfg_attr(target_os = "windows", path = "host/windows.rs")]
#[cfg_attr(
    not(any(
        target_os = "android",
        target_os = "macos",
        target_os = "ios",
        target_os = "linux",
        target_family = "wasm",
        target_os = "windows"
    )),
    path = "host/none.rs"
)]
mod target;

pub use target::{Host, backends};

use crate::gpu::Slot;

/// A wgpu surface and what keeps the platform window under it alive. Fields drop in order: the surface first.
pub struct Drawable {
    pub surface: wgpu::Surface<'static>,
    pub _keep: target::Keep,
}

/// What a host tells its viewport from platform callbacks that cannot reach GPUI (they run inside the platform's or
/// GPUI's own handling): sent over a channel the viewport reads on the main thread.
pub enum Event {
    /// The platform's surface came (Android): paint again to draw into it.
    #[cfg_attr(not(target_os = "android"), expect(dead_code))]
    Surface,
    /// GPUI's DirectComposition device was replaced (Windows): the view must be made again on the new one.
    #[cfg_attr(not(target_os = "windows"), expect(dead_code))]
    Composition,
    /// The GPU device was lost.
    DeviceLost(String),
}

/// What a host gets from its viewport.
pub struct Link {
    /// The viewport's surface, which Android's `surfaceDestroyed` empties before it returns.
    #[cfg_attr(not(target_os = "android"), expect(dead_code))]
    pub slot: Weak<RefCell<Slot>>,
    #[cfg_attr(
        not(any(target_os = "android", target_os = "windows")),
        expect(dead_code)
    )]
    pub events: async_channel::Sender<Event>,
}
