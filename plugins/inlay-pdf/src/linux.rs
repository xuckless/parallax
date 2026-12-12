//! `pdf_view` on Linux (docs/inlay-linux.md): the viewer (viewer.rs) draws on a thread of its own into memory a Wayland
//! surface of the view's shows.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;

use parallax::gpui::{
    App, ClipboardItem, NativeView, Pixels, PlatformInput, ScrollTowards, Size, Window, size,
};
use parallax_inlay::linux::{self, Alpha, Told, Worker};
use parallax_inlay::value::Reader;
use parallax_inlay::wire::event;
use parallax_inlay::{Emitter, Error, Peers, RustInlay, ScrollRoom, Sight, take_props};

use crate::hand;
use crate::viewer::{self, Order};

pub fn pdf_view(
    emitter: Emitter,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn RustInlay>, Error> {
    let says = emitter.clone();
    let room = ScrollRoom::default();
    let scrolls = room.clone();
    let shown = linux::View::new(window, cx, move |told| match told {
        Told::Drawn => emitter.emit(event::DRAWN, Vec::new()),
        // It draws when something changes, and never with the GPU.
        Told::Next | Told::Refused => {}
    })
    .map_err(Error::Attach)?;
    let frames = shown.frames();
    let (copies, copied) = async_channel::unbounded();
    let viewer = Worker::new("parallax-pdf", cx, move |orders, _| {
        let draw = |bytes: &[u8], [width, height]: [u32; 2]| {
            let size = size(width as i32, height as i32);
            let drawn = frames.draw(size, Alpha::Opaque, |pixels| pixels.copy_from_slice(bytes));
            if let Err(why) = drawn {
                log::error!("inlay-pdf: cannot show the page: {why}");
            }
        };
        let copy = |text| {
            copies.try_send(text).ok();
        };
        viewer::run(says, &orders, &scrolls, draw, copy);
    });
    let viewer = viewer.map_err(|error| Error::Create("pdf_view", error))?;
    cx.spawn(async move |cx| {
        // Ends with the viewer's thread, whose end of the channel it is.
        while let Ok(text) = copied.recv().await {
            cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(text)));
        }
    })
    .detach();
    Ok(Rc::new(View {
        shown,
        viewer,
        props: RefCell::new(crate::PdfView::new("")),
        scale: Cell::new(1.),
        room,
    }))
}

struct View {
    shown: linux::View,
    viewer: Worker<Order>,
    props: RefCell<crate::PdfView>,
    scale: Cell<f32>,
    room: ScrollRoom,
}

impl RustInlay for View {
    fn view(&self) -> Option<NonNull<c_void>> {
        Some(self.shown.proxy())
    }

    fn attached(&self, view: &NativeView) {
        self.shown.attached(view);
    }

    fn apply(&self, mask: u64, from: &mut Reader, _: &Peers) {
        if take_props!(from, mask, self.props.borrow_mut(), [path, password, page]).is_none() {
            return log::error!("inlay-pdf: pdf_view's props do not decode");
        }
        let props = Box::new(self.props.borrow().clone());
        self.viewer.send(Order::Props(mask, props));
    }

    fn command(&self, _: u16, _: &mut Reader, _: &Peers) {}

    fn sight(&self, sight: Sight) {
        self.shown.sight(sight);
    }

    fn resize(&self, size: Size<Pixels>, scale: f32) {
        self.scale.set(scale);
        let size =
            [size.width, size.height].map(|length| (f32::from(length) * scale).round() as u32);
        self.viewer.send(Order::Size(size, f64::from(scale)));
    }

    fn can_scroll_towards(&self, towards: ScrollTowards) -> bool {
        self.room.has(towards)
    }

    fn input(&self, input: &PlatformInput) -> bool {
        let order = hand::order(input, self.scale.get());
        let used = order.is_some();
        if let Some(order) = order {
            self.viewer.send(order);
        }
        used
    }
}
