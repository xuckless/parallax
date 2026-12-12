//! `pdf_view` on Windows (docs/inlay-windows.md): the viewer (viewer.rs) draws into a swap chain on a thread of its own,
//! and the view shows that in a visual on GPUI's DirectComposition device.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::mpsc;

use ::windows::Win32::Graphics::Dxgi::IDXGISwapChain1;
use ::windows::core::Interface as _;
use parallax::gpui::{
    App, ClipboardItem, Keystroke, MouseButton, Pixels, PlatformInput, Point, Size, Window, px,
};
use parallax_inlay::value::Reader;
use parallax_inlay::wire::event;
use parallax_inlay::{Emitter, Error, Peers, RustInlay, take_props, windows};

use crate::viewer::{self, Key, Order};

/// What the viewer's thread leaves to the main one.
enum Told {
    Picture(IDXGISwapChain1),
    Copied(String),
}

pub fn pdf_view(
    emitter: Emitter,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn RustInlay>, Error> {
    let shown = windows::View::new("pdf_view", &emitter, window)?;
    let (orders, ordered) = mpsc::channel();
    let (tell, told) = async_channel::unbounded();
    let says = emitter.clone();
    std::thread::Builder::new()
        .name("parallax-pdf".into())
        .spawn(move || {
            let mut canvas = windows::Canvas::default();
            let draw = |bytes: &[u8], size: [u32; 2]| {
                let stride = size[0] as usize * 4;
                let drawn = canvas.draw(windows::Pixels {
                    bytes,
                    stride,
                    size,
                });
                match drawn {
                    Ok(None) => {}
                    Ok(Some(swap_chain)) => {
                        tell.try_send(Told::Picture(swap_chain)).ok();
                    }
                    Err(error) => log::error!("inlay-pdf: cannot show the page: {error}"),
                }
            };
            let copy = |text| {
                tell.try_send(Told::Copied(text)).ok();
            };
            viewer::run(says, &ordered, draw, copy);
        })
        .map_err(|error| Error::Create("pdf_view", error.to_string()))?;
    let view = Rc::new(View {
        emitter,
        shown,
        orders,
        props: RefCell::new(crate::PdfView::new("")),
        origin: Cell::default(),
        scale: Cell::new(1.),
    });
    let alive = Rc::downgrade(&view);
    cx.spawn(async move |cx| {
        // Ends with the viewer's thread, whose end of the channel it is.
        while let Ok(told) = told.recv().await {
            match told {
                Told::Picture(swap_chain) => {
                    if let Some(view) = alive.upgrade() {
                        view.show(&swap_chain);
                    }
                }
                Told::Copied(text) => {
                    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(text)));
                }
            }
        }
    })
    .detach();
    Ok(view)
}

struct View {
    emitter: Emitter,
    shown: windows::View,
    orders: mpsc::Sender<Order>,
    props: RefCell<crate::PdfView>,
    /// The view's top left in the window.
    origin: Cell<Point<Pixels>>,
    scale: Cell<f32>,
}

impl View {
    /// The viewer's thread only ends when the view does.
    fn tell(&self, order: Order) {
        self.orders.send(order).ok();
    }

    fn show(&self, swap_chain: &IDXGISwapChain1) {
        let shown = swap_chain
            .cast()
            .and_then(|content| self.shown.show(Some(&content)))
            .and_then(|()| self.shown.commit());
        match shown {
            Ok(()) => self.emitter.emit(event::DRAWN, Vec::new()),
            Err(error) => log::error!("inlay-pdf: cannot show the document: {error}"),
        }
    }

    fn device_px(&self, length: Pixels) -> f64 {
        f64::from(f32::from(length) * self.scale.get())
    }

    /// A place in the window, in the view.
    fn at(&self, position: Point<Pixels>) -> [f64; 2] {
        let at = position - self.origin.get();
        [at.x, at.y].map(|length| self.device_px(length))
    }
}

impl Drop for View {
    fn drop(&mut self) {
        self.tell(Order::End);
    }
}

