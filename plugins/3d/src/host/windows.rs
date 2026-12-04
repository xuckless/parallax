//! Windows: a DirectComposition visual made on GPUI's own device (`parallax::windows::composition_device`), which GPUI
//! places under its content (docs/native-view-windows.md); wgpu's DX12 backend makes a composition swap chain and sets
//! it as the visual's content. Its row in docs/plugin-3d.md's targets.

use std::ptr::NonNull;
use std::rc::Rc;

use parallax::gpui::{App, NativeView, Window};
use windows::Win32::Graphics::DirectComposition::{IDCompositionDevice, IDCompositionVisual};
use windows::core::Interface;

use crate::Error;
use crate::host::{Drawable, Event, Link};

/// DX12: wgpu presents to a composition visual only there.
pub fn backends() -> Vec<wgpu::Backends> {
    vec![wgpu::Backends::DX12]
}

/// wgpu holds its own reference to the visual.
pub type Keep = ();

pub struct Host {
    visual: IDCompositionVisual,
    /// GPUI's device the visual was made on, committed when wgpu sets a new swap chain as the visual's content.
    device: IDCompositionDevice,
    /// While this lives, GPUI's composition-device callback (never removed) tells the viewport; a host made again
    /// for the new device registers its own.
    _subscribed: Rc<()>,
}

impl Host {
    pub fn attach(
        window: &mut Window,
        cx: &mut App,
        link: Link,
    ) -> Result<(NativeView, Self), Error> {
        let device = parallax::windows::composition_device(window)
            .ok_or_else(|| Error::View("the window has no DirectComposition device".into()))?;
        // SAFETY: GPUI's live DirectComposition device, used on its own (the main) thread.
        let visual =
            unsafe { device.CreateVisual() }.map_err(|error| Error::View(error.to_string()))?;
        let pointer =
            NonNull::new(visual.as_raw()).ok_or_else(|| Error::View("a null visual".into()))?;
        // SAFETY: a live visual made on the window's own device; GPUI takes a reference of its own.
        let view = unsafe { NativeView::new(pointer, window, cx) }
            .map_err(|error| Error::View(format!("{error:#}")))?;
        let subscribed = Rc::new(());
        let alive = Rc::downgrade(&subscribed);
        let events = link.events;
        // GPUI calls this inside its device-loss handling: only send, the viewport attaches again later.
        let watching = parallax::windows::on_composition_device_changed(window, move || {
            if alive.strong_count() > 0 {
                events.try_send(Event::Composition).ok();
            }
        });
        if !watching {
            log::warn!(
                "3d: cannot watch the window's composition device; a lost GPU leaves the view blank"
            );
        }
        Ok((
            view,
            Self {
                visual,
                device,
                _subscribed: subscribed,
            },
        ))
    }

    pub fn ready(&mut self) -> bool {
        true
    }

    pub fn create_surface(&mut self, instance: &wgpu::Instance) -> Result<Drawable, Error> {
        // SAFETY: a live IDCompositionVisual; wgpu takes a reference of its own for the surface's life.
        let surface = unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CompositionVisual(
                self.visual.as_raw(),
            ))
        }?;
        Ok(Drawable { surface, _keep: () })
    }

    /// wgpu-hal sets the new swap chain as the visual's content (`SetContent`) without committing the device, so
    /// nothing shows until something commits it: this does.
    pub fn surface_configured(&mut self) {
        // SAFETY: GPUI's live device, on the main thread GPUI commits it from.
        if let Err(error) = unsafe { self.device.Commit() } {
            log::error!("3d: committing the composition device: {error}");
        }
    }
}
