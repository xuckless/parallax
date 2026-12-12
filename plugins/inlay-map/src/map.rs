//! A MapLibre Native map, for targets whose OS has none to embed. Knows no OS but its [`Screen`]: [`Order`]s in,
//! frames and events out. It runs on a thread of its own; MapLibre works on others, and calls back with more orders.
//!
//! Ported from maplibre/maplibre-gl-js src/ui/handler/mouse.ts (how a drag turns and tilts) @
//! 7f8c5489e12a60171e63d2b6e505aec03a39c355. Copyright (c) 2023, MapLibre contributors; (c) 2020, Mapbox.
//! BSD-3-Clause, see third_party/maplibre-gl-js/LICENSE.

use std::sync::Weak;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use maplibre_native_ffi::{
    AnimationOptions, CameraDelta, CameraOptions, CameraUpdate, CameraUpdateMode, EdgeInsets,
    GestureMomentum, GesturePhase, LatLng, LogicalExtent, LogicalSize, MapHandle, MapOptions,
    MapProjectionHandle, PanMomentum, RenderDriverKind, RenderResult, RenderSessionAttachOptions,
    RenderSessionHandle, RenderedFeatureQueryOptions, RenderedQueryGeometry, Result,
    RuntimeEventFlag, RuntimeEventHandler, RuntimeEventType, RuntimeHandle, ScreenBox, ScreenPoint,
    Wake,
};
use parallax::gpui::{Hsla, Rgba};
use parallax_inlay::InlayEventSender;
use serde_json::{Value as Json, json};

use crate::screen::Screen;
use crate::{MapCamera, MapCoordinate, MapViewEvent, MapViewProps};

/// The spec's zoom is the web's, of 256 px tiles; MapLibre's are 512 px wide.
const ZOOM: f64 = 1.;

/// What the map's thread hears. Places and lengths are logical px from the view's top left.
pub enum Order {
    Props(u64, Box<MapViewProps>),
    AnimateCameraTo(MapCamera),
    /// And the window's scale.
    Size([u32; 2], f64),
    /// Whether anyone can see it.
    Seen(bool),
    /// Where the person is, when the app wants it shown.
    Here(Option<MapCoordinate>),
    Press([f64; 2], Hold),
    Drag([f64; 2]),
    Release([f64; 2]),
    /// The content moved by so much, as by a finger.
    Pan([f64; 2]),
    /// So many times closer about a place: at once, or as an animation.
    Closer(f64, [f64; 2], bool),
    Key(Key),
    /// MapLibre has something new to draw.
    Redraw,
    /// It has drawn.
    Frame,
    Happened(RuntimeEventType, String),
    /// The compositor takes no dmabufs after all: the map starts over, and the screen copies it.
    #[cfg(target_os = "linux")]
    Anew,
}

/// What a drag does, by its button.
#[derive(Clone, Copy, PartialEq)]
pub enum Hold {
    Move,
    /// Across turns the map, down tilts it.
    Turn,
}

#[derive(Clone, Copy)]
pub enum Key {
    Pan([f64; 2]),
    /// About the middle.
    Closer(f64),
    Turn(f64),
    Tilt(f64),
}

/// How far a press may move and still be a tap.
const SLOP: f64 = 4.;
/// Around a tap, to find the marker under it.
const FINGER: f64 = 6.;
/// A drag turns and tilts by so many degrees a px (MapLibre GL JS' mouse handlers).
const TURN: f64 = 0.8;
const TILT: f64 = -0.5;
/// How long a key's or a double click's change takes, in ms (MapLibre GL JS' `easeTo`s of about this).
const STEP: f64 = 300.;
/// The last of a drag, which says how fast it was let go.
const TRAIL: Duration = Duration::from_millis(100);
/// After the person's last input, and while the map still glides, when to look whether it rests.
const REST: Duration = Duration::from_millis(150);

const MARKERS: &str = "parallax-markers";
const LINES: &str = "parallax-lines";
const AREAS: &str = "parallax-areas";
const HERE: &str = "parallax-here";

