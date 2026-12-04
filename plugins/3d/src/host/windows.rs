//! Windows: a DirectComposition visual made on GPUI's own device (`parallax::windows::composition_device`), which GPUI
//! places under its content (docs/native-view-windows.md); wgpu's DX12 backend makes a composition swap chain and sets
//! it as the visual's content.

use std::ptr::NonNull;

use parallax::gpui::{App, NativeView, Window};
use windows::Win32::Graphics::DirectComposition::IDCompositionVisual;
use windows::core::Interface;

use crate::Error;

/// DX12: wgpu presents to a composition visual only there.
pub const BACKENDS: wgpu::Backends = wgpu::Backends::DX12;

pub struct Host {
    visual: IDCompositionVisual,
}

impl Host {
    pub fn attach(window: &mut Window, cx: &mut App) -> Result<(NativeView, Self), Error> {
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
        Ok((view, Self { visual }))
    }

    pub fn poll(&mut self) -> bool {
        true
    }

    pub fn create_surface(
        &mut self,
        instance: &wgpu::Instance,
    ) -> Result<wgpu::Surface<'static>, Error> {
        // SAFETY: a live IDCompositionVisual; wgpu takes a reference of its own for the surface's life.
        unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CompositionVisual(
                self.visual.as_raw(),
            ))
        }
        .map_err(|error| Error::Surface(error.to_string()))
    }
}
