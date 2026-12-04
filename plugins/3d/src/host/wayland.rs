//! Wayland: a role-less `wl_surface` on GPUI's own connection (docs/native-view-wayland.md), on an event queue of its
//! own. GPUI makes it a subsurface of the window and places it; wgpu's Vulkan swap chain attaches and commits its
//! buffers. The view is never clipped by GPUI's crop: those go through `NativeViewBuffers::commit_buffer`, which a
//! swap chain doesn't call, so the source stays the whole buffer (no protocol error is possible) and a clipped
//! viewport shows its whole frame squeezed into the visible part (docs/plugin-3d.md, Limits). X11 and XWayland have
//! no native views. Its row in docs/plugin-3d.md's targets.

use std::ptr::NonNull;

use parallax::gpui::{App, NativeView, Window};
use raw_window_handle::{
    HasDisplayHandle, RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle,
};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_compositor, wl_registry, wl_surface},
};

use crate::Error;
use crate::host::{Drawable, Link};

/// Vulkan (Mesa's WSI presents on a wl_surface). GL would need GPUI's display in the instance.
pub fn backends() -> Vec<wgpu::Backends> {
    vec![wgpu::Backends::VULKAN]
}

/// A wl_surface needs nothing kept beside the host, which outlives every wgpu surface on it.
pub type Keep = ();

pub struct Host {
    display: NonNull<std::ffi::c_void>,
    surface: wl_surface::WlSurface,
    /// The surface's own events (enter, leave, preferred scale), read and dropped each frame.
    queue: EventQueue<Events>,
}

/// The queue's state: none, every event is dropped.
struct Events;

impl Host {
    pub fn attach(window: &mut Window, cx: &mut App, _: Link) -> Result<(NativeView, Self), Error> {
        let handle = window
            .display_handle()
            .map_err(|error| Error::View(error.to_string()))?;
        let RawDisplayHandle::Wayland(display) = handle.as_raw() else {
            return Err(Error::View(
                "the window is not on Wayland (X11 has no native views)".into(),
            ));
        };
        let display = display.display;
        // SAFETY: the display is GPUI's own connection, alive as long as the app.
        let backend = unsafe {
            wayland_backend::client::Backend::from_foreign_display(display.as_ptr().cast())
        };
        let connection = Connection::from_backend(backend);
        let (globals, queue) = registry_queue_init::<Events>(&connection)
            .map_err(|error| Error::View(format!("registry: {error}")))?;
        let compositor: wl_compositor::WlCompositor = globals
            .bind(&queue.handle(), 1..=4, ())
            .map_err(|error| Error::View(format!("wl_compositor: {error}")))?;
        let surface = compositor.create_surface(&queue.handle(), ());
        let proxy = NonNull::new(surface.id().as_ptr().cast())
            .ok_or_else(|| Error::View("no wl_proxy".into()))?;
        // SAFETY: a live, role-less wl_surface on the window's own display, with no viewport or subsurfaces, kept by
        // the returned host, which the viewport drops after the view.
        let view = unsafe { NativeView::new(proxy, window, cx) }
            .map_err(|error| Error::View(format!("{error:#}")))?;
        Ok((
            view,
            Self {
                display,
                surface,
                queue,
            },
        ))
    }

    /// Called each frame: reads the surface's own events, which nothing needs.
    pub fn ready(&mut self) -> bool {
        if let Err(error) = self.queue.dispatch_pending(&mut Events) {
            log::warn!("3d: the surface's events: {error}");
        }
        true
    }

    pub fn create_surface(&mut self, instance: &wgpu::Instance) -> Result<Drawable, Error> {
        let window = NonNull::new(self.surface.id().as_ptr().cast())
            .ok_or_else(|| Error::Surface("no wl_proxy".into()))?;
        // SAFETY: GPUI's display outlives the app, and the wl_surface outlives the wgpu surface: the viewport drops
        // its surface slot before the host.
        let surface = unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(RawDisplayHandle::Wayland(WaylandDisplayHandle::new(
                    self.display,
                ))),
                raw_window_handle: RawWindowHandle::Wayland(WaylandWindowHandle::new(window)),
            })
        }?;
        Ok(Drawable { surface, _keep: () })
    }

    pub fn surface_configured(&mut self) {}
}

impl Drop for Host {
    fn drop(&mut self) {
        // Frees the surface, after the view (GPUI's subsurface and viewport on it) is gone.
        self.surface.destroy();
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Events {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_compositor::WlCompositor, ()> for Events {
    fn event(
        _: &mut Self,
        _: &wl_compositor::WlCompositor,
        _: wl_compositor::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for Events {
    fn event(
        _: &mut Self,
        _: &wl_surface::WlSurface,
        _: wl_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
