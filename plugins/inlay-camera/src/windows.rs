//! `camera` and `camera_preview` on Media Foundation's source reader (docs/inlay-windows.md). The camera runs on a thread
//! of its own (windows/capture.rs), which draws its pictures into a swap chain; the preview shows that in a visual on
//! GPUI's DirectComposition device.

mod capture;
mod photo;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

use ::windows::core::Interface as _;
use parallax::gpui::{App, Pixels, Size, Window};
use parallax_inlay::value::Reader;
use parallax_inlay::wire::{Id, event};
use parallax_inlay::{Emitter, Error, Peers, RustInlay, take_props, windows};

use capture::{Capture, Order, Picture};

pub fn camera(emitter: Emitter, _: &mut Window, cx: &mut App) -> Result<Rc<dyn RustInlay>, Error> {
    let (pictures, pictured) = async_channel::unbounded();
    let capture = Capture::start(emitter, pictures)
        .map_err(|error| Error::Create("camera", error.to_string()))?;
    let camera = Rc::new(Camera {
        capture,
        props: RefCell::new(crate::Camera::new(crate::Facing::default())),
        picture: RefCell::default(),
        shown: RefCell::default(),
    });
    let alive = Rc::downgrade(&camera);
    cx.spawn(async move |_| {
        // Ends with the camera's thread, whose end of the channel it is.
        while let Ok(picture) = pictured.recv().await {
            if let Some(camera) = alive.upgrade() {
                camera.picture.replace(Some(picture));
                camera.with_view(View::show);
            }
        }
    })
    .detach();
    Ok(camera)
}

pub fn camera_preview(
    emitter: Emitter,
    window: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn RustInlay>, Error> {
    let shown = windows::View::new("camera_preview", &emitter, window)?;
    Ok(Rc::new_cyclic(|this| View {
        this: this.clone(),
        emitter,
        shown,
        camera: RefCell::default(),
        size: Cell::default(),
    }))
}

/// The main thread's end of a camera.
struct Camera {
    capture: Capture,
    props: RefCell<crate::Camera>,
    /// What it draws into, once it has drawn.
    picture: RefCell<Option<Picture>>,
    /// The preview that shows it: the last one made.
    shown: RefCell<Weak<View>>,
}

impl Camera {
    fn with_view(&self, tell: impl FnOnce(&View, &Camera)) {
        let view = self.shown.borrow().upgrade();
        // It may show another camera by now.
        if let Some(view) = view
            && view
                .camera
                .borrow()
                .as_deref()
                .is_some_and(|camera| std::ptr::eq(camera, self))
        {
            tell(&view, self);
        }
    }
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
            log::error!("inlay-camera: camera's props do not decode");
            return;
        }
        self.capture
            .tell(Order::Props(Box::new(self.props.borrow().clone())));
        // The zoom is the preview's scale.
        self.with_view(View::replace);
    }

    /// `capture`, the only one.
    fn command(&self, _: u16, _: &mut Reader, _: &Peers) {
        self.capture.tell(Order::Photo);
    }
}

struct View {
    this: Weak<View>,
    emitter: Emitter,
    /// Holds the camera's swap chain.
    shown: windows::View,
    camera: RefCell<Option<Rc<Camera>>>,
    /// Device px.
    size: Cell<[f64; 2]>,
}

/// `camera_preview`'s props, in the spec's order.
#[derive(Default)]
struct Props {
    camera: Id,
}

impl View {
    /// Shows `camera`'s swap chain, once it has one, which has a picture in it by then.
    fn show(&self, camera: &Camera) {
        let shown = camera.picture.borrow().as_ref().map(|picture| {
            self.shown.show(Some(&picture.swap_chain.cast()?))?;
            self.place(camera, picture)?;
            self.shown.commit()
        });
        match shown {
            None => {}
            Some(Ok(())) => self.emitter.emit(event::DRAWN, Vec::new()),
            Some(Err(error)) => log::error!("inlay-camera: cannot show the camera: {error}"),
        }
    }

    /// Places it again, when its zoom changed.
    fn replace(&self, camera: &Camera) {
        if let Some(picture) = &*camera.picture.borrow()
            && let Err(error) = self
                .place(camera, picture)
                .and_then(|()| self.shown.commit())
        {
            log::error!("inlay-camera: {error}");
        }
    }

    /// Covers the view with the picture, zoomed about its centre; GPUI's clip crops it. A camera that faces the person
    /// shows them as a mirror does.
    fn place(&self, camera: &Camera, picture: &Picture) -> ::windows::core::Result<()> {
        let (view, size) = (self.size.get(), picture.size.map(f64::from));
        if view.iter().any(|length| *length < 1.) {
            return Ok(());
        }
        let scale =
            (view[0] / size[0]).max(view[1] / size[1]) * capture::zoom(&camera.props.borrow());
        let [x, y] = [0, 1].map(|axis| (view[axis] - size[axis] * scale) / 2.);
        let (x, across) = match picture.mirrored {
            true => (x + size[0] * scale, -scale),
            false => (x, scale),
        };
        self.shown
            .place([x as f32, y as f32], [across as f32, scale as f32])
    }
}

impl RustInlay for View {
    fn view(&self) -> Option<NonNull<c_void>> {
        self.shown.pointer()
    }

    fn apply(&self, mask: u64, from: &mut Reader, peers: &Peers) {
        let mut props = Props::default();
        if take_props!(from, mask, props, [camera]).is_none() {
            log::error!("inlay-camera: camera_preview's props do not decode");
            return;
        }
        let camera = peers.get::<Camera>(props.camera);
        self.camera.replace(camera.clone());
        if let Some(camera) = camera {
            camera.shown.replace(self.this.clone());
            self.show(&camera);
        }
    }

    fn command(&self, _: u16, _: &mut Reader, _: &Peers) {}

    fn resize(&self, size: Size<Pixels>, scale: f32) {
        self.size
            .set([size.width, size.height].map(|length| f64::from(f32::from(length) * scale)));
        let camera = self.camera.borrow().clone();
        // Not committed here: GPUI commits this frame's new place and clip with it.
        if let Some(camera) = camera
            && let Some(picture) = &*camera.picture.borrow()
            && let Err(error) = self.place(&camera, picture)
        {
            log::error!("inlay-camera: cannot resize: {error}");
        }
    }
}
