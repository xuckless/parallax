//! macOS and iOS: a plain `NSView` / `UIView`; wgpu (raw-window-metal) gives it a `CAMetalLayer` that follows its
//! bounds and scale, and GPUI places the view under its own (docs/native-view-apple.md).

use std::ptr::NonNull;

use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
use parallax::gpui::{App, NativeView, Window};
use raw_window_handle::RawWindowHandle;

use crate::Error;

pub const BACKENDS: wgpu::Backends = wgpu::Backends::METAL;

pub struct Host {
    view: Retained<AnyObject>,
}

impl Host {
    pub fn attach(window: &mut Window, cx: &mut App) -> Result<(NativeView, Self), Error> {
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

    pub fn poll(&mut self) -> bool {
        true
    }

    pub fn create_surface(
        &mut self,
        instance: &wgpu::Instance,
    ) -> Result<wgpu::Surface<'static>, Error> {
        let view = NonNull::from(&*self.view).cast();
        #[cfg(target_os = "macos")]
        let handle = RawWindowHandle::AppKit(raw_window_handle::AppKitWindowHandle::new(view));
        #[cfg(target_os = "ios")]
        let handle = RawWindowHandle::UiKit(raw_window_handle::UiKitWindowHandle::new(view));
        // SAFETY: the view outlives the wgpu surface: the viewport drops the surface (its `stage`) before the host.
        unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: None,
                raw_window_handle: handle,
            })
        }
        .map_err(|error| Error::Surface(error.to_string()))
    }
}