/// Runs a map until `orders` closes. `to` fills it too, for MapLibre's callbacks.
pub fn run(
    event_sender: InlayEventSender,
    screen: Screen,
    to: Weak<Sender<Order>>,
    orders: &Receiver<Order>,
) {
    let mut thread = Thread {
        event_sender,
        to,
        props: None,
        size: [0; 2],
        scale: 1.,
        here: None,
        sight: Sight::Seen,
        held: None,
        rest: None,
        live: None,
        screen,
    };
    loop {
        let order = match thread.rest {
            None => orders.recv().ok(),
            Some(at) => match orders.recv_timeout(at.saturating_duration_since(Instant::now())) {
                Err(RecvTimeoutError::Timeout) => {
                    thread.look_whether_it_rests();
                    continue;
                }
                order => order.ok(),
            },
        };
        let Some(order) = order else {
            return;
        };
        if let Err(error) = thread.hear(order) {
            log::warn!("inlay-map: {error}");
        }
    }
}

struct Thread {
    event_sender: InlayEventSender,
    to: Weak<Sender<Order>>,
    props: Option<MapViewProps>,
    size: [u32; 2],
    scale: f64,
    here: Option<MapCoordinate>,
    sight: Sight,
    held: Option<Held>,
    /// When to look whether the person's change has come to rest.
    rest: Option<Instant>,
    live: Option<Live>,
    screen: Screen,
}

/// Whether anyone can see the map.
#[derive(Clone, Copy)]
enum Sight {
    Seen,
    /// `stale` once something new to draw came meanwhile.
    Unseen {
        stale: bool,
    },
}

/// The map, once the view has a size. Let go in this order, as MapLibre wants it.
struct Live {
    session: RenderSessionHandle,
    map: MapHandle,
    _runtime: RuntimeHandle,
    /// The style has loaded, and our layers are in it.
    styled: bool,
}

/// A button that is down on the map.
struct Held {
    by: Hold,
    from: [f64; 2],
    moved: bool,
    trail: Vec<(Instant, [f64; 2])>,
}

impl Thread {
    fn hear(&mut self, order: Order) -> Result<()> {
        match order {
            Order::Props(mask, props) => {
                let mut props = *props;
                // The person may have moved it since these were sent.
                if let Some(now) = self
                    .props
                    .as_ref()
                    .filter(|_| mask & MapViewProps::CAMERA == 0)
                {
                    props.camera = now.camera;
                }
                self.props = Some(props);
                match &self.live {
                    Some(_) => self.apply(mask)?,
                    None => self.open(),
                }
            }
            Order::Size(size, scale) => {
                // A map keeps its scale for life.
                if self.scale != scale {
                    self.end()?;
                }
                (self.size, self.scale) = (size, scale);
                match &self.live {
                    Some(live) if size.iter().all(|length| *length > 0) => {
                        let size = LogicalSize::new(size[0], size[1]);
                        self.screen.resize(&live.session, size)?;
                    }
                    Some(_) => {}
                    None => self.open(),
                }
            }
            #[cfg(target_os = "linux")]
            Order::Anew => {
                self.end()?;
                self.open();
            }
            Order::Here(here) => {
                self.here = here;
                self.dress(|layer| layer == HERE)?;
            }
            Order::Seen(seen) => {
                let stale = matches!(self.sight, Sight::Unseen { stale: true });
                self.sight = match seen {
                    true => Sight::Seen,
                    false => Sight::Unseen { stale },
                };
                if seen && stale {
                    self.redraw()?;
                }
            }
            Order::Redraw => self.redraw()?,
            Order::Frame => self.frame(),
            Order::Happened(RuntimeEventType::MapStyleLoaded, _) => {
                self.add_layers()?;
                self.dress(|_| true)?;
                self.redraw()?;
            }
            Order::Happened(_, why) => {
                MapViewEvent::LoadingFailed(why.into()).send_to_app(&self.event_sender)
            }
            Order::AnimateCameraTo(camera) => {
                if let Some(live) = &self.live {
                    live.map.discarding().update_camera(&CameraUpdate {
                        mode: CameraUpdateMode::Fly,
                        camera: options(&camera),
                        ..Default::default()
                    })?;
                }
            }
            Order::Press(at, by) => {
                self.held = Some(Held {
                    by,
                    from: at,
                    moved: false,
                    trail: vec![(Instant::now(), at)],
                });
                // Stops whatever glides.
                self.change(CameraDelta {
                    gesture_phase: GesturePhase::Begin,
                    ..Default::default()
                })?;
            }
            Order::Drag(at) => self.drag(at)?,
            Order::Release(at) => self.release(at)?,
            Order::Pan(by) => {
                if self.may(|props| props.scroll_gesture_enabled) {
                    self.change(CameraDelta {
                        offset: Some(point(by)),
                        ..Default::default()
                    })?;
                }
            }
            Order::Closer(by, at, slowly) => {
                if self.may(|props| props.zoom_gesture_enabled) && by.is_finite() && by > 0. {
                    self.change(CameraDelta {
                        scale: Some(by),
                        anchor: Some(point(at)),
                        animation: animation(slowly),
                        ..Default::default()
                    })?;
                }
            }
            Order::Key(key) => self.key(key)?,
        }
        Ok(())
    }

