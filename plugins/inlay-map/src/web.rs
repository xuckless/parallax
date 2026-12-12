//! `map_view` on MapLibre GL JS (docs/inlay-media-web.md), which the app brings: the page's own `<script>`, or the files
//! in its assets. Nothing is fetched from anyone else's server for it.
//!
//! Markers kept by id and telling only the person's moves are ported from expo/exact packages/maps/web/index.js
//! @ dab9715. Copyright (c) 2026 650 Industries, Inc. (Expo). MIT, see third_party/exact/LICENSE.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

use js_sys::{JSON, Promise};
use parallax::gpui::{App, Edges, Hsla, Rgba, SharedString, Window};
use parallax_inlay::value::{Reader, Value as _};
use parallax_inlay::wire::event;
use parallax_inlay::{Emitter, Error, Peers, RustInlay, take_props};
use serde_json::{Value as Json, json};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Event, HtmlElement};

use crate::{MapCamera, Marker, Place};
use parallax_inlay::web::{self as dom, Listener};

#[wasm_bindgen]
extern "C" {
    /// Both resolve when called, which is after [`library`].
    #[wasm_bindgen(js_namespace = maplibregl, js_name = Map)]
    type GlMap;
    #[wasm_bindgen(constructor, catch, js_namespace = maplibregl, js_class = "Map")]
    fn new(options: &JsValue) -> Result<GlMap, JsValue>;

    #[wasm_bindgen(js_namespace = maplibregl, js_name = Marker)]
    type GlMarker;
    #[wasm_bindgen(constructor, catch, js_namespace = maplibregl, js_class = "Marker")]
    fn new(options: &JsValue) -> Result<GlMarker, JsValue>;
}

/// Where an app puts MapLibre when its page has no `<script>` for it: next to `index.html`, as `cargo parallax build
/// web` lays assets out.
const SCRIPT: &str = "assets/maplibre-gl.js";
const SHEET: &str = "assets/maplibre-gl.css";

/// The spec's zoom is the web's, of 256 px tiles; MapLibre's are 512 px wide (as in map.rs).
const ZOOM: f64 = 1.;

/// How far MapLibre tilts by itself, in degrees.
const STEEPEST: f64 = 60.;

/// `map_view`'s events, as its spec numbers them.
mod says {
    pub const MOVED: u16 = 0;
    pub const TAPPED: u16 = 1;
    pub const MARKER: u16 = 2;
    pub const FAILED: u16 = 3;
}

/// Bits of `map_view`'s props.
mod bit {
    pub const CAMERA: u64 = 1;
    pub const MARKERS: u64 = 1 << 2;
    pub const SHAPES: u64 = 1 << 3 | 1 << 4;
    pub const USER_LOCATION: u64 = 1 << 5;
    pub const GESTURES: u64 = 1 << 6 | 1 << 7 | 1 << 8 | 1 << 9;
    pub const INSETS: u64 = 1 << 10;
    pub const MAPLIBRE_STYLE: u64 = 1 << 11;
}

pub fn map_view(emitter: Emitter, _: &mut Window, _: &mut App) -> Result<Rc<dyn RustInlay>, Error> {
    let place = dom::element("map_view", "div", &[("style", dom::FILL)])?;
    let view = Rc::new_cyclic(|this| View {
        this: this.clone(),
        emitter,
        place,
        props: RefCell::new(crate::MapView::new(MapCamera::default())),
        map: RefCell::default(),
        styled: Cell::new(false),
        flying: Cell::new(false),
        markers: RefCell::default(),
        person: RefCell::default(),
        on: RefCell::default(),
    });
    let this = Rc::downgrade(&view);
    spawn_local(async move {
        let library = library().await;
        let Some(view) = this.upgrade() else { return };
        if let Err(error) = library.and_then(|()| view.start()) {
            let why = format!(
                "no map: {} (docs/inlay-media-web.md says how an app brings MapLibre)",
                dom::message(&error)
            );
            log::error!("inlay-map: {why}");
            view.emitter.say(event::BROKE, &SharedString::from(why));
        }
    });
    Ok(view)
}

