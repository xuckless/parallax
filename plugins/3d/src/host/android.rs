//! Android: a `SurfaceView` (API 28+) that GPUI lays out under its own surface (docs/native-view-android.md). Its
//! `Surface` exists only while the view is laid out and shown, so the wgpu surface is made once it is valid and
//! dropped when it goes (hidden, the app in the background), each time on a new `ANativeWindow`.

use std::ptr::NonNull;

use parallax::android::{
    self,
    jni::{JavaVM, objects::GlobalRef},
};
use parallax::gpui::{App, NativeView, Window};
use raw_window_handle::{
    AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle,
};

use crate::Error;

/// Vulkan, else GLES, as GPUI's own Android renderer.
pub const BACKENDS: wgpu::Backends = wgpu::Backends::VULKAN.union(wgpu::Backends::GL);

pub struct Host {
    vm: JavaVM,
    /// The view's `Surface` (its holder's).
    surface: GlobalRef,
    /// The window the current wgpu surface was made on; released when the next one is made, or with the host.
    native_window: Option<NonNull<ndk_sys::ANativeWindow>>,
    /// The `SurfaceView` GPUI holds; kept until the host goes, after the NativeView.
    _view: GlobalRef,
}

impl Host {
    pub fn attach(window: &mut Window, cx: &mut App) -> Result<(NativeView, Self), Error> {
        let made = android::with_activity(window, |env, activity| {
            let view = env.new_object(
                "android/view/SurfaceView",
                "(Landroid/content/Context;)V",
                &[(&activity).into()],
            )?;
            let holder = env
                .call_method(&view, "getHolder", "()Landroid/view/SurfaceHolder;", &[])?
                .l()?;
            let surface = env
                .call_method(&holder, "getSurface", "()Landroid/view/Surface;", &[])?
                .l()?;
            Ok::<_, android::jni::errors::Error>((
                env.get_java_vm()?,
                env.new_global_ref(view)?,
                env.new_global_ref(surface)?,
            ))
        });
        let (vm, view, surface) = made
            .map_err(|error| Error::View(error.to_string()))?
            .map_err(|error| Error::View(error.to_string()))?;
        let pointer = NonNull::new(view.as_obj().as_raw().cast())
            .ok_or_else(|| Error::View("a null SurfaceView".into()))?;
        // SAFETY: a live global reference to a parentless View, kept by the returned host, which the viewport drops
        // after the NativeView.
        let native = unsafe { NativeView::new(pointer, window, cx) }
            .map_err(|error| Error::View(format!("{error:#}")))?;
        Ok((
            native,
            Self {
                vm,
                surface,
                native_window: None,
                _view: view,
            },
        ))
    }

    /// Whether the view's `Surface` has a buffer queue now.
    pub fn poll(&mut self) -> bool {
        let Ok(mut env) = self.vm.get_env() else {
            return false;
        };
        env.call_method(self.surface.as_obj(), "isValid", "()Z", &[])
            .and_then(|valid| valid.z())
            .unwrap_or(false)
    }

    pub fn create_surface(
        &mut self,
        instance: &wgpu::Instance,
    ) -> Result<wgpu::Surface<'static>, Error> {
        let env = self
            .vm
            .get_env()
            .map_err(|error| Error::Surface(error.to_string()))?;
        // SAFETY: `surface` is a live android.view.Surface; fromSurface returns a new reference or null.
        let acquired = unsafe {
            ndk_sys::ANativeWindow_fromSurface(
                env.get_raw().cast(),
                self.surface.as_obj().as_raw().cast(),
            )
        };
        let acquired = NonNull::new(acquired)
            .ok_or_else(|| Error::Surface("the Surface has no window".into()))?;
        // The wgpu surface on the old window was dropped before this call (Gpu::draw), so it can go.
        self.release();
        self.native_window = Some(acquired);
        // SAFETY: the window is held (the reference acquired above) until the next surface or the host's drop, both
        // after the wgpu surface on it is dropped.
        unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(RawDisplayHandle::Android(AndroidDisplayHandle::new())),
                raw_window_handle: RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(
                    acquired.cast(),
                )),
            })
        }
        .map_err(|error| Error::Surface(error.to_string()))
    }

    fn release(&mut self) {
        if let Some(window) = self.native_window.take() {
            // SAFETY: the reference this host acquired with ANativeWindow_fromSurface, released once.
            unsafe { ndk_sys::ANativeWindow_release(window.as_ptr()) };
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.release();
    }
}
