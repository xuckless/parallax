//! `map_view` on Windows (docs/inlay-windows.md): MapLibre Native (map.rs) on a thread of its own, its frames shown in a
//! visual on GPUI's DirectComposition device.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::{Arc, mpsc};

use ::windows::Devices::Geolocation::{Geolocator, PositionChangedEventArgs};
use ::windows::Foundation::TypedEventHandler;
use ::windows::Win32::Graphics::Dxgi::IDXGISwapChain1;
use ::windows::core::{Interface as _, Ref, Result as Com};
use parallax::gpui::{App, Pixels, PlatformInput, Size, Window};
use parallax_inlay::value::{Reader, Value as _};
use parallax_inlay::wire::event;
use parallax_inlay::{Emitter, Error, Peers, RustInlay, Sight, take_props, windows};

use crate::hand;
use crate::map::{self, Order};
use crate::screen::Screen;
use crate::{MapCamera, MapView, Place};

pub fn map_view(
    emitter: Emitter,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn RustInlay>, Error> {
    let shown = windows::View::new("map_view", &emitter, window)?;
    let (orders, ordered) = mpsc::channel();
    let (shows, showed) = async_channel::unbounded();
    let orders = Arc::new(orders);
    let (says, to) = (emitter.clone(), Arc::downgrade(&orders));
    std::thread::Builder::new()
        .name("parallax-map".into())
        .spawn(move || match Screen::new(shows) {
            Ok(screen) => map::run(says, screen, to, &ordered),
            Err(why) => says.say(event::BROKE, &parallax::gpui::SharedString::from(why)),
        })
        .map_err(|error| Error::Create("map_view", error.to_string()))?;
    let view = Rc::new(View {
        emitter,
        shown,
        orders,
        props: RefCell::new(MapView::new(MapCamera::default())),
        place: RefCell::default(),
    });
    let alive = Rc::downgrade(&view);
    cx.spawn(async move |_| {
        // The map has one swap chain for life, or ends without.
        if let Ok(swap_chain) = showed.recv().await
            && let Some(view) = alive.upgrade()
        {
            view.show(&swap_chain);
        }
    })
    .detach();
    Ok(view)
}

struct View {
    emitter: Emitter,
    shown: windows::View,
    /// The thread ends once this and `place`'s go.
    orders: Arc<mpsc::Sender<Order>>,
    props: RefCell<MapView>,
    /// Where the person is, while the app wants it shown.
    place: RefCell<Option<Located>>,
}

impl View {
    fn tell(&self, order: Order) {
        // The thread ended: it said why.
        self.orders.send(order).ok();
    }

    fn show(&self, swap_chain: &IDXGISwapChain1) {
        let shown = swap_chain
            .cast()
            .and_then(|content| self.shown.show(Some(&content)))
            .and_then(|()| self.shown.commit());
        match shown {
            Ok(()) => self.emitter.emit(event::DRAWN, Vec::new()),
            Err(error) => log::error!("inlay-map: cannot show the map: {error}"),
        }
    }

    fn locate(&self) {
        let wanted = self.props.borrow().user_location;
        let mut place = self.place.borrow_mut();
        match (wanted, place.is_some()) {
            (true, false) => match Located::new(self.orders.clone()) {
                Ok(located) => *place = Some(located),
                Err(error) => log::warn!("inlay-map: Windows does not say where this is: {error}"),
            },
            (false, true) => {
                *place = None;
                self.tell(Order::Here(None));
            }
            (true, true) | (false, false) => {}
        }
    }
}

impl RustInlay for View {
    fn view(&self) -> Option<NonNull<c_void>> {
        self.shown.pointer()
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
            log::error!("inlay-map: map_view's props do not decode");
            return;
        }
        self.tell(Order::Props(mask, Box::new(self.props.borrow().clone())));
        self.locate();
    }

    fn command(&self, index: u16, from: &mut Reader, _: &Peers) {
        // `fly_to`, the only one.
        match (index, MapCamera::take(from)) {
            (0, Some(camera)) => self.tell(Order::FlyTo(camera)),
            _ => log::error!("inlay-map: map_view's command {index} does not decode"),
        }
    }

    fn sight(&self, sight: Sight) {
        self.tell(Order::Seen(sight != Sight::Far));
    }

    fn resize(&self, size: Size<Pixels>, scale: f32) {
        let size = [size.width, size.height].map(|length| f32::from(length).round() as u32);
        self.tell(Order::Size(size, f64::from(scale)));
    }

    fn input(&self, input: &PlatformInput) -> bool {
        let order = hand::order(input, &self.props.borrow());
        let used = order.is_some();
        if let Some(order) = order {
            self.tell(order);
        }
        used
    }
}

/// Windows tells where the person is until this is dropped. Until the app has their leave, it tells nothing.
struct Located {
    locator: Geolocator,
    token: i64,
}

impl Located {
    fn new(orders: Arc<mpsc::Sender<Order>>) -> Com<Self> {
        let locator = Geolocator::new()?;
        // Windows wants a step or an interval with its events, in metres.
        locator.SetMovementThreshold(5.)?;
        let moved = TypedEventHandler::new(move |_, args: Ref<'_, PositionChangedEventArgs>| {
            let at = args.ok()?.Position()?.Coordinate()?.Point()?.Position()?;
            let here = Place {
                latitude: at.Latitude,
                longitude: at.Longitude,
            };
            orders.send(Order::Here(Some(here))).ok();
            Ok(())
        });
        let token = locator.PositionChanged(&moved)?;
        Ok(Self { locator, token })
    }
}

impl Drop for Located {
    fn drop(&mut self) {
        if let Err(error) = self.locator.RemovePositionChanged(self.token) {
            log::warn!("inlay-map: {error}");
        }
    }
}
