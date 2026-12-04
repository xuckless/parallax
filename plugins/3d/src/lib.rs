//! 3D in a Parallax app (docs/plugin-3d.md): a [`Viewport3d`] shows what a [`Renderer`] draws with wgpu, into a
//! surface of its own that GPUI shows through a native-view hole (`NativeView`). The 3D never costs a GPUI frame
//! beyond the one that asks for it, and any wgpu renderer plugs in: the built-in [`LitCube`], the app's own, or an
//! engine (Bevy) the app drives with the device it is given.
//!
//! | Target | The view the 3D draws into ([`host`]) |
//! |---|---|
//! | Wayland | a `wl_surface` on GPUI's connection, a subsurface of the window |
//! | Windows | a DirectComposition visual on GPUI's device, holding wgpu's DX12 swap chain |
//! | macOS, iOS | an `NSView` / `UIView` with wgpu's `CAMetalLayer` |
//! | Android | a `SurfaceView` (API 28+) |
//! | Web | a `<canvas>` under GPUI's canvas (WebGPU, else WebGL2) |
//! | X11 | none: native views need a compositor GPUI can place a surface in ([`Error::View`]) |
//!
//! Limits (Option 2 of the 3D plan): nothing GPUI draws shows over the 3D but opaque elements painted after it (no
//! glass, no clip but the view's own rectangle, no translucent UI over it), and one surface per viewport.

mod cube;
mod frame;
mod gpu;
mod host;

use parallax::gpui::{
    App, AppContext, Bounds, Context, Entity, IntoElement, NativeView, ParentElement, Pixels,
    Render, Styled, Task, Window, canvas, div,
};

pub use cube::LitCube;
pub use frame::{FrameTime, SurfaceSize};
/// The wgpu this crate draws with, GPUI's own: a renderer uses these types.
pub use wgpu;

use frame::FrameClock;
use gpu::{Drawn, Gpu};
use host::Host;

/// A 3D renderer, called on GPUI's main thread in step with GPUI's frames. Keep `device` and `queue` from
/// [`init`](Self::init) (both are cheap handles) to make resources and submit work.
pub trait Renderer: 'static {
    /// The device is ready and the surface's texture views have `format`. Called again only if the format changes
    /// (a new surface after Android gave the old one back).
    fn init(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat);
    /// The surface is now `size` device pixels; called after `init` and whenever the element's size or scale changes.
    fn resize(&mut self, size: SurfaceSize);
    /// Draw one frame into `view`, which is presented when this returns.
    fn render(&mut self, view: &wgpu::TextureView, time: FrameTime) -> Next;
}

/// Whether the renderer wants another frame.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Next {
    /// Animate: draw again on GPUI's next frame.
    Frame,
    /// Still: draw again only when GPUI paints the viewport for its own reasons (a resize, a re-render).
    Idle,
}

