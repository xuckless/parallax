//! `map_view` on Windows (docs/inlay-windows.md): MapLibre Native (map.rs) on a thread of its own, its frames shown in a
//! visual on GPUI's DirectComposition device.
//!
//! Ported from maplibre/maplibre-gl-js src/ui/handler (the wheel's zoom, the keys, the double click) @
//! 7f8c5489e12a60171e63d2b6e505aec03a39c355. Copyright (c) 2023, MapLibre contributors; (c) 2020, Mapbox.
//! BSD-3-Clause, see third_party/maplibre-gl-js/LICENSE.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::mpsc;

use ::windows::Devices::Geolocation::{Geolocator, PositionChangedEventArgs};
use ::windows::Foundation::TypedEventHandler;
use ::windows::Win32::Graphics::Dxgi::IDXGISwapChain1;
use ::windows::core::{Interface as _, Ref, Result as Com};
use parallax::gpui::{
    App, Keystroke, MouseButton, Pixels, PlatformInput, Point, ScrollDelta, ScrollSource, Size,
    Window,
};
use parallax_inlay::value::{Reader, Value as _};
use parallax_inlay::wire::event;
use parallax_inlay::{Emitter, Error, Peers, RustInlay, Sight, take_props, windows};

use crate::map::{self, Hold, Key, Order};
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
    let (says, to) = (emitter.clone(), orders.clone());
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
    orders: mpsc::Sender<Order>,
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

    fn at(&self, position: Point<Pixels>) -> [f64; 2] {
        [position.x, position.y].map(|length| f64::from(f32::from(length)))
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
        // What the map may not do, the page around it gets.
        let (scrolls, zooms) = {
            let props = self.props.borrow();
            (props.scroll, props.zoom)
        };
        let order = match input {
            PlatformInput::MouseDown(event) => {
                let hold = match (event.button, event.modifiers.control) {
                    (MouseButton::Left, false) => Hold::Move,
                    (MouseButton::Left, true) | (MouseButton::Right, _) => Hold::Turn,
                    _ => return false,
                };
                let at = self.at(event.position);
                // The first click of two was a tap already.
                match event.click_count == 2 && hold == Hold::Move {
                    true => {
                        let by = if event.modifiers.shift { 0.5 } else { 2. };
                        Order::Closer(by, at, true)
                    }
                    false => Order::Press(at, hold),
                }
            }
            PlatformInput::MouseMove(event) if event.pressed_button.is_some() => {
                Order::Drag(self.at(event.position))
            }
            PlatformInput::MouseUp(event) => Order::Release(self.at(event.position)),
            PlatformInput::Scroll(event) => match (event.source, event.delta) {
                (ScrollSource::Touch, ScrollDelta::Pixels(_)) if !scrolls => return false,
                (ScrollSource::Touch, ScrollDelta::Pixels(by)) => {
                    Order::Pan([by.x, by.y].map(|length| f64::from(f32::from(length))))
                }
                (_, delta) => {
                    let (by, rate) = match delta {
                        ScrollDelta::Lines(lines) => (lines.y * WHEEL_LINE, WHEEL_RATE),
                        ScrollDelta::Pixels(pixels) => (f32::from(pixels.y), TOUCHPAD_RATE),
                    };
                    // A wheel turned only sideways is no zoom.
                    if !zooms || by == 0. {
                        return false;
                    }
                    Order::Closer(closer(f64::from(by) * rate), self.at(event.position), false)
                }
            },
            PlatformInput::Pinch(_) if !zooms => return false,
            PlatformInput::Pinch(event) => {
                Order::Closer(1. + f64::from(event.delta), self.at(event.position), false)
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

/// A wheel's line in px (a notch is three, 100 px, in browsers on Windows), and how much of a zoom step a px is: MapLibre
/// GL JS' `wheelZoomRate` and `defaultZoomRate`.
const WHEEL_LINE: f32 = 100. / 3.;
const WHEEL_RATE: f64 = 1. / 450.;
const TOUCHPAD_RATE: f64 = 1. / 100.;

/// MapLibre GL JS' curve from a wheel's turn to a scale: gentle, and never more than twice at once.
fn closer(turn: f64) -> f64 {
    let scale = 2. / (1. + (-turn.abs()).exp());
    match turn < 0. {
        true => 1. / scale,
        false => scale,
    }
}

/// MapLibre GL JS' keys, and whether Shift is held with them. To add one: its row.
const KEYS: [(&str, bool, Key); 14] = [
    ("left", false, Key::Pan([100., 0.])),
    ("right", false, Key::Pan([-100., 0.])),
    ("up", false, Key::Pan([0., 100.])),
    ("down", false, Key::Pan([0., -100.])),
    ("left", true, Key::Turn(-15.)),
    ("right", true, Key::Turn(15.)),
    ("up", true, Key::Tilt(10.)),
    ("down", true, Key::Tilt(-10.)),
    ("=", false, Key::Closer(2.)),
    ("=", true, Key::Closer(4.)),
    ("+", false, Key::Closer(2.)),
    ("+", true, Key::Closer(4.)),
    ("-", false, Key::Closer(0.5)),
    ("-", true, Key::Closer(0.25)),
];

fn key(stroke: &Keystroke) -> Option<Key> {
    let held = stroke.modifiers;
    if held.control || held.alt || held.platform {
        return None;
    }
    KEYS.iter()
        .find(|(name, shift, _)| *name == stroke.key && *shift == held.shift)
        .map(|(_, _, key)| *key)
}

/// Windows tells where the person is until this is dropped. Until the app has their leave, it tells nothing.
struct Located {
    locator: Geolocator,
    token: i64,
}

impl Located {
    fn new(orders: mpsc::Sender<Order>) -> Com<Self> {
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
