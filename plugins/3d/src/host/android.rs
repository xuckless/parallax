//! Android: a `SurfaceView` (API 28+) that GPUI lays out under its own surface (docs/native-view-android.md). Its
//! `Surface` exists only while the view is laid out and shown, and `SurfaceWatch.java` (a SurfaceHolder.Callback)
//! says when: `surfaceCreated` marks it live and asks for a paint ([`Event::Surface`]); `surfaceDestroyed` empties
//! the viewport's slot before it returns, so the wgpu surface and the `ANativeWindow` under it go before Android takes
//! the `Surface` back. Nothing is asked of Java per frame. Its row in docs/plugin-3d.md's targets.

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;

use parallax::android::{
    self,
    jni::{
        JNIEnv, JavaVM, NativeMethod,
        objects::{GlobalRef, JClass, JValue},
        sys::jlong,
    },
    jni_helpers::framed,
};
use parallax::gpui::{App, NativeView, Window};
use raw_window_handle::{
    AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle,
};

use crate::Error;
use crate::gpu::Slot;
use crate::host::{Drawable, Event, Link};

/// The Java class, by its binary name.
const CLASS: &str = "io.github.xuckless.parallax.threed.SurfaceWatch";

/// The device's row of parallax-android's backend table: Vulkan then GL, GL first on emulators.
pub fn backends() -> Vec<wgpu::Backends> {
    android::gpu_backends().to_vec()
}

/// An `ANativeWindow` reference, released on drop: what a wgpu surface on it keeps.
pub struct Keep(NonNull<ndk_sys::ANativeWindow>);

impl Drop for Keep {
    fn drop(&mut self) {
        // SAFETY: the one reference ANativeWindow_fromSurface gave this Keep, released once.
        unsafe { ndk_sys::ANativeWindow_release(self.0.as_ptr()) };
    }
}

/// Whether the view has a `Surface`, as its callback last said.
#[derive(Copy, Clone)]
enum Platform {
    Gone,
    Live,
}

/// What `SurfaceWatch` reaches through the `long` it holds. JNI forces this sharing: a Java callback has no other way
/// into Rust. The host holds it in an `Rc`; the callback's pointer is one more count, given back by [`Watching`].
struct Watch {
    platform: Cell<Platform>,
    link: Link,
}

/// The callback on the view's holder. Drop removes it, then gives back its count of the watch.
struct Watching {
    vm: JavaVM,
    holder: GlobalRef,
    callback: GlobalRef,
    watch: *const Watch,
}

impl Drop for Watching {
    fn drop(&mut self) {
        let removed = self.vm.get_env().and_then(|mut env| {
            env.call_method(
                self.holder.as_obj(),
                "removeCallback",
                "(Landroid/view/SurfaceHolder$Callback;)V",
                &[JValue::Object(self.callback.as_obj())],
            )
            .map(drop)
        });
        match removed {
            // SAFETY: the count Rc::into_raw gave the callback in `attach`, given back once; the callback is gone, so
            // nothing in Java holds the pointer.
            Ok(()) => unsafe { drop(Rc::from_raw(self.watch)) },
            // Java may still call it: the watch stays.
            Err(error) => log::error!("3d: removing the surface callback: {error}"),
        }
    }
}

pub struct Host {
    vm: JavaVM,
    /// The view's `Surface` (its holder's), the same object for the view's life.
    surface: GlobalRef,
    watch: Rc<Watch>,
    _watching: Watching,
    /// The `SurfaceView` GPUI holds; kept until the host goes, after the NativeView.
    _view: GlobalRef,
}