    fn may(&self, what: impl Fn(&MapViewProps) -> bool) -> bool {
        self.props.as_ref().is_some_and(what)
    }

    /// Lets go of the map, for another where it was.
    fn end(&mut self) -> Result<()> {
        if let Some(live) = self.live.take()
            && let Some(props) = &mut self.props
        {
            props.camera = camera(&live)?;
        }
        Ok(())
    }

    /// Makes the map once there is something to show and room for it.
    fn open(&mut self) {
        if self.props.is_none() || self.size.contains(&0) {
            return;
        }
        match self.make() {
            Ok(live) => {
                self.live = Some(live);
                if let Err(error) = self.apply(!0) {
                    log::error!("inlay-map: {error}");
                }
            }
            Err(why) => self.event_sender.view_failed(why),
        }
    }

    fn make(&self) -> std::result::Result<Live, String> {
        let refused = |error: maplibre_native_ffi::Error| format!("MapLibre cannot start: {error}");
        let wake = |order: fn() -> Order| {
            let to = self.to.clone();
            Wake::new(move || {
                to.upgrade().map(|to| to.send(order()));
            })
        };
        let [width, height] = self.size;
        let runtime = RuntimeHandle::create(None).map_err(refused)?;
        let events = self.to.clone();
        let hear = RuntimeEventHandler::new(move |happened| {
            for event in happened {
                let order = Order::Happened(event.r#type, event.message);
                events.upgrade().map(|events| events.send(order));
            }
        });
        runtime
            .discarding()
            .set_event_handler(hear)
            .map_err(refused)?;
        let extent = LogicalExtent::new(width, height, self.scale);
        let (map, made) = runtime
            .create_map(&MapOptions {
                event_mask: Some(
                    RuntimeEventFlag::MAP_STYLE_LOADED | RuntimeEventFlag::MAP_LOADING_FAILED,
                ),
                ..MapOptions::new(extent)
            })
            .map_err(refused)?;
        made.wait().map_err(refused)?;
        let options = RenderSessionAttachOptions {
            redraw_wake: wake(|| Order::Redraw),
            frame_wake: wake(|| Order::Frame),
            ..RenderSessionAttachOptions::new(RenderDriverKind::CoreWorker)
        };
        let size = LogicalSize::new(width, height);
        let session = self.screen.attach(&map, size, &options).map_err(refused)?;
        Ok(Live {
            session,
            map,
            _runtime: runtime,
            styled: false,
        })
    }

    fn apply(&mut self, mask: u64) -> Result<()> {
        let (Some(live), Some(props)) = (&mut self.live, &self.props) else {
            return Ok(());
        };
        let map = live.map.discarding();
        if mask & (MapViewProps::CAMERA | MapViewProps::CONTENT_INSETS) != 0 {
            let camera = match mask & MapViewProps::CAMERA {
                0 => CameraOptions::default(),
                _ => options(&props.camera),
            };
            let insets = props.content_insets;
            map.update_camera(&CameraUpdate {
                camera: CameraOptions {
                    padding: Some(EdgeInsets {
                        top: insets.top,
                        left: insets.left,
                        bottom: insets.bottom,
                        right: insets.right,
                    }),
                    ..camera
                },
                ..Default::default()
            })?;
        }
        if mask & MapViewProps::MAPLIBRE_STYLE_URL != 0 {
            live.styled = false;
            let style = props.maplibre_style_url.trim_start();
            match style.starts_with('{') {
                true => map.set_style_json(style)?,
                false => map.set_style_url(style)?,
            }
        }
        const DATA: [(u64, &str); 3] = [
            (MapViewProps::MARKERS, MARKERS),
            (MapViewProps::LINES, LINES),
            (MapViewProps::AREAS, AREAS),
        ];
        self.dress(|source| {
            DATA.iter()
                .any(|(bit, name)| mask & bit != 0 && *name == source)
        })
    }

    /// Our own layers on top of the style's, empty.
    fn add_layers(&mut self) -> Result<()> {
        let Some(live) = &mut self.live else {
            return Ok(());
        };
        let map = live.map.discarding();
        map.begin_command_group()?;
        for source in [AREAS, LINES, HERE, MARKERS] {
            map.add_geo_json_source(source, None, None)?;
        }
        // Bottom first. To add one: its row, and its source above.
        let layers = [
            json!({
                "id": "parallax-area-fills", "type": "fill", "source": AREAS,
                "paint": { "fill-color": ["get", "fill"] },
            }),
            json!({
                "id": "parallax-area-edges", "type": "line", "source": AREAS,
                "paint": { "line-color": ["get", "stroke"], "line-width": ["get", "width"] },
            }),
            json!({
                "id": LINES, "type": "line", "source": LINES,
                "layout": { "line-cap": "round", "line-join": "round" },
                "paint": { "line-color": ["get", "color"], "line-width": ["get", "width"] },
            }),
            json!({
                "id": HERE, "type": "circle", "source": HERE,
                "paint": {
                    "circle-color": "#0078d4", "circle-radius": 7,
                    "circle-stroke-color": "#ffffff", "circle-stroke-width": 3,
                },
            }),
            json!({
                "id": MARKERS, "type": "circle", "source": MARKERS,
                "paint": {
                    "circle-color": ["get", "color"], "circle-radius": 9,
                    "circle-stroke-color": "#ffffff", "circle-stroke-width": 2,
                },
            }),
        ];
        for layer in layers {
            map.add_style_layer_json(&layer.to_string(), None)?;
        }
        map.end_command_group()?;
        live.styled = true;
        Ok(())
    }

    /// Puts the props' markers, lines and areas, and the person, in their sources.
    fn dress(&self, wanted: impl Fn(&str) -> bool) -> Result<()> {
        let (Some(live), Some(props)) = (&self.live, &self.props) else {
            return Ok(());
        };
        // It is all put in when the style has loaded.
        if !live.styled {
            return Ok(());
        }
        let data: [(&str, &dyn Fn() -> Vec<Json>); 4] = [
            (MARKERS, &|| {
                let markers = props.markers.iter().map(|marker| {
                    let color = marker.color.map_or("#d13438".into(), css);
                    let about = json!({ "id": *marker.id, "color": color });
                    feature("Point", json!(position(&marker.coordinate)), about)
                });
                markers.collect()
            }),
            (LINES, &|| {
                let lines = props.lines.iter().map(|line| {
                    let points: Vec<_> = line.points.iter().map(position).collect();
                    let about =
                        json!({ "id": *line.id, "color": css(line.color), "width": line.width });
                    feature("LineString", json!(points), about)
                });
                lines.collect()
            }),
            (AREAS, &|| {
                let areas = props.areas.iter().map(|area| {
                    // A ring ends where it starts.
                    let ring = area.points.iter().chain(area.points.first());
                    let ring: Vec<_> = ring.map(position).collect();
                    let about = json!({
                        "id": *area.id, "fill": css(area.fill_color), "stroke": css(area.stroke_color),
                        "width": area.stroke_width,
                    });
                    feature("Polygon", json!([ring]), about)
                });
                areas.collect()
            }),
            (HERE, &|| {
                let here = self.here.iter();
                here.map(|here| feature("Point", json!(position(here)), json!({})))
                    .collect()
            }),
        ];
        for (source, features) in data.iter().filter(|(source, _)| wanted(source)) {
            let collection = json!({ "type": "FeatureCollection", "features": features() });
            live.map
                .discarding()
                .set_geo_json_source_data(source, &collection.to_string())?;
        }
        Ok(())
    }

    fn redraw(&mut self) -> Result<()> {
        let Some(live) = &self.live else {
            return Ok(());
        };
        if let Sight::Unseen { stale } = &mut self.sight {
            *stale = true;
            return Ok(());
        }
        // Until the first style is there, the app's placeholder stays up: a map without one is blank.
        match live.styled || self.screen.has_drawn() {
            true => live.session.demand_frame(&Default::default()),
            false => Ok(()),
        }
    }

    fn frame(&mut self) {
        let Some(live) = &self.live else {
            return;
        };
        if let Err(why) = draw(&mut self.screen, &live.session) {
            // One that has drawn lost its GPU: another view gets another. One that never did cannot.
            let lost = self.screen.has_drawn();
            self.live = None;
            match lost {
                true => {
                    log::warn!("inlay-map: the map is made again: {why}");
                    self.event_sender.graphics_device_lost();
                }
                false => self.event_sender.view_failed(why),
            }
        }
    }

    /// The person changes the camera.
    fn change(&mut self, delta: CameraDelta) -> Result<()> {
        let Some(live) = &self.live else {
            return Ok(());
        };
        live.map.discarding().apply_camera_delta(&delta)?;
        // A press that does not move the map, or may not, says nothing of it.
        if delta.offset.is_some()
            || delta.scale.is_some()
            || delta.bearing.is_some()
            || delta.pitch.is_some()
        {
            self.rest = Some(Instant::now() + REST);
        }
        Ok(())
    }

    fn look_whether_it_rests(&mut self) {
        self.rest = None;
        let Some(live) = &self.live else {
            return;
        };
        match live.map.get_snapshot() {
            Ok(now)
                if self.held.is_some() || now.gesture_in_progress || now.transition_in_progress =>
            {
                self.rest = Some(Instant::now() + REST);
            }
            Ok(_) => match camera(live) {
                Ok(camera) => {
                    MapViewEvent::CameraMovedByUser(camera).send_to_app(&self.event_sender)
                }
                Err(error) => log::warn!("inlay-map: {error}"),
            },
            Err(error) => log::warn!("inlay-map: {error}"),
        }
    }

    fn drag(&mut self, at: [f64; 2]) -> Result<()> {
        let Some(held) = &mut self.held else {
            return Ok(());
        };
        held.moved |= (at[0] - held.from[0]).hypot(at[1] - held.from[1]) > SLOP;
        if !held.moved {
            return Ok(());
        }
        let now = Instant::now();
        let (_, last) = held.trail.last().copied().unwrap_or((now, held.from));
        held.trail.retain(|(then, _)| now - *then < TRAIL);
        held.trail.push((now, at));
        let by = held.by;
        let [across, down] = [0, 1].map(|axis| at[axis] - last[axis]);
        let delta = match by {
            Hold::Move => CameraDelta {
                offset: self
                    .may(|props| props.scroll_gesture_enabled)
                    .then(|| point([across, down])),
                ..Default::default()
            },
            Hold::Turn => CameraDelta {
                bearing: self
                    .may(|props| props.rotate_gesture_enabled)
                    .then_some(across * TURN),
                pitch: self
                    .may(|props| props.pitch_gesture_enabled)
                    .then_some(down * TILT),
                ..Default::default()
            },
        };
        self.change(CameraDelta {
            gesture_phase: GesturePhase::Update,
            ..delta
        })
    }

    fn release(&mut self, at: [f64; 2]) -> Result<()> {
        let Some(held) = self.held.take() else {
            return Ok(());
        };
        let glides =
            held.moved && held.by == Hold::Move && self.may(|props| props.scroll_gesture_enabled);
        let recent = held.trail.iter().find(|(then, _)| then.elapsed() < TRAIL);
        let velocity = recent.filter(|_| glides).map(|(then, from)| {
            // A frame at the least: two events at once are no speed.
            let seconds = then.elapsed().as_secs_f64().max(1. / 60.);
            point([0, 1].map(|axis| (at[axis] - from[axis]) / seconds))
        });
        self.change(CameraDelta {
            momentum: velocity.map(|velocity| GestureMomentum {
                pan: PanMomentum {
                    velocity: Some(velocity),
                    ..Default::default()
                },
                ..Default::default()
            }),
            gesture_phase: GesturePhase::End,
            ..Default::default()
        })?;
        match held.moved || held.by == Hold::Turn {
            true => Ok(()),
            false => self.tap(at),
        }
    }

    fn tap(&self, at: [f64; 2]) -> Result<()> {
        let Some(live) = &self.live else {
            return Ok(());
        };
        if live.styled {
            let around = ScreenBox {
                min: point(at.map(|at| at - FINGER)),
                max: point(at.map(|at| at + FINGER)),
            };
            let ours = RenderedFeatureQueryOptions {
                layer_ids: Some(&[MARKERS]),
                ..Default::default()
            };
            let found = live
                .session
                .query_rendered_features(&RenderedQueryGeometry::Box(around), Some(&ours))?
                .wait()?;
            let id = found.first().and_then(|found| {
                let feature: Json = serde_json::from_str(&found.feature).ok()?;
                Some(feature["properties"]["id"].as_str()?.to_owned())
            });
            if let Some(id) = id {
                MapViewEvent::MarkerTapped(id.into()).send_to_app(&self.event_sender);
                return Ok(());
            }
        }
        let place = MapProjectionHandle::create(&live.map.get_snapshot()?.view)?
            .lat_lng_for_pixel(point(at))?;
        let place = MapCoordinate {
            latitude: place.latitude,
            longitude: place.longitude,
        };
        MapViewEvent::MapTapped(place).send_to_app(&self.event_sender);
        Ok(())
    }

    fn key(&mut self, key: Key) -> Result<()> {
        let delta = match key {
            Key::Pan(by) => CameraDelta {
                offset: self
                    .may(|props| props.scroll_gesture_enabled)
                    .then(|| point(by)),
                ..Default::default()
            },
            Key::Closer(by) => CameraDelta {
                scale: self.may(|props| props.zoom_gesture_enabled).then_some(by),
                ..Default::default()
            },
            Key::Turn(by) => CameraDelta {
                bearing: self.may(|props| props.rotate_gesture_enabled).then_some(by),
                ..Default::default()
            },
            Key::Tilt(by) => CameraDelta {
                pitch: self.may(|props| props.pitch_gesture_enabled).then_some(by),
                ..Default::default()
            },
        };
        self.change(CameraDelta {
            animation: animation(true),
            ..delta
        })
    }
}

/// Shows the newest frame, or says why none can come any more.
fn draw(screen: &mut Screen, session: &RenderSessionHandle) -> std::result::Result<(), String> {
    let said = |error: maplibre_native_ffi::Error| error.to_string();
    let results = session.drain_frame_results().map_err(said)?;
    if results
        .iter()
        .any(|result| result.disposition == RenderResult::Failed)
    {
        return Err(session.get_failure().map_err(said)?);
    }
    screen.show(session)
}

/// Where the map looks now.
fn camera(live: &Live) -> Result<MapCamera> {
    let camera = live.map.get_snapshot()?.view.camera;
    Ok(MapCamera {
        center: MapCoordinate {
            latitude: camera.center.latitude,
            longitude: camera.center.longitude,
        },
        zoom_level: camera.zoom + ZOOM,
        bearing_degrees: camera.bearing,
        pitch_degrees: camera.pitch,
    })
}

fn point([x, y]: [f64; 2]) -> ScreenPoint {
    ScreenPoint::new(x, y)
}

fn animation(slowly: bool) -> AnimationOptions {
    AnimationOptions {
        duration_ms: slowly.then_some(STEP),
        ..Default::default()
    }
}

fn options(camera: &MapCamera) -> CameraOptions {
    let MapCoordinate {
        latitude,
        longitude,
    } = camera.center;
    CameraOptions {
        center: Some(LatLng::new(latitude, longitude)),
        zoom: Some(camera.zoom_level - ZOOM),
        bearing: Some(camera.bearing_degrees),
        pitch: Some(camera.pitch_degrees),
        ..Default::default()
    }
}

/// GeoJSON's order.
fn position(place: &MapCoordinate) -> [f64; 2] {
    [place.longitude, place.latitude]
}

fn feature(kind: &str, coordinates: Json, about: Json) -> Json {
    json!({
        "type": "Feature",
        "geometry": { "type": kind, "coordinates": coordinates },
        "properties": about,
    })
}

fn css(color: Hsla) -> String {
    let Rgba { r, g, b, a } = color.into();
    let [r, g, b] = [r, g, b].map(|channel| (channel * 255.).round());
    format!("rgba({r},{g},{b},{a})")
}
