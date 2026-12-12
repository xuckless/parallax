//! `camera` and `camera_preview` on the desktop's camera portal, PipeWire and GStreamer (docs/inlay-linux.md). The
//! camera runs on a thread of its own (linux/capture.rs) and hands its pictures straight to the preview's surface.

mod capture;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};
use std::sync::Arc;

use parallax::gpui::{App, Bounds, NativeView, Pixels, Size, Window, point, size};
use parallax_inlay::linux::{self, Told, Worker, gst};
use parallax_inlay::value::Reader;
use parallax_inlay::wire::{Id, event};
use parallax_inlay::{Emitter, Error, Peers, RustInlay, Sight, take_props};

use capture::{Order, Screen, Stage};

pub fn camera(emitter: Emitter, _: &mut Window, cx: &mut App) -> Result<Rc<dyn RustInlay>, Error> {
    gst::available().map_err(|missing| {
        log::error!("inlay-camera: no GStreamer on this system: {missing}");
        Error::Unsupported("camera")
    })?;
    let stage = Arc::<Stage>::default();
    let capture = {
        let (stage, background) = (stage.clone(), cx.background_executor().clone());
        Worker::new("parallax-camera", cx, move |orders, inbox| {
            capture::run(emitter, stage, background, inbox, &orders);
        })
    };
    Ok(Rc::new(Camera {
        capture: capture.map_err(|error| Error::Create("camera", error))?,
        stage,
        props: RefCell::new(crate::Camera::new(crate::Facing::default())),
        shown: RefCell::default(),
    }))
}

pub fn camera_preview(
    emitter: Emitter,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn RustInlay>, Error> {
    let shown = linux::View::new(window, cx, move |told| match told {
        Told::Drawn => emitter.emit(event::DRAWN, Vec::new()),
        // The camera paces the pictures, and they are never the GPU's.
        Told::Next | Told::Refused => {}
    })
    .map_err(Error::Attach)?;
    let (wake, woken) = async_channel::unbounded();
    let view = Rc::new_cyclic(|this| View {
        this: this.clone(),
        screen: Screen {
            frames: shown.frames(),
            wake,
        },
        shown,
        camera: RefCell::default(),
        size: Cell::default(),
    });
    let alive = Rc::downgrade(&view);
    cx.spawn(async move |_| {
        while woken.recv().await.is_ok() {
            let Some(view) = alive.upgrade() else {
                return;
            };
            view.place();
        }
    })
    .detach();
    Ok(view)
}

/// The main thread's end of a camera.
struct Camera {
    capture: Worker<Order>,
    stage: Arc<Stage>,
    props: RefCell<crate::Camera>,
    /// The preview that shows it: the last one made.
    shown: RefCell<Weak<View>>,
}

impl RustInlay for Camera {
    fn view(&self) -> Option<NonNull<c_void>> {
        None
    }

    fn apply(&self, mask: u64, from: &mut Reader, _: &Peers) {
        if take_props!(
            from,
            mask,
            self.props.borrow_mut(),
            [facing, active, torch, zoom, scan]
        )
        .is_none()
        {
            return log::error!("inlay-camera: camera's props do not decode");
        }
        let props = Box::new(self.props.borrow().clone());
        self.capture.send(Order::Props(props));
        // The zoom is the part the preview shows.
        let view = self.shown.borrow().upgrade();
        if let Some(view) = view {
            view.place();
        }
    }

    /// `capture`, the only one.
    fn command(&self, _: u16, _: &mut Reader, _: &Peers) {
        self.capture.send(Order::Photo);
    }
}

struct View {
    this: Weak<View>,
    screen: Screen,
    shown: linux::View,
    /// Its object owns it.
    camera: RefCell<Weak<Camera>>,
    size: Cell<Size<Pixels>>,
}

/// `camera_preview`'s props, in the spec's order.
#[derive(Default)]
struct Props {
    camera: Id,
}

impl View {
    /// Covers the view with the picture, zoomed about its centre.
    fn place(&self) {
        let Some(camera) = self.camera.borrow().upgrade() else {
            return;
        };
        let view = self.size.get().map(f32::from);
        let Some(picture) = camera
            .stage
            .size()
            .filter(|_| view.width > 0. && view.height > 0.)
        else {
            return;
        };
        // The view's shape to the picture's: the wider of the two shows the other's whole width.
        let ratio = view.width * picture.height as f32 / (view.height * picture.width as f32);
        let zoom = capture::zoom(&camera.props.borrow()) as f32;
        let part = size(ratio.min(1.) / zoom, ratio.recip().min(1.) / zoom);
        self.shown.part(Bounds::new(
            point((1. - part.width) / 2., (1. - part.height) / 2.),
            part,
        ));
    }
}

impl Drop for View {
    fn drop(&mut self) {
        if let Some(camera) = self.camera.take().upgrade() {
            camera.stage.leave(&self.screen);
        }
    }
}

impl RustInlay for View {
    fn view(&self) -> Option<NonNull<c_void>> {
        Some(self.shown.proxy())
    }

    fn attached(&self, view: &NativeView) {
        self.shown.attached(view);
        self.place();
    }

    fn apply(&self, mask: u64, from: &mut Reader, peers: &Peers) {
        let mut props = Props::default();
        if take_props!(from, mask, props, [camera]).is_none() {
            return log::error!("inlay-camera: camera_preview's props do not decode");
        }
        let next = peers.get::<Camera>(props.camera);
        let to = next.as_ref().map(Rc::downgrade).unwrap_or_default();
        if let Some(last) = self.camera.replace(to).upgrade() {
            last.stage.leave(&self.screen);
        }
        if let Some(next) = next {
            next.shown.replace(self.this.clone());
            self.place();
            next.stage.join(self.screen.clone());
        }
    }

    fn command(&self, _: u16, _: &mut Reader, _: &Peers) {}

    fn sight(&self, sight: Sight) {
        self.shown.sight(sight);
    }

    fn resize(&self, size: Size<Pixels>, _: f32) {
        self.size.set(size);
        self.place();
    }
}