impl RustInlay for View {
    fn view(&self) -> Option<NonNull<c_void>> {
        self.shown.pointer()
    }

    fn apply(&self, mask: u64, from: &mut Reader, _: &Peers) {
        if take_props!(from, mask, self.props.borrow_mut(), [path, password, page]).is_none() {
            log::error!("inlay-pdf: pdf_view's props do not decode");
            return;
        }
        self.tell(Order::Props(mask, Box::new(self.props.borrow().clone())));
    }

    fn command(&self, _: u16, _: &mut Reader, _: &Peers) {}

    fn resize(&self, size: Size<Pixels>, scale: f32) {
        self.scale.set(scale);
        let size = [size.width, size.height].map(|length| self.device_px(length).round() as u32);
        self.tell(Order::Size(size, f64::from(scale)));
    }

    fn moved(&self, origin: Point<Pixels>, scale: f32) {
        self.origin.set(origin);
        self.scale.set(scale);
    }

    fn input(&self, input: &PlatformInput) -> bool {
        let order = match input {
            PlatformInput::MouseDown(event) if event.button == MouseButton::Left => Order::Press(
                self.at(event.position),
                event.click_count,
                event.modifiers.shift,
            ),
            PlatformInput::MouseMove(event) if event.pressed_button == Some(MouseButton::Left) => {
                Order::Drag(self.at(event.position))
            }
            PlatformInput::MouseUp(event) if event.button == MouseButton::Left => {
                Order::Release(self.at(event.position))
            }
            PlatformInput::Scroll(event) => {
                let delta = event.delta.pixel_delta(px(WHEEL_LINE));
                let by = [delta.x, delta.y].map(|length| -self.device_px(length));
                match event.modifiers.control {
                    // A wheel notch away from the person is one step closer, as in a browser.
                    true => Order::Zoom(
                        ZOOM_STEP.powf(f64::from(f32::from(delta.y) / (3. * WHEEL_LINE))),
                        self.at(event.position),
                    ),
                    false => Order::Scroll(by),
                }
            }
            PlatformInput::Pinch(event) => {
                Order::Zoom(1. + f64::from(event.delta), self.at(event.position))
            }
            PlatformInput::KeyDown(event) => match key(&event.keystroke) {
                Some(key) => Order::Key(key),
                None => return false,
            },
            _ => return false,
        };
        self.tell(order);
        true
    }
}

/// A wheel's line, in px: GPUI gives three for a notch, and Windows' own viewers scroll about 100 px with one.
const WHEEL_LINE: f32 = 33.;
const ZOOM_STEP: f64 = 1.1;

/// Keys, and whether Ctrl is held with them. To add one: its row.
const KEYS: [(&str, bool, Key); 18] = [
    ("up", false, Key::Lines([0., -1.])),
    ("down", false, Key::Lines([0., 1.])),
    ("left", false, Key::Lines([-1., 0.])),
    ("right", false, Key::Lines([1., 0.])),
    ("pageup", false, Key::Views(-1.)),
    ("pagedown", false, Key::Views(1.)),
    ("space", false, Key::Views(1.)),
    ("home", false, Key::Start),
    ("end", false, Key::End),
    ("home", true, Key::Start),
    ("end", true, Key::End),
    ("=", true, Key::Zoom(ZOOM_STEP)),
    ("+", true, Key::Zoom(ZOOM_STEP)),
    ("-", true, Key::Zoom(1. / ZOOM_STEP)),
    ("0", true, Key::Fit),
    ("a", true, Key::SelectAll),
    ("c", true, Key::Copy),
    ("insert", true, Key::Copy),
];

fn key(stroke: &Keystroke) -> Option<Key> {
    let held = stroke.modifiers;
    if held.alt || held.platform {
        return None;
    }
    if held.shift && stroke.key == "space" {
        return Some(Key::Views(-1.));
    }
    KEYS.iter()
        .find(|(name, control, _)| *name == stroke.key && *control == held.control)
        .map(|(_, _, key)| *key)
}