impl Host {
    pub fn attach(
        window: &mut Window,
        cx: &mut App,
        link: Link,
    ) -> Result<(NativeView, Self), Error> {
        let watch = Rc::new(Watch {
            platform: Cell::new(Platform::Gone),
            link,
        });
        // Leaked if attaching fails below: Java may hold it by then.
        let pointer = Rc::into_raw(watch.clone());
        let made = android::with_activity(window, |env, activity| {
            framed(env, |env| {
                let view = env.new_object(
                    "android/view/SurfaceView",
                    "(Landroid/content/Context;)V",
                    &[activity.into()],
                )?;
                let holder = env
                    .call_method(&view, "getHolder", "()Landroid/view/SurfaceHolder;", &[])?
                    .l()?;
                let surface = env
                    .call_method(&holder, "getSurface", "()Landroid/view/Surface;", &[])?
                    .l()?;
                // The app's class loader: JNI's FindClass from a native frame sees only the system classes.
                let loader = env
                    .call_method(activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
                    .l()?;
                let name = env.new_string(CLASS)?;
                let class = JClass::from(
                    env.call_method(
                        &loader,
                        "loadClass",
                        "(Ljava/lang/String;)Ljava/lang/Class;",
                        &[JValue::Object(&name)],
                    )?
                    .l()?,
                );
                env.register_native_methods(&class, &natives())?;
                let callback = env
                    .call_static_method(
                        &class,
                        "watch",
                        "(Landroid/view/SurfaceHolder;J)Lio/github/xuckless/parallax/threed/SurfaceWatch;",
                        &[JValue::Object(&holder), JValue::Long(pointer as jlong)],
                    )?
                    .l()?;
                Ok((
                    env.get_java_vm()?,
                    env.get_java_vm()?,
                    env.new_global_ref(view)?,
                    env.new_global_ref(holder)?,
                    env.new_global_ref(surface)?,
                    env.new_global_ref(callback)?,
                ))
            })
        });
        let (vm, watching_vm, view, holder, surface, callback) = made
            .map_err(|error| Error::View(error.to_string()))?
            .map_err(|error| Error::View(error.to_string()))?;
        let watching = Watching {
            vm: watching_vm,
            holder,
            callback,
            watch: pointer,
        };
        let raw = NonNull::new(view.as_obj().as_raw().cast())
            .ok_or_else(|| Error::View("a null SurfaceView".into()))?;
        // SAFETY: a live global reference to a parentless View, kept by the returned host, which the viewport drops
        // after the NativeView.
        let native = unsafe { NativeView::new(raw, window, cx) }
            .map_err(|error| Error::View(format!("{error:#}")))?;
        Ok((
            native,
            Self {
                vm,
                surface,
                watch,
                _watching: watching,
                _view: view,
            },
        ))
    }

    pub fn ready(&mut self) -> bool {
        match self.watch.platform.get() {
            Platform::Live => true,
            Platform::Gone => false,
        }
    }

    pub fn create_surface(&mut self, instance: &wgpu::Instance) -> Result<Drawable, Error> {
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
        let keep = Keep(
            NonNull::new(acquired)
                .ok_or_else(|| Error::Surface("the Surface has no window".into()))?,
        );
        // SAFETY: the window outlives the wgpu surface: the Drawable drops the surface before its Keep.
        let surface = unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(RawDisplayHandle::Android(AndroidDisplayHandle::new())),
                raw_window_handle: RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(
                    keep.0.cast(),
                )),
            })
        }?;
        Ok(Drawable {
            surface,
            _keep: keep,
        })
    }

    pub fn surface_configured(&mut self) {}
}

/// SurfaceWatch's natives → Rust, bound in `attach` with RegisterNatives (a plugin rlib's `#[no_mangle]` symbols may
/// be dropped from the app's library). To add one: declare it in SurfaceWatch.java and add a row.
fn natives() -> [NativeMethod; 2] {
    let row = |name: &str, fn_ptr: *mut c_void| NativeMethod {
        name: name.into(),
        sig: "(J)V".into(),
        fn_ptr,
    };
    [
        row("nativeSurfaceCreated", surface_created as *mut c_void),
        row("nativeSurfaceDestroyed", surface_destroyed as *mut c_void),
    ]
}

/// The watch behind the pointer SurfaceWatch carries.
///
/// # Safety
///
/// `watch` is the pointer `attach` gave SurfaceWatch: alive until `Watching` removes the callback, on the main thread
/// these callbacks run on.
unsafe fn watched<'a>(watch: jlong) -> &'a Watch {
    // SAFETY: as the function's contract says.
    unsafe { &*(watch as *const Watch) }
}

extern "system" fn surface_created(_: JNIEnv, _: JClass, watch: jlong) {
    // SAFETY: SurfaceWatch calls with its own pointer, while it is registered.
    let watch = unsafe { watched(watch) };
    watch.platform.set(Platform::Live);
    watch.link.events.try_send(Event::Surface).ok();
}

extern "system" fn surface_destroyed(_: JNIEnv, _: JClass, watch: jlong) {
    // SAFETY: as in surface_created.
    let watch = unsafe { watched(watch) };
    watch.platform.set(Platform::Gone);
    let Some(slot) = watch.link.slot.upgrade() else {
        return;
    };
    match slot.try_borrow_mut() {
        Ok(mut slot) => *slot = Slot::Empty,
        Err(_) => log::error!("3d: the Surface went while a frame drew into it"),
    }
}
