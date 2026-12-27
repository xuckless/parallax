//! 3D in a Parallax app: a [`Viewport3d`] shows what a [`Renderer`] draws with wgpu, into a surface of its own that
//! GPUI shows through a native-view hole (`NativeView`). The 3D never costs a GPUI frame beyond the one that asks for
//! it, and any wgpu renderer plugs in: the built-in [`LitCube`], the app's own, or an engine (Bevy) the app drives
//! with the device it is given.
//!
//! [`Scene`] is one that draws a [`Model`] from a glTF file, with a light, its shadows and a [`Sky`]; an [`OrbitCamera`] turns
//! it under the pointer, and [`Viewport3d::pick`] tells what lies under a point.
//!
//! The targets, what the 3D draws into on each (X11 has none), and the limits (nothing GPUI draws shows over the 3D
//! but opaque elements; one surface per viewport): docs/plugin-3d.md in the Parallax repository.

mod camera;
mod cube;
mod frame;
mod gesture;
mod gpu;
mod host;
mod model;
mod orbit;
mod pick;
mod scene;
mod sky;

use std::cell::RefCell;
use std::rc::Rc;

use parallax::gpui::{
    App, AppContext, Bounds, Context, Entity, Hsla, IntoElement, NativeView, ParentElement, Pixels,
    Point, Render, SharedString, Styled, Task, Window, canvas, div,
};
use web_time::Instant;

pub use camera::{Camera, Lens};
pub use cube::LitCube;
pub use frame::{FrameTime, SurfaceSize};
pub use model::{Model, ModelError, ModelLimits};
pub use orbit::{OrbitCamera, OrbitTuning};
pub use pick::Hit;
pub use scene::{Light, Scene};
pub use sky::{Sky, SkyCube};
/// The wgpu this crate draws with, GPUI's own: a renderer uses these types.
pub use wgpu;

