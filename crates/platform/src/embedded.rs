//! GPUI inside an app someone else wrote: its platform, started without owning the app (patch 0189), and what the
//! host places for each window. Hidden: the facade's `parallax::native_island` is what apps use
//! (docs/native-islands.md).

use std::{ffi::c_void, ptr::NonNull, rc::Rc};

use gpui::{Platform, Window, WindowVisibility};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// The current target's platform for an app that owns its own `main`: `Platform::run` launches and returns.
pub fn platform() -> Rc<dyn Platform> {
    let platform = crate::ios_platform();
    platform.set_runs_inside_host_app();
    Rc::new(platform)
}

/// What the host places for `window`: GPUI's view and the `UIViewController` that has it. Alive while the window is.
#[derive(Clone, Copy)]
pub struct Placed {
    /// Names the window to [`set_window_visibility`].
    pub view: NonNull<c_void>,
    /// What the host adds to its own.
    pub controller: NonNull<c_void>,
}

impl Placed {
    /// `None` for a window that is not the embedded platform's.
    pub fn of(window: &Window) -> Option<Self> {
        match HasWindowHandle::window_handle(window).ok()?.as_raw() {
            RawWindowHandle::UiKit(handle) => Some(Self {
                view: handle.ui_view,
                controller: handle.ui_view_controller?,
            }),
            _ => None,
        }
    }
}

/// Whether the host shows the window of `view`: one it does not draws no frames. GPUI's window hears of it at once, so
/// never from inside an update.
pub fn set_window_visibility(view: NonNull<c_void>, visibility: WindowVisibility) {
    gpui_ios::set_hosted_window_visibility(view, visibility);
}
