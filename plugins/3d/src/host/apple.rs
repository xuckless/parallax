//! macOS and iOS: a plain `NSView` / `UIView`; wgpu (raw-window-metal) gives it a `CAMetalLayer` that follows its
//! bounds and scale, and GPUI places the view under its own (docs/native-view-apple.md).
//! Its row in docs/plugin-3d.md's targets.

use std::ptr::NonNull;

use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
use parallax::gpui::{App, NativeView, Window};
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};

use crate::Error;
use crate::host::{Drawable, Link};

pub fn backends() -> Vec<wgpu::Backends> {
    vec![wgpu::Backends::METAL]
}

/// The view needs nothing kept beside the host, which outlives every wgpu surface on it.
pub type Keep = ();

pub struct Host {
    view: Retained<AnyObject>,
}

impl Host {
    pub fn attach(window: &mut Window, cx: &mut App, _: Link) -> Result<(NativeView, Self), Error> {
        #[cfg(target_os = "macos")]
        // SAFETY: AppKit's own class, made and given a layer on the main thread, where GPUI runs.
        let view: Retained<AnyObject> = unsafe {
            let view: Retained<AnyObject> = msg_send![class!(NSView), new];
            let _: () = msg_send![&*view, setWantsLayer: true];
            view
        };
        #[cfg(target_os = "ios")]
        // SAFETY: UIKit's own class, made on the main thread, where GPUI runs.
        let view: Retained<AnyObject> = unsafe { msg_send![class!(UIView), new] };
        // SAFETY: a live view in no hierarchy, retained by the returned host, which the viewport drops after the
        // NativeView.
        let native = unsafe { NativeView::new(NonNull::from(&*view).cast(), window, cx) }
            .map_err(|error| Error::View(format!("{error:#}")))?;
        Ok((native, Self { view }))
    }

    pub fn ready(&mut self) -> bool {
        true
    }

    pub fn create_surface(&mut self, instance: &wgpu::Instance) -> Result<Drawable, Error> {
        let view = NonNull::from(&*self.view).cast();
        // wgpu needs the display handle with the window handle (it has none of its own to fall back on).
        #[cfg(target_os = "macos")]
        let (display, handle) = (
            RawDisplayHandle::AppKit(raw_window_handle::AppKitDisplayHandle::new()),
            RawWindowHandle::AppKit(raw_window_handle::AppKitWindowHandle::new(view)),
        );
        #[cfg(target_os = "ios")]
        let (display, handle) = (
            RawDisplayHandle::UiKit(raw_window_handle::UiKitDisplayHandle::new()),
            RawWindowHandle::UiKit(raw_window_handle::UiKitWindowHandle::new(view)),
        );
        // SAFETY: the view outlives the wgpu surface: the viewport drops its surface slot before the host.
        let surface = unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(display),
                raw_window_handle: handle,
            })
        }?;
        Ok(Drawable { surface, _keep: () })
    }

    pub fn surface_configured(&mut self) {}
}