/// Waits for MapLibre: the page's, or the assets', asked for once by whichever map is first.
async fn library() -> Result<(), JsValue> {
    let global: JsValue = js_sys::global().into();
    if !dom::get(&global, "maplibregl").is_undefined() {
        return Ok(());
    }
    let document = dom::document().ok_or("no document")?;
    let script = match document.get_element_by_id(SCRIPT) {
        Some(script) => script,
        None => {
            let sheet = document.create_element("link")?;
            sheet.set_attribute("rel", "stylesheet")?;
            sheet.set_attribute("href", SHEET)?;
            let script = document.create_element("script")?;
            script.set_id(SCRIPT);
            script.set_attribute("src", SCRIPT)?;
            let head = document.head().ok_or("no <head>")?;
            head.append_child(&sheet)?;
            head.append_child(&script)?;
            script
        }
    };
    let loaded = Promise::new(&mut |resolve, reject| {
        for (event, then) in [("load", resolve), ("error", reject)] {
            script
                .add_event_listener_with_callback(event, &then)
                .unwrap_or_else(|error| log::error!("inlay-map: {}", dom::message(&error)));
        }
    });
    JsFuture::from(loaded).await.map_err(|_| {
        // So that the next map asks again, here and below.
        script.remove();
        JsValue::from(format!("{SCRIPT} did not load"))
    })?;
    if dom::get(&global, "maplibregl").is_undefined() {
        script.remove();
        return Err(format!("{SCRIPT} is not MapLibre GL JS").into());
    }
    Ok(())
}

struct View {
    this: Weak<View>,
    emitter: Emitter,
    place: HtmlElement,
    props: RefCell<crate::MapView>,
    /// None until MapLibre is there.
    map: RefCell<Option<JsValue>>,
    /// The style has come: the map takes the app's lines and areas.
    styled: Cell<bool>,
    /// On the way to a `fly_to`, with the tilt free until it is there.
    flying: Cell<bool>,
    markers: RefCell<HashMap<SharedString, Pin>>,
    /// The person's dot, while the app wants one.
    person: RefCell<Option<Person>>,
    /// What the map calls, kept for as long as it may.
    on: RefCell<Vec<Call>>,
}

struct Pin {
    marker: Marker,
    shown: JsValue,
    _tapped: Listener,
}

struct Person {
    watch: i32,
    geolocation: JsValue,
    /// On the map since the first place came.
    dot: Rc<RefCell<Option<JsValue>>>,
    _moved: Call,
}

impl Drop for Person {
    fn drop(&mut self) {
        dom::call(&self.geolocation, "clearWatch", &[&self.watch.into()]).ok();
        if let Some(dot) = self.dot.take() {
            dom::call(&dot, "remove", &[]).ok();
        }
    }
}

type Call = Closure<dyn Fn(JsValue)>;
type Does = fn(&View, JsValue);

/// What the map's events do. Extend with a row per event.
const EVENTS: [(&str, Does); 5] = [
    ("moveend", View::moved),
    ("click", |view, event| {
        if let Some(at) = place(&dom::get(&event, "lngLat")) {
            view.emitter.say(says::TAPPED, &at);
        }
    }),
    ("style.load", |view, _| {
        view.styled.set(true);
        view.draw();
    }),
    // Everything in sight is there.
    ("load", |view, _| {
        view.emitter.emit(event::DRAWN, Vec::new())
    }),
    ("error", |view, event| {
        let why = dom::message(&dom::get(&event, "error"));
        log::warn!("inlay-map: {why}");
        if view.styled.get() {
            // A tile that did not come: the map shows without, as an OS's map without a network does.
            view.emitter.emit(event::DRAWN, Vec::new());
        } else if dom::get(&event, "sourceId").is_undefined() {
            // The style; only a tile of the style before has a source.
            view.emitter.say(says::FAILED, &SharedString::from(why));
        }
    }),
];

impl View {
    fn start(&self) -> Result<(), JsValue> {
        let props = self.props.borrow().clone();
        let mut options = camera(&props.camera);
        options["style"] = json!(props.maplibre_style.as_ref());
        options["maxPitch"] = json!(STEEPEST);
        // After any drag it would turn a map that is nearly north, also one that may not turn.
        options["bearingSnap"] = json!(0);
        let options = js(&options)?;
        dom::set(&options, "container", &self.place);
        let map: JsValue = GlMap::new(&options)?.into();
        let on = EVENTS
            .iter()
            .map(|(event, does)| {
                let (this, does) = (self.this.clone(), *does);
                let call = Call::new(move |event| {
                    if let Some(view) = this.upgrade() {
                        does(&view, event);
                    }
                });
                dom::call(&map, "on", &[&(*event).into(), call.as_ref()])?;
                Ok(call)
            })
            .collect::<Result<_, JsValue>>()?;
        self.on.replace(on);
        self.map.replace(Some(map));
        self.set(!bit::MAPLIBRE_STYLE);
        Ok(())
    }