/// What can go wrong; [`Viewport3d::status`] holds it, and it is logged.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no native view on this target: {0}")]
    View(String),
    #[error("cannot make a wgpu surface on the view: {0}")]
    Surface(String),
    #[error("no GPU adapter can draw to the view: {0}")]
    Adapter(#[from] wgpu::RequestAdapterError),
    #[error("cannot open the GPU device: {0}")]
    Device(#[from] wgpu::RequestDeviceError),
}

/// Where a viewport is.
pub enum Status<'a> {
    /// Finding an adapter and opening the device.
    Starting,
    /// Drawing with this adapter.
    Running(&'a wgpu::AdapterInfo),
    Failed(&'a Error),
}

/// A view showing a [`Renderer`]'s 3D. Make it with [`Viewport3d::new`] and add the entity as a child; it fills its
/// parent, so size it with a wrapping div.
pub struct Viewport3d {
    // Fields drop in order: the wgpu surface (in `stage`) before the native view, and the view before the platform
    // surface it shows (in `shown`).
    stage: Stage,
    shown: Option<Shown>,
    renderer: Box<dyn Renderer>,
    clock: FrameClock,
    frames: u64,
}

/// The view GPUI shows, and the platform surface behind it. The view drops first.
struct Shown {
    view: NativeView,
    host: Host,
}

enum Stage {
    /// The adapter and device are on their way (async on the web).
    Starting {
        _task: Task<()>,
    },
    Running(Box<Gpu>),
    Failed(Error),
}

impl Viewport3d {
    /// A viewport drawing with `renderer`. On a target without native views it shows nothing and its status is
    /// [`Status::Failed`].
    pub fn new(renderer: impl Renderer, window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let (shown, stage) = match Host::attach(window, cx) {
                Ok((view, host)) => (Some(Shown { view, host }), Self::start(window, cx)),
                Err(error) => {
                    log::error!("3d: {error}");
                    (None, Stage::Failed(error))
                }
            };
            Self {
                stage,
                shown,
                renderer: Box::new(renderer),
                clock: FrameClock::START,
                frames: 0,
            }
        })
    }

    pub fn status(&self) -> Status<'_> {
        match &self.stage {
            Stage::Starting { .. } => Status::Starting,
            Stage::Running(gpu) => Status::Running(gpu.adapter_info()),
            Stage::Failed(error) => Status::Failed(error),
        }
    }

    /// Frames presented so far.
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// The native view, for its accessibility label, background colour and input
    /// (`view.clone().into_element().on_mouse_move(…)`, docs/native-view.md).
    pub fn view(&self) -> Option<&NativeView> {
        self.shown.as_ref().map(|shown| &shown.view)
    }

    fn start(window: &mut Window, cx: &mut Context<Self>) -> Stage {
        let task = cx.spawn_in(window, async move |this, cx| {
            let instance = gpu::instance(host::BACKENDS).await;
            // The surface first, where the platform has one now (WebGL only makes adapters for a canvas); Android's
            // comes once its view is laid out, and the frames make it then (Gpu::draw).
            let surface = this.update(cx, |this: &mut Self, _| {
                this.shown.as_mut().and_then(|shown| {
                    shown
                        .host
                        .poll()
                        .then(|| shown.host.create_surface(&instance))
                })
            });
            let started = match surface {
                Ok(Some(Err(error))) => Err(error),
                Ok(surface) => Gpu::open(instance, surface.and_then(Result::ok)).await,
                // The viewport is gone.
                Err(_) => return,
            };
            this.update(cx, |this, cx| {
                this.stage = match started {
                    Ok(gpu) => {
                        log::info!("3d: drawing with {:?}", gpu.adapter_info());
                        Stage::Running(Box::new(gpu))
                    }
                    Err(error) => {
                        log::error!("3d: {error}");
                        Stage::Failed(error)
                    }
                };
                cx.notify();
            })
            .ok();
        });
        Stage::Starting { _task: task }
    }

    /// One GPUI frame paints the viewport at `bounds`: draw the 3D into the view's surface, in step.
    fn frame(&mut self, bounds: Bounds<Pixels>, window: &mut Window) {
        let (Stage::Running(gpu), Some(shown)) = (&mut self.stage, &mut self.shown) else {
            return;
        };
        // Clipped away entirely, the view is hidden; a frame presented now would show it again on Wayland.
        if window.content_mask().bounds.intersect(&bounds).is_empty() {
            return;
        }
        // No area, nothing to draw: GPUI paints the viewport again when it has one.
        let Some(size) = frame::surface_size(bounds.size, window.scale_factor(), gpu.max_size())
        else {
            return;
        };
        // drawn → the next frame. Waiting (no surface yet, or a skipped frame) polls again next frame.
        match gpu.draw(&mut shown.host, size, &mut *self.renderer, &mut self.clock) {
            Drawn::Presented(next) => {
                self.frames += 1;
                match next {
                    Next::Frame => window.request_animation_frame(),
                    Next::Idle => self.clock = self.clock.stop(),
                }
            }
            Drawn::Waiting => window.request_animation_frame(),
        }
    }
}

impl Render for Viewport3d {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let paint = canvas(
            |_, _, _| {},
            move |bounds, (), window, cx| this.update(cx, |this, _| this.frame(bounds, window)),
        )
        .absolute()
        .size_full();
        div()
            .relative()
            .size_full()
            .children(self.shown.as_ref().map(|shown| shown.view.clone()))
            .child(paint)
    }
}
