//! The web: a `<canvas>` filling the view's slot under GPUI's canvas (docs/native-view-web.md), with a WebGPU context
//! of its own, else WebGL2. wgpu sizes its drawing buffer at each configure.

use std::ptr::NonNull;

use parallax::gpui::{App, NativeView, Window};
use wasm_bindgen::JsCast;

use crate::Error;

pub const BACKENDS: wgpu::Backends = wgpu::Backends::BROWSER_WEBGPU.union(wgpu::Backends::GL);

pub struct Host {
    canvas: web_sys::HtmlCanvasElement,
}

impl Host {
    pub fn attach(window: &mut Window, cx: &mut App) -> Result<(NativeView, Self), Error> {
        let canvas = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.create_element("canvas").ok())
            .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .ok_or_else(|| Error::View("cannot make a <canvas>".into()))?;
        // The slot sizes the view; the canvas fills it.
        let style = canvas.style();
        for (property, value) in [("display", "block"), ("width", "100%"), ("height", "100%")] {
            style
                .set_property(property, value)
                .map_err(|_| Error::View(format!("canvas style {property}")))?;
        }
        let element: &web_sys::HtmlElement = &canvas;
        // SAFETY: a live HtmlElement, borrowed for the call; GPUI keeps its own reference.
        let view = unsafe { NativeView::new(NonNull::from(element).cast(), window, cx) }
            .map_err(|error| Error::View(format!("{error:#}")))?;
        Ok((view, Self { canvas }))
    }

    pub fn poll(&mut self) -> bool {
        true
    }

    pub fn create_surface(
        &mut self,
        instance: &wgpu::Instance,
    ) -> Result<wgpu::Surface<'static>, Error> {
        instance
            .create_surface(wgpu::SurfaceTarget::Canvas(self.canvas.clone()))
            .map_err(|error| Error::Surface(error.to_string()))
    }
}