    /// Calls the map's method, once there is a map.
    fn call(&self, name: &str, arguments: &[&JsValue]) -> Option<JsValue> {
        let map = self.map.borrow().clone()?;
        dom::call(&map, name, arguments)
            .inspect_err(|error| log::error!("inlay-map: {name}: {}", dom::message(error)))
            .ok()
    }

    fn set(&self, mask: u64) {
        let props = self.props.borrow().clone();
        let has = |bits| mask & bits != 0;
        if has(bit::MAPLIBRE_STYLE) {
            self.styled.set(false);
            // Made anew: a difference would drop the app's lines and areas and say no `style.load`.
            self.with(&json!({"diff": false}), |options| {
                self.call(
                    "setStyle",
                    &[&props.maplibre_style.as_ref().into(), options],
                )
            });
        }
        if has(bit::INSETS) {
            let Edges {
                top,
                right,
                bottom,
                left,
            } = props.insets;
            let padding = json!({"top": top, "right": right, "bottom": bottom, "left": left});
            self.with(&padding, |padding| self.call("setPadding", &[padding]));
        }
        // After the padding, which moves the centre.
        if has(bit::CAMERA | bit::INSETS) {
            // Free to tilt for the app's move.
            self.pitched([0., STEEPEST]);
            self.with(&camera(&props.camera), |to| self.call("jumpTo", &[to]));
        }
        if has(bit::GESTURES | bit::CAMERA | bit::INSETS) {
            self.gestures(&props);
        }
        if has(bit::SHAPES) {
            self.draw();
        }
        if has(bit::MARKERS) {
            self.pin(&props.markers);
        }
        if has(bit::USER_LOCATION) {
            self.person.take();
            if props.user_location {
                self.person.replace(self.follow());
            }
        }
    }

    fn with(&self, value: &Json, then: impl FnOnce(&JsValue) -> Option<JsValue>) {
        if let Ok(value) = js(value) {
            then(&value);
        }
    }

    fn pitched(&self, [least, most]: [f64; 2]) {
        self.call("setMinPitch", &[&least.into()]);
        self.call("setMaxPitch", &[&most.into()]);
    }

    fn gestures(&self, props: &crate::MapView) {
        let Some(map) = self.map.borrow().clone() else {
            return;
        };
        // MapLibre's handler → the prop that has it. Extend with a row per handler.
        let handlers = [
            ("dragPan", props.scroll),
            // Its arrows move the map, its + and - zoom.
            ("keyboard", props.scroll && props.zoom),
            ("scrollZoom", props.zoom),
            ("boxZoom", props.zoom),
            ("doubleClickZoom", props.zoom),
            // These turn the map too, or tilt it: what they may not is taken from them below.
            ("touchZoomRotate", props.zoom),
            ("dragRotate", props.rotate),
            ("touchPitch", props.pitch),
        ];
        for (handler, on) in handlers {
            let ask = if on { "enable" } else { "disable" };
            dom::call(&dom::get(&map, handler), ask, &[]).ok();
        }
        let turn = if props.rotate {
            "enableRotation"
        } else {
            "disableRotation"
        };
        for handler in ["touchZoomRotate", "keyboard"] {
            dom::call(&dom::get(&map, handler), turn, &[]).ok();
        }
        self.hold(props);
    }

    /// A drag with the right button turns and tilts at once: a tilt it may not change is held where the app put it.
    fn hold(&self, props: &crate::MapView) {
        self.pitched([0., STEEPEST]);
        if !props.pitch {
            self.pitched([props.camera.pitch.clamp(0., STEEPEST); 2]);
        }
    }

    fn moved(&self, event: JsValue) {
        // The app's own moves have none.
        if dom::get(&event, "originalEvent").is_undefined() {
            if self.flying.replace(false) {
                let props = self.props.borrow().clone();
                self.hold(&props);
            }
            return;
        }
        let number = |name| self.call(name, &[]).and_then(|value| value.as_f64());
        let center = self.call("getCenter", &[]).as_ref().and_then(place);
        let (Some(center), Some(zoom), Some(bearing), Some(pitch)) = (
            center,
            number("getZoom"),
            number("getBearing"),
            number("getPitch"),
        ) else {
            return;
        };
        let camera = MapCamera {
            center,
            zoom: zoom + ZOOM,
            bearing,
            pitch,
        };
        self.props.borrow_mut().camera = camera;
        self.emitter.say(says::MOVED, &camera);
    }