use frame::FrameClock;
use gpu::{Drawn, Gpu, OCCLUDED_RETRY, Slot};
use host::{Event, Host, Link};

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
    /// The viewport's orbit camera, before each frame if it has one ([`Viewport3d::set_orbit_camera`]).
    fn set_camera(&mut self, _: &Camera) {}
    /// What the last frame shows at `at`, from -1 to 1 from left to right and from bottom to top ([`Viewport3d::pick`]).
    fn pick(&self, _: [f32; 2]) -> Option<Hit> {
        None
    }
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
#[non_exhaustive]
pub enum Error {
    #[error("no native view on this target: {0}")]
    View(String),
    #[error("cannot draw to the view: {0}")]
    Surface(String),
    #[error("cannot make a wgpu surface on the view: {0}")]
    CreateSurface(#[from] wgpu::CreateSurfaceError),
    #[error("wgpu refused the surface's configuration: {0}")]
    Configure(#[source] wgpu::Error),
    #[error("no GPU adapter can draw to the view: {0}")]
    Adapter(#[from] wgpu::RequestAdapterError),
    #[error("cannot open the GPU device: {0}")]
    Device(#[from] wgpu::RequestDeviceError),
    /// The device was lost (a driver reset, a GPU removed): make a new viewport to draw again.
    #[error("the GPU device was lost: {0}")]
    DeviceLost(String),
}

/// Where a viewport is.
#[derive(Debug)]
pub enum Status<'a> {
    /// Finding an adapter and opening the device.
    Starting,
    /// Drawing with this adapter.
    Running(&'a wgpu::AdapterInfo),
    /// Showing nothing, for good: make a new viewport to try again.
    Failed(&'a Error),
}

/// A view showing a [`Renderer`]'s 3D. Make it with [`Viewport3d::new`] and add the entity as a child; it fills its
/// parent, so size it with a wrapping div, and give that div any input handlers.
pub struct Viewport3d {
    view: View,
    renderer: Box<dyn Renderer>,
    clock: FrameClock,
    frames: u64,
    /// What the app set on the view, applied again to a view made again (Windows, a new composition device).
    look: Look,
    paint: Paint,
    orbit: Option<OrbitCamera>,
    /// Stopped while the orbit camera is still.
    orbit_clock: FrameClock,
    held: gesture::Held,
    /// Where it was painted last, in the window.
    bounds: Bounds<Pixels>,
    /// Where hosts and the device send [`Event`]s; `_listen` reads them.
    events: async_channel::Sender<Event>,
    _listen: Task<()>,
}

enum View {
    /// No native view: the target has none, or attaching failed.
    NoView(Error),
    // Fields drop in order: the device, the wgpu surface, then the native view and the platform view behind it.
    Attached {
        stage: Stage,
        /// Shared with the host: Android empties it from `surfaceDestroyed` (gpu::Slot).
        slot: Rc<RefCell<Slot>>,
        shown: Shown,
    },
}

/// The view GPUI shows, and the platform view behind it. The view drops first.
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

#[derive(Default)]
struct Look {
    background: Option<Hsla>,
    label: Option<SharedString>,
}

/// Whether this frame drew already: a viewport painted twice in one frame draws once, where its view shows (GPUI
/// shows a native view where it was painted first).
#[derive(Copy, Clone)]
enum Paint {
    Open,
    Drawn,
}

impl Viewport3d {
    /// A viewport drawing with `renderer`. On a target without native views it shows nothing and its status is
    /// [`Status::Failed`].
    pub fn new(renderer: impl Renderer, window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let (events, heard) = async_channel::unbounded();
            let listen = cx.spawn_in(window, async move |this, cx| {
                while let Ok(event) = heard.recv().await {
                    let handled = this.update_in(cx, |this: &mut Self, window, cx| {
                        this.hear(event, window, cx)
                    });
                    if handled.is_err() {
                        return;
                    }
                }
            });
            let look = Look::default();
            Self {
                view: Self::attach(&events, &look, window, cx),
                renderer: Box::new(renderer),
                clock: FrameClock::START,
                frames: 0,
                look,
                paint: Paint::Open,
                orbit: None,
                orbit_clock: FrameClock::START,
                held: gesture::Held::Free,
                bounds: Bounds::default(),
                events,
                _listen: listen,
            }
        })
    }

    pub fn status(&self) -> Status<'_> {
        match &self.view {
            View::NoView(error)
            | View::Attached {
                stage: Stage::Failed(error),
                ..
            } => Status::Failed(error),
            View::Attached {
                stage: Stage::Starting { .. },
                ..
            } => Status::Starting,
            View::Attached {
                stage: Stage::Running(gpu),
                ..
            } => Status::Running(gpu.adapter_info()),
        }
    }

    /// Frames presented so far.
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// The colour shown where the view has not caught up with its element (a frame or two while it moves or resizes):
    /// best close to the 3D's own background. `NativeView::set_background`.
    pub fn set_background(&mut self, color: impl Into<Hsla>, cx: &mut App) {
        let color = color.into();
        self.look.background = Some(color);
        if let View::Attached { shown, .. } = &self.view {
            shown.view.set_background(color, cx);
        }
    }

    /// What assistive technology calls the view. `NativeView::set_accessibility_label`.
    pub fn set_accessibility_label(&mut self, label: impl Into<SharedString>) {
        let label = label.into();
        if let View::Attached { shown, .. } = &self.view {
            shown.view.set_accessibility_label(label.clone());
        }
        self.look.label = Some(label);
    }

    /// Lets the pointer turn the 3D: a drag orbits, with shift, the right button or two fingers it pans, and the wheel, a
    /// trackpad and a pinch zoom. The viewport then takes a finger's drag from what scrolls around it. The renderer gets
    /// the camera before each frame ([`Renderer::set_camera`]); [`Scene`] draws with it, [`LitCube`] has its own.
    pub fn set_orbit_camera(
        &mut self,
        camera: impl Into<Option<OrbitCamera>>,
        cx: &mut Context<Self>,
    ) {
        self.orbit = camera.into();
        self.held = gesture::Held::Free;
        cx.notify();
    }

    /// The orbit camera as it is now. To move it from code, change a clone and set it.
    pub fn orbit_camera(&self) -> Option<&OrbitCamera> {
        self.orbit.as_ref()
    }

    /// What the 3D shows at `point`, in the window's pixels as an event's position is; `None` beside the viewport, where
    /// nothing is, and for a renderer that can't tell.
    pub fn pick(&self, point: Point<Pixels>) -> Option<Hit> {
        if !self.bounds.contains(&point) {
            return None;
        }
        let along = |at: Pixels, start: Pixels, length: Pixels| (at - start) / length * 2. - 1.;
        let Bounds { origin, size } = self.bounds;
        self.renderer.pick([
            along(point.x, origin.x, size.width),
            -along(point.y, origin.y, size.height),
        ])
    }

    /// The platform view attached as a `NativeView` with `look`, and its device on the way.
    fn attach(
        events: &async_channel::Sender<Event>,
        look: &Look,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> View {
        let slot = Rc::new(RefCell::new(Slot::Empty));
        let link = Link {
            slot: Rc::downgrade(&slot),
            events: events.clone(),
        };
        match Host::attach(window, cx, link) {
            Ok((view, host)) => {
                if let Some(color) = look.background {
                    view.set_background(color, cx);
                }
                if let Some(label) = &look.label {
                    view.set_accessibility_label(label.clone());
                }
                View::Attached {
                    stage: Self::start(events.clone(), window, cx),
                    slot,
                    shown: Shown { view, host },
                }
            }
            Err(error) => {
                log::error!("3d: {error}");
                View::NoView(error)
            }
        }
    }

    /// Opens the device on the first of the host's backends that gives one, with the platform's surface when it has
    /// one now (WebGL only makes adapters for a canvas; Android's comes once its view is laid out, as
    /// [`Event::Surface`]).
    fn start(
        events: async_channel::Sender<Event>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stage {
        let task = cx.spawn_in(window, async move |this, cx| {
            let mut failed = Error::Surface("no wgpu backend presents on this target".into());
            let mut started = None;
            for backends in host::backends() {
                let instance = gpu::instance(backends).await;
                let made = this.update(cx, |this: &mut Self, _| match &mut this.view {
                    View::Attached { shown, .. } => shown
                        .host
                        .ready()
                        .then(|| shown.host.create_surface(&instance))
                        .transpose(),
                    View::NoView(_) => Ok(None),
                });
                let drawable = match made {
                    Ok(Ok(drawable)) => drawable,
                    Ok(Err(error)) => {
                        failed = error;
                        continue;
                    }
                    // The viewport is gone.
                    Err(_) => return,
                };
                let surface = drawable.as_ref().map(|drawable| &drawable.surface);
                match Gpu::open(instance, surface, events.clone()).await {
                    Ok(gpu) => {
                        started = Some((gpu, drawable));
                        break;
                    }
                    Err(error) => failed = error,
                }
            }
            this.update(cx, |this, cx| {
                let View::Attached { stage, slot, .. } = &mut this.view else {
                    return;
                };
                *stage = match started {
                    Some((gpu, drawable)) => {
                        log::info!("3d: drawing with {:?}", gpu.adapter_info());
                        if let Some(drawable) = drawable {
                            *slot.borrow_mut() = Slot::Made(drawable);
                        }
                        Stage::Running(Box::new(gpu))
                    }
                    None => {
                        log::error!("3d: {failed}");
                        Stage::Failed(failed)
                    }
                };
                cx.notify();
            })
            .ok();
        });
        Stage::Starting { _task: task }
    }

    /// event → what the viewport does.
    fn hear(&mut self, event: Event, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            Event::Surface => {}
            Event::Composition => {
                log::info!("3d: the window's composition device changed: attaching again");
                self.view = Self::attach(&self.events, &self.look, window, cx);
            }
            Event::DeviceLost(message) => {
                let error = Error::DeviceLost(message);
                log::error!("3d: {error}");
                if let View::Attached { stage, .. } = &mut self.view {
                    *stage = Stage::Failed(error);
                }
            }
        }
        cx.notify();
    }

    /// One GPUI frame paints the viewport at `bounds`: draw the 3D into the view's surface, in step.
    fn frame(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.bounds = bounds;
        let (Paint::Open, View::Attached { stage, slot, shown }) = (self.paint, &mut self.view)
        else {
            return;
        };
        let Stage::Running(gpu) = stage else {
            return;
        };
        // Clipped away entirely, the view is hidden; a frame presented now would show it again on Wayland.
        if window.content_mask().bounds.intersect(&bounds).is_empty() {
            return;
        }
        // No area, nothing to draw: GPUI paints the viewport again when it has one.
        let Some(size) = frame::surface_size(bounds, window.scale_factor(), gpu.max_size()) else {
            return;
        };
        self.paint = Paint::Drawn;
        let this = cx.entity().downgrade();
        window.on_next_frame(move |_, cx| {
            this.update(cx, |this, _| this.paint = Paint::Open).ok();
        });
        let moving = match &mut self.orbit {
            Some(camera) => {
                let (time, clock) = self.orbit_clock.tick(Instant::now());
                let moving = camera.step(time.delta);
                self.orbit_clock = if moving { clock } else { clock.stop() };
                self.renderer.set_camera(&camera.camera());
                moving
            }
            None => false,
        };
        let drawn = gpu.draw(
            &mut slot.borrow_mut(),
            &mut shown.host,
            size,
            &mut *self.renderer,
            &mut self.clock,
        );
        // drawn → what brings the next frame. Waiting: an Event::Surface (or a paint for GPUI's own reasons).
        match drawn {
            Drawn::Presented(Next::Frame) => {
                self.frames += 1;
                window.request_animation_frame();
            }
            Drawn::Presented(Next::Idle) => {
                self.frames += 1;
                self.clock = self.clock.stop();
                if moving {
                    window.request_animation_frame();
                }
            }
            Drawn::Waiting => {}
            Drawn::Again => window.request_animation_frame(),
            Drawn::Later => cx
                .spawn(async move |this, cx| {
                    cx.background_executor().timer(OCCLUDED_RETRY).await;
                    this.update(cx, |_, cx| cx.notify()).ok();
                })
                .detach(),
            Drawn::Failed(error) => {
                log::error!("3d: {error}");
                *stage = Stage::Failed(error);
            }
        }
    }
}

impl Render for Viewport3d {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let orbits = self.orbit.is_some();
        let frame = div().relative().size_full();
        let frame = match orbits {
            true => gesture::listen(frame, &this),
            false => frame,
        };
        let paint = canvas(
            move |bounds, window, _| orbits.then(|| gesture::hitbox(bounds, window)),
            move |bounds, hitbox, window, cx| {
                if let Some(hitbox) = hitbox {
                    gesture::follow(&this, hitbox, window);
                }
                this.update(cx, |this, cx| this.frame(bounds, window, cx))
            },
        )
        // Pinned to the corner: left to its static place, it would sit below the native view (which fills the
        // div) and a clipping parent would cut the 3D off as hidden.
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let shown = match &self.view {
            View::Attached { shown, .. } => Some(shown.view.clone()),
            View::NoView(_) => None,
        };
        frame.children(shown).child(paint)
    }
}
