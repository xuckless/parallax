//! The web: a `<canvas>` filling the view's slot under GPUI's canvas (docs/native-view-web.md), with a WebGPU context
//! of its own, else WebGL2. wgpu sizes its drawing buffer at each configure.
//! Its row in docs/plugin-3d.md's targets.

use std::ptr::NonNull;

use parallax::gpui::{App, NativeView, Window};
use wasm_bindgen::JsCast;

use crate::Error;
use crate::host::{Drawable, Link};

/// WebGPU where the browser has it, else WebGL2: one instance decides (`gpu::instance`).
pub fn backends() -> Vec<wgpu::Backends> {
    vec![wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL]
}

/// The surface holds the canvas itself.
pub type Keep = ();

pub struct Host {
    canvas: web_sys::HtmlCanvasElement,
}

impl Host {
    pub fn attach(window: &mut Window, cx: &mut App, _: Link) -> Result<(NativeView, Self), Error> {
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

    pub fn ready(&mut self) -> bool {
        true
    }

    pub fn create_surface(&mut self, instance: &wgpu::Instance) -> Result<Drawable, Error> {
        let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(self.canvas.clone()))?;
        Ok(Drawable { surface, _keep: () })
    }

    pub fn surface_configured(&mut self) {}
}