    /// The lines and areas: a source each, styled by what every shape brings.
    fn draw(&self) {
        if !self.styled.get() {
            return;
        }
        let props = self.props.borrow().clone();
        let areas = props.areas.iter().map(|area| {
            let mut ring = points(&area.points);
            // A ring ends where it began.
            ring.extend(ring.first().cloned());
            feature(
                json!({"type": "Polygon", "coordinates": [ring]}),
                json!({"fill": css(area.fill), "stroke": css(area.stroke), "width": area.width}),
            )
        });
        let lines = props.lines.iter().map(|line| {
            feature(
                json!({"type": "LineString", "coordinates": points(&line.points)}),
                json!({"stroke": css(line.color), "width": line.width}),
            )
        });
        self.source("parallax-areas", areas.collect());
        self.source("parallax-lines", lines.collect());
        let stroke = json!({"line-color": ["get", "stroke"], "line-width": ["get", "width"]});
        // Bottom to top.
        let layers = [
            (
                "parallax-fills",
                "fill",
                "parallax-areas",
                json!({"fill-color": ["get", "fill"]}),
            ),
            ("parallax-strokes", "line", "parallax-areas", stroke.clone()),
            ("parallax-lines", "line", "parallax-lines", stroke),
        ];
        for (id, kind, source, paint) in layers {
            if self
                .call("getLayer", &[&id.into()])
                .is_some_and(|layer| !layer.is_undefined())
            {
                continue;
            }
            let mut layer = json!({"id": id, "type": kind, "source": source, "paint": paint});
            if kind == "line" {
                layer["layout"] = json!({"line-cap": "round", "line-join": "round"});
            }
            self.with(&layer, |layer| self.call("addLayer", &[layer]));
        }
    }

    fn source(&self, id: &str, features: Vec<Json>) {
        let data = json!({"type": "FeatureCollection", "features": features});
        let there = self
            .call("getSource", &[&id.into()])
            .filter(|source| !source.is_undefined());
        match there {
            Some(source) => self.with(&data, |data| dom::call(&source, "setData", &[data]).ok()),
            None => self.with(&json!({"type": "geojson", "data": data}), |source| {
                self.call("addSource", &[&id.into(), source])
            }),
        }
    }

    /// Only the markers that differ are made again.
    fn pin(&self, markers: &[Marker]) {
        let Some(map) = self.map.borrow().clone() else {
            return;
        };
        let mut pins = self.markers.borrow_mut();
        pins.retain(|id, pin| {
            let stays = markers
                .iter()
                .any(|marker| marker.id == *id && *marker == pin.marker);
            if !stays {
                dom::call(&pin.shown, "remove", &[]).ok();
            }
            stays
        });
        for marker in markers {
            if pins.contains_key(&marker.id) {
                continue;
            }
            match self.make(&map, marker) {
                Ok(pin) => drop(pins.insert(marker.id.clone(), pin)),
                Err(error) => log::error!("inlay-map: a marker: {}", dom::message(&error)),
            }
        }
    }

    fn make(&self, map: &JsValue, marker: &Marker) -> Result<Pin, JsValue> {
        let options = match marker.color {
            Some(color) => json!({"color": css(color)}),
            None => json!({}),
        };
        let shown: JsValue = GlMarker::new(&js(&options)?)?.into();
        dom::call(&shown, "setLngLat", &[&js(&lng_lat(&marker.at))?])?;
        dom::call(&shown, "addTo", &[map])?;
        let element: HtmlElement = dom::call(&shown, "getElement", &[])?.dyn_into()?;
        element.set_attribute("role", "button")?;
        element.set_attribute("aria-label", &marker.title)?;
        element.set_title(&marker.title);
        element.style().set_property("cursor", "pointer")?;
        let (this, id) = (self.this.clone(), marker.id.clone());
        let tapped = Listener::new(&element, "click", move |event: Event| {
            // Not a tap on the map under it.
            event.stop_propagation();
            if let Some(view) = this.upgrade() {
                view.emitter.say(says::MARKER, &id);
            }
        });
        Ok(Pin {
            marker: marker.clone(),
            shown,
            _tapped: tapped,
        })
    }

