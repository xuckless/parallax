//! `pdf_view` on Windows (docs/inlay-windows.md): the viewer (viewer.rs) draws into a swap chain on a thread of its own,
//! and the view shows that in a visual on GPUI's DirectComposition device.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::mpsc;

use ::windows::Win32::Graphics::Dxgi::IDXGISwapChain1;
use ::windows::core::Interface as _;
use parallax::gpui::{App, ClipboardItem, Pixels, PlatformInput, ScrollTowards, Size, Window};
use parallax_inlay::value::Reader;
use parallax_inlay::wire::event;
use parallax_inlay::{Emitter, Error, Peers, RustInlay, ScrollRoom, take_props, windows};

use crate::hand;
use crate::viewer::{self, Order};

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
    let room = ScrollRoom::default();
    let scrolls = room.clone();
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
            viewer::run(says, &ordered, &scrolls, draw, copy);
        })
        .map_err(|error| Error::Create("pdf_view", error.to_string()))?;
    let view = Rc::new(View {
        emitter,
        shown,
        orders,
        props: RefCell::new(crate::PdfView::new("")),
        scale: Cell::new(1.),
        room,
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
    scale: Cell<f32>,
    room: ScrollRoom,
}

impl View {
    /// The viewer's thread ends once the view's `orders` goes.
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
        let size =
            [size.width, size.height].map(|length| (f32::from(length) * scale).round() as u32);
        self.tell(Order::Size(size, f64::from(scale)));
    }

    fn can_scroll_towards(&self, towards: ScrollTowards) -> bool {
        self.room.has(towards)
    }

    fn input(&self, input: &PlatformInput) -> bool {
        let order = hand::order(input, self.scale.get());
        let used = order.is_some();
        if let Some(order) = order {
            self.tell(order);
        }
        used
    }
}
