//! The platform surface a viewport draws into, one module per target, each with the same three calls:
//! `Host::attach` (make the platform view and attach it as a `NativeView`), `poll` (whether it can be drawn to now)
//! and `create_surface` (a wgpu surface on it), and `BACKENDS`, the wgpu backends that can present there.
//! A new target: a module here with the same items, and its row in lib.rs's table.

#[cfg(target_os = "android")]
mod android;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod apple;
#[cfg(not(any(
    target_os = "android",
    target_os = "macos",
    target_os = "ios",
    target_os = "linux",
    target_family = "wasm",
    target_os = "windows"
)))]
mod none;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_family = "wasm")]
mod web;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "android")]
pub use android::{BACKENDS, Host};
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub use apple::{BACKENDS, Host};
#[cfg(not(any(
    target_os = "android",
    target_os = "macos",
    target_os = "ios",
    target_os = "linux",
    target_family = "wasm",
    target_os = "windows"
)))]
pub use none::{BACKENDS, Host};
#[cfg(target_os = "linux")]
pub use wayland::{BACKENDS, Host};
#[cfg(target_family = "wasm")]
pub use web::{BACKENDS, Host};
#[cfg(target_os = "windows")]
pub use windows::{BACKENDS, Host};