    /// A dot at the person's place. MapLibre's own control would take the camera there.
    fn follow(&self) -> Option<Person> {
        let map = self.map.borrow().clone()?;
        let navigator = web_sys::window()?.navigator();
        // Undefined on a page that did not come over HTTPS.
        let geolocation = Some(dom::get(&navigator, "geolocation")).filter(JsValue::is_object)?;
        let dot = Rc::<RefCell<Option<JsValue>>>::default();
        let shown = dot.clone();
        let moved = Call::new(move |position: JsValue| {
            let coords = dom::get(&position, "coords");
            let side = |name| dom::get(&coords, name).as_f64();
            let (Some(latitude), Some(longitude)) = (side("latitude"), side("longitude")) else {
                return;
            };
            let at = lng_lat(&Place {
                latitude,
                longitude,
            });
            if let Err(error) = put(&map, &shown, &at) {
                log::error!("inlay-map: the person's place: {}", dom::message(&error));
            }
        });
        // Refused, it says nothing: the app asked for the permission, or the browser asks now.
        let watch = dom::call(&geolocation, "watchPosition", &[moved.as_ref()]).ok()?;
        Some(Person {
            watch: watch.as_f64()? as i32,
            geolocation,
            dot,
            _moved: moved,
        })
    }
}

/// Moves the person's dot, made at its first place.
fn put(map: &JsValue, dot: &RefCell<Option<JsValue>>, at: &Json) -> Result<(), JsValue> {
    let at = js(at)?;
    if let Some(dot) = &*dot.borrow() {
        dom::call(dot, "setLngLat", &[&at])?;
        return Ok(());
    }
    let element = dom::document()
        .ok_or("no document")?
        .create_element("div")?;
    // MapLibre's stylesheet draws it.
    element.set_class_name("maplibregl-user-location-dot");
    let options = js(&json!({}))?;
    dom::set(&options, "element", &element);
    let made: JsValue = GlMarker::new(&options)?.into();
    dom::call(&made, "setLngLat", &[&at])?;
    dom::call(&made, "addTo", &[map])?;
    dot.replace(Some(made));
    Ok(())
}

fn js(value: &Json) -> Result<JsValue, JsValue> {
    JSON::parse(&value.to_string())
}

fn camera(camera: &MapCamera) -> Json {
    json!({
        "center": lng_lat(&camera.center),
        "zoom": camera.zoom - ZOOM,
        "bearing": camera.bearing,
        "pitch": camera.pitch.clamp(0., STEEPEST),
    })
}

/// MapLibre's order, as GeoJSON's.
fn lng_lat(place: &Place) -> Json {
    json!([place.longitude, place.latitude])
}

fn place(lng_lat: &JsValue) -> Option<Place> {
    Some(Place {
        latitude: dom::get(lng_lat, "lat").as_f64()?,
        longitude: dom::get(lng_lat, "lng").as_f64()?,
    })
}

fn points(places: &[Place]) -> Vec<Json> {
    places.iter().map(lng_lat).collect()
}

fn feature(geometry: Json, properties: Json) -> Json {
    json!({"type": "Feature", "geometry": geometry, "properties": properties})
}

fn css(color: Hsla) -> String {
    format!("#{:08x}", u32::from(Rgba::from(color)))
}

impl RustInlay for View {
    fn view(&self) -> Option<NonNull<c_void>> {
        dom::pointer(&self.place)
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
        // Until there is a map, its start reads them all.
        if self.map.borrow().is_some() {
            self.set(mask);
        }
    }

    fn command(&self, index: u16, from: &mut Reader, _: &Peers) {
        // `fly_to`, the only one.
        match (index, MapCamera::take(from)) {
            (0, Some(to)) => {
                // Until there is a map, its start goes there.
                self.props.borrow_mut().camera = to;
                // Ends the flight before, if any.
                self.call("stop", &[]);
                self.flying.set(self.map.borrow().is_some());
                self.pitched([0., STEEPEST]);
                self.with(&camera(&to), |to| self.call("flyTo", &[to]));
            }
            _ => log::error!("inlay-map: map_view's command {index} does not decode"),
        }
    }
}

impl Drop for View {
    fn drop(&mut self) {
        self.person.take();
        // Frees the WebGL context, of which a page has few.
        self.call("remove", &[]);
    }
}
