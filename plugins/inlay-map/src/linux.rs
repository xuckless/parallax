//! `map_view` on Linux (docs/inlay-linux.md): MapLibre Native (map.rs) on a thread of its own, its frames shown in a
//! Wayland surface of the view's.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use ashpd::desktop::location::{Accuracy, CreateSessionOptions, LocationProxy};
use futures::StreamExt as _;
use futures::future::{Either, select};
use parallax::gpui::{App, BackgroundExecutor, NativeView, Pixels, PlatformInput, Size, Window};
use parallax_inlay::linux::{self, Told, Worker};
use parallax_inlay::value::{Reader, Value as _};
use parallax_inlay::wire::event;
use parallax_inlay::{Emitter, Error, Peers, RustInlay, Sight, take_props};

use crate::hand;
use crate::map::{self, Order};
use crate::screen::Screen;
use crate::{MapCamera, MapView, Place};

pub fn map_view(
    emitter: Emitter,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn RustInlay>, Error> {
    let (tell, told) = async_channel::unbounded();
    // One is enough: the map waits for the last picture's.
    let (next, ready) = mpsc::sync_channel(1);
    let refused = Arc::<AtomicBool>::default();
    let shown = {
        let (emitter, tell, refused) = (emitter.clone(), tell.clone(), refused.clone());
        linux::View::new(window, cx, move |told| match told {
            Told::Drawn => emitter.emit(event::DRAWN, Vec::new()),
            Told::Next => {
                next.try_send(()).ok();
            }
            Told::Refused => {
                // The other pictures already on their way are refused too.
                if !refused.swap(true, Ordering::Relaxed) {
                    tell.try_send(Order::Anew).ok();
                }
            }
        })
        .map_err(Error::Attach)?
    };
    let formats = linux::gpu(window, cx).map_or_else(Vec::new, |gpu| gpu.formats);
    let screen = Screen::new(shown.frames(), &formats, ready, refused);
    let map = Worker::new("parallax-map", cx, move |orders, to| {
        map::run(emitter, screen, to, &orders);
    });
    let view = Rc::new(View {
        shown,
        map: map.map_err(|error| Error::Create("map_view", error))?,
        tell,
        props: RefCell::new(MapView::new(MapCamera::default())),
        place: RefCell::default(),
        background: cx.background_executor().clone(),
    });
    let alive = Rc::downgrade(&view);
    cx.spawn(async move |_| {
        while let Ok(order) = told.recv().await {
            let Some(view) = alive.upgrade() else {
                return;
            };
            view.map.send(order);
        }
    })
    .detach();
    Ok(view)
}

struct View {
    shown: linux::View,
    map: Worker<Order>,
    /// What other threads and tasks have for the map.
    tell: async_channel::Sender<Order>,
    props: RefCell<MapView>,
    /// Where the person is, while the app wants it shown: the portal's session ends once this goes.
    place: RefCell<Option<async_channel::Sender<()>>>,
    background: BackgroundExecutor,
}

impl View {
    fn locate(&self) {
        let wanted = self.props.borrow().user_location;
        let mut place = self.place.borrow_mut();
        match (wanted, place.is_some()) {
            (true, false) => {
                let (held, dropped) = async_channel::bounded(1);
                let tell = self.tell.clone();
                let located = async move {
                    if let Err(error) = locate(tell, dropped).await {
                        log::warn!("inlay-map: the desktop does not say where this is: {error}");
                    }
                };
                self.background.spawn(located).detach();
                *place = Some(held);
            }
            (false, true) => {
                *place = None;
                self.map.send(Order::Here(None));
            }
            (true, true) | (false, false) => {}
        }
    }
}

impl RustInlay for View {
    fn view(&self) -> Option<NonNull<c_void>> {
        Some(self.shown.proxy())
    }

    fn attached(&self, view: &NativeView) {
        self.shown.attached(view);
    }

    fn apply(&self, mask: u64, from: &mut Reader, _: &Peers) {
        if take_props!(
            from,
            mask,
            self.props.borrow_mut(),
            [
                camera,
                style,
                markers,
                lines,
                areas,
                user_location,
                scroll,
                zoom,
                rotate,
                pitch,
                insets,
                maplibre_style,
            ]
        )
        .is_none()
        {
            return log::error!("inlay-map: map_view's props do not decode");
        }
        let props = Box::new(self.props.borrow().clone());
        self.map.send(Order::Props(mask, props));
        self.locate();
    }

    fn command(&self, index: u16, from: &mut Reader, _: &Peers) {
        // `fly_to`, the only one.
        match (index, MapCamera::take(from)) {
            (0, Some(camera)) => self.map.send(Order::FlyTo(camera)),
            _ => log::error!("inlay-map: map_view's command {index} does not decode"),
        }
    }

    fn sight(&self, sight: Sight) {
        self.shown.sight(sight);
        self.map.send(Order::Seen(sight != Sight::Far));
    }

    fn renew(&self) {
        self.shown.renew();
        self.map.send(Order::Redraw);
    }

    fn resize(&self, size: Size<Pixels>, scale: f32) {
        let size = [size.width, size.height].map(|length| f32::from(length).round() as u32);
        self.map.send(Order::Size(size, f64::from(scale)));
    }

    fn input(&self, input: &PlatformInput) -> bool {
        let order = hand::order(input);
        let used = order.is_some();
        if let Some(order) = order {
            self.map.send(order);
        }
        used
    }
}

/// Tells where the person is, as the desktop's portal says once they let it, until `dropped` closes.
async fn locate(
    tell: async_channel::Sender<Order>,
    dropped: async_channel::Receiver<()>,
) -> Result<(), ashpd::Error> {
    let portal = LocationProxy::new().await?;
    let session = portal
        .create_session(
            CreateSessionOptions::default()
                .set_accuracy(Accuracy::Exact)
                .set_distance_threshold(STEP),
        )
        .await?;
    let mut places = std::pin::pin!(portal.receive_location_updated().await?);
    let answer = match portal.start(&session, None, Default::default()).await {
        Ok(request) => request.response(),
        Err(error) => Err(error),
    };
    while answer.is_ok() {
        let dropped = std::pin::pin!(dropped.recv());
        let Either::Left((Some(at), _)) = select(places.next(), dropped).await else {
            break;
        };
        let here = Place {
            latitude: at.latitude(),
            longitude: at.longitude(),
        };
        tell.try_send(Order::Here(Some(here))).ok();
    }
    session.close().await?;
    answer
}

/// The person moved, in metres.
const STEP: u32 = 5;
