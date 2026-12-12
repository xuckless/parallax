//! `player`, `video` and `video_controls` on the browser's `<video>` (docs/inlay-media-web.md). The player owns the one
//! element; a view is a box the element moves into, so the player plays on without one.
//!
//! The status, buffered, first-frame, full-screen and picture-in-picture rules are ported from expo/expo
//! packages/expo-video/src/{VideoPlayer,VideoView}.web.tsx @ 0252412. Copyright (c) 2015-present 650 Industries, Inc.
//! (aka Expo). MIT, see third_party/expo/LICENSE.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

use js_sys::{Object, Promise};
use parallax::gpui::{App, SharedString, Window};
use parallax_inlay::value::{Reader, Value as _};
use parallax_inlay::wire::{Id, event};
use parallax_inlay::{Emitter, Error, Peers, RustInlay, Sight, take_props};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{HtmlElement, HtmlVideoElement};

use crate::{PlayerStatus, PlayerTime, VideoFit, VideoSize};
use parallax_inlay::web::{self as dom, Listener};

/// `readyState` from which the frame at the current time is there.
const HAVE_CURRENT_DATA: u16 = 2;

/// Bits of `player`'s props.
const SOURCE: u64 = 1;
const PLAYING: u64 = 1 << 1;
const NAMES: u64 = 1 << 9 | 1 << 10;
const TIME_EVERY: u64 = 1 << 11;

/// `player`'s events, as its spec numbers them.
mod says {
    pub const STATUS: u16 = 0;
    pub const TIME: u16 = 1;
    pub const PLAYING: u16 = 2;
    pub const SIZED: u16 = 3;
    pub const FAILED: u16 = 4;
}

pub fn player(emitter: Emitter, _: &mut Window, _: &mut App) -> Result<Rc<dyn RustInlay>, Error> {
    let attributes = [
        // No full screen of iOS's own on play.
        ("playsinline", ""),
        ("preload", "auto"),
        ("style", dom::FILL),
    ];
    let video: HtmlVideoElement = dom::element("player", "video", &attributes)?;
    dom::park(&video);
    let player = Rc::new_cyclic(|this: &Weak<Player>| Player {
        this: this.clone(),
        emitter,
        props: RefCell::new(crate::Player::new("")),
        status: Cell::new(None),
        views: RefCell::default(),
        ticks: Cell::new(0),
        _listeners: Player::listen(this, &video),
        video,
    });
    Ok(player)
}

pub fn video(emitter: Emitter, _: &mut Window, _: &mut App) -> Result<Rc<dyn RustInlay>, Error> {
    View::make("video", emitter, Shape::Picture)
}

pub fn video_controls(
    emitter: Emitter,
    _: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn RustInlay>, Error> {
    View::make("video_controls", emitter, Shape::Controls)
}

struct Player {
    this: Weak<Player>,
    emitter: Emitter,
    video: HtmlVideoElement,
    props: RefCell<crate::Player>,
    /// The last one told; none of this source yet.
    status: Cell<Option<PlayerStatus>>,
    /// Its views: the last one made has the element, and the one before gets it back.
    views: RefCell<Vec<Weak<View>>>,
    /// Counts the `time` loops: an older one ends.
    ticks: Cell<u32>,
    _listeners: Vec<Listener>,
}

type Does = fn(&Player);

/// What the element's events do. Extend with a row per event.
const EVENTS: [(&str, Does); 17] = [
    ("loadstart", |player| player.is(PlayerStatus::Loading)),
    ("loadedmetadata", |player| {
        player.emitter.say(
            says::SIZED,
            &VideoSize {
                width: player.video.video_width().into(),
                height: player.video.video_height().into(),
            },
        );
    }),
    ("loadeddata", |player| player.with_view(View::drawn)),
    ("canplay", |player| player.is(PlayerStatus::Ready)),
    ("playing", |player| player.is(PlayerStatus::Ready)),
    ("waiting", |player| player.is(PlayerStatus::Buffering)),
    ("ended", |player| player.is(PlayerStatus::Ended)),
    ("play", Player::turned),
    ("pause", Player::turned),
    ("seeked", Player::tell_time),
    ("error", |player| {
        let error = player.video.error();
        player.fail(&error.map_or_else(|| "Unknown player error".into(), |error| error.message()));
        // Told as a pause of its own, so that the app's `playing` tries again.
        player.video.pause().ok();
    }),
    // It waits for a key without another word. Protected streams want Media Source Extensions and a player on them.
    ("encrypted", |player| {
        player.fail("protected video does not play on the web");
    }),
    ("enterpictureinpicture", |player| {
        player.with_view(|view| view.picture_in_picture(true));
    }),
    ("leavepictureinpicture", |player| {
        player.with_view(|view| view.picture_in_picture(false));
    }),
    ("fullscreenchange", |player| {
        let full = dom::document().and_then(|document| document.fullscreen_element());
        let here = full.is_some_and(|element| element == ***player.video);
        player.with_view(|view| view.full_screen(here));
    }),
    // Safari's on the iPhone.
    ("webkitbeginfullscreen", |player| {
        player.with_view(|view| view.full_screen(true));
    }),
    ("webkitendfullscreen", |player| {
        player.with_view(|view| view.full_screen(false));
    }),
];

impl Player {
    fn listen(this: &Weak<Self>, video: &HtmlVideoElement) -> Vec<Listener> {
        let on = |target: &web_sys::EventTarget, event, does: Does| {
            let this = this.clone();
            Listener::new(target, event, move |_| {
                if let Some(player) = this.upgrade() {
                    does(&player);
                }
            })
        };
        let hidden =
            dom::document().map(|document| on(&document, "visibilitychange", Player::play));
        EVENTS
            .iter()
            .map(|(event, does)| on(video, event, *does))
            .chain(hidden)
            .collect()
    }

    fn is(&self, status: PlayerStatus) {
        if self.status.replace(Some(status)) != Some(status) {
            self.emitter.say(says::STATUS, &status);
        }
    }

    fn fail(&self, why: &str) {
        self.emitter.say(says::FAILED, &SharedString::new(why));
    }

    fn with_view(&self, tell: impl FnOnce(&View)) {
        let view = self.views.borrow().last().and_then(Weak::upgrade);
        if let Some(view) = view {
            tell(&view);
        }
    }

    /// Whether it should be heard now: a page nobody sees plays on only when the app asked for it.
    fn wanted(&self) -> bool {
        let props = self.props.borrow();
        let hidden = dom::document().is_some_and(|document| document.hidden());
        props.playing && (props.background || !hidden)
    }

    /// Brings the element to [`wanted`](Self::wanted).
    fn play(&self) {
        let wanted = self.wanted();
        if wanted != self.video.paused() {
            return;
        }
        if !wanted {
            self.video.pause().ok();
            return;
        }
        let Ok(started) = self.video.play() else {
            return;
        };
        let this = self.this.clone();
        spawn_local(async move {
            let refused = JsFuture::from(started).await.is_err();
            // A page plays no sound before the person has touched it. Another source, or a pause, ends the promise too;
            // the element is as the app wants it then.
            if refused && let Some(player) = this.upgrade() {
                player.turned();
            }
        });
    }

    /// It started or stopped: told when the app did not ask for it (the browser's controls, media keys, its end).
    fn turned(&self) {
        let plays = !self.video.paused();
        if plays == self.wanted() {
            return;
        }
        self.props.borrow_mut().playing = plays;
        self.emitter.say(says::PLAYING, &plays);
    }

    fn tell_time(&self) {
        let at = self.video.current_time();
        let duration = self.video.duration();
        let ranges = self.video.buffered();
        let buffered = (0..ranges.length())
            .filter_map(|range| Some((ranges.start(range).ok()?, ranges.end(range).ok()?)))
            .find(|(start, end)| *start <= at && at <= *end)
            .map_or(0., |(_, end)| end);
        let time = PlayerTime {
            at,
            // Infinite for a live stream, NaN before it is known.
            duration: if duration.is_finite() { duration } else { 0. },
            buffered,
        };
        self.emitter.say(says::TIME, &time);
    }

    fn tick(&self) {
        let turn = self.ticks.get() + 1;
        self.ticks.set(turn);
        let every = self.props.borrow().time_every * 1000.;
        if every <= 0. {
            return;
        }
        let this = self.this.clone();
        spawn_local(async move {
            loop {
                dom::sleep(every).await;
                let Some(player) = this.upgrade().filter(|player| player.ticks.get() == turn)
                else {
                    return;
                };
                if !player.video.paused() {
                    player.tell_time();
                }
            }
        });
    }

    fn load(&self, props: &crate::Player) {
        self.status.set(None);
        if props.source.is_empty() {
            self.video.remove_attribute("src").ok();
        } else {
            self.video.set_src(&props.source);
        }
        self.video.load();
        if !props.headers.is_empty() {
            log::warn!("inlay-video: a browser sends no headers of the app's with a video");
        }
    }

    /// What the browser's media controls show.
    fn name(&self, props: &crate::Player) {
        let Some(session) =
            web_sys::window().map(|page| dom::get(&page.navigator(), "mediaSession"))
        else {
            return;
        };
        let metadata = dom::get(&js_sys::global(), "MediaMetadata").dyn_into::<js_sys::Function>();
        let (false, Ok(metadata)) = (session.is_undefined(), metadata) else {
            return;
        };
        let names = Object::new();
        dom::set(&names, "title", &props.title.as_ref().into());
        dom::set(&names, "artist", &props.artist.as_ref().into());
        if let Ok(named) = js_sys::Reflect::construct(&metadata, &js_sys::Array::of1(&names)) {
            dom::set(&session, "metadata", &named);
        }
    }
}

impl RustInlay for Player {
    fn view(&self) -> Option<NonNull<c_void>> {
        None
    }

    fn apply(&self, mask: u64, from: &mut Reader, _: &Peers) {
        if take_props!(
            from,
            mask,
            self.props.borrow_mut(),
            [
                source, playing, muted, volume, rate, looped, background, headers, drm, title,
                artist, time_every,
            ]
        )
        .is_none()
        {
            log::error!("inlay-video: player's props do not decode");
            return;
        }
        let props = self.props.borrow().clone();
        if mask & SOURCE != 0 {
            self.load(&props);
        } else if mask & PLAYING != 0 && props.playing && self.video.error().is_some() {
            // Failed: again, from where it stood. One that ended starts over by itself.
            let at = self.video.current_time();
            self.load(&props);
            self.video.set_current_time(at);
        }
        self.video.set_muted(props.muted);
        // Each throws at a number it can't take (NaN, a rate past the browser's), which web-sys doesn't catch.
        let numbers = [
            ("volume", props.volume.clamp(0., 1.)),
            // A load goes back to the default one.
            ("defaultPlaybackRate", props.rate),
            ("playbackRate", props.rate),
        ];
        for (name, number) in numbers {
            dom::set(&self.video, name, &number.into());
        }
        self.video.set_loop(props.looped);
        if mask & NAMES != 0 && !(props.title.is_empty() && props.artist.is_empty()) {
            self.name(&props);
        }
        if mask & TIME_EVERY != 0 {
            self.tick();
        }
        self.play();
    }

    fn command(&self, index: u16, from: &mut Reader, _: &Peers) {
        // `seek`, the only one.
        match (index, f64::take(from)) {
            // As in `apply`: it throws.
            (0, Some(at)) => dom::set(&self.video, "currentTime", &at.into()),
            _ => log::error!("inlay-video: player's command {index} does not decode"),
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.video.pause().ok();
        // Ends the download and frees the decoder, which a browser keeps for a removed element.
        self.video.remove_attribute("src").ok();
        self.video.load();
        self.video.remove();
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    /// `video`: under the app's own controls.
    Picture,
    /// `video_controls`: with the browser's.
    Controls,
}

struct View {
    this: Weak<View>,
    emitter: Emitter,
    shape: Shape,
    /// The box; the player's element is its one child while this view has it.
    place: HtmlElement,
    props: RefCell<Props>,
    player: RefCell<Option<Rc<Player>>>,
}

/// `video`'s props, in the spec's order; `video_controls`' are the first two.
#[derive(Default)]
struct Props {
    player: Id,
    fit: VideoFit,
    auto_picture_in_picture: bool,
}

impl View {
    fn make(
        kind: &'static str,
        emitter: Emitter,
        shape: Shape,
    ) -> Result<Rc<dyn RustInlay>, Error> {
        let place = dom::element(kind, "div", &[("style", dom::FILL)])?;
        Ok(Rc::new_cyclic(|this| Self {
            this: this.clone(),
            emitter,
            shape,
            place,
            props: RefCell::default(),
            player: RefCell::default(),
        }))
    }

    fn take(&self, player: Option<Rc<Player>>) {
        if let Some(player) = &player {
            player.views.borrow_mut().push(self.this.clone());
        }
        self.player.replace(player);
        self.show();
    }

    /// The player's element comes here, and its first frame is told.
    fn show(&self) {
        let player = self.player.borrow().clone();
        let Some(player) = player else { return };
        dom::adopt(&self.place, &player.video);
        player.video.set_controls(self.shape == Shape::Controls);
        self.dress(&player);
        // Safari pauses a video that moves.
        player.play();
        if player.video.ready_state() >= HAVE_CURRENT_DATA {
            self.drawn();
        }
    }

    fn dress(&self, player: &Player) {
        let props = self.props.borrow();
        let fit = match props.fit {
            VideoFit::Contain => "contain",
            VideoFit::Cover => "cover",
            VideoFit::Fill => "fill",
        };
        player.video.style().set_property("object-fit", fit).ok();
        // Safari's; other browsers have nothing that starts it without the person.
        let auto = props.auto_picture_in_picture;
        dom::set(&player.video, "autoPictureInPicture", &auto.into());
    }

    fn leave(&self) {
        let Some(player) = self.player.take() else {
            return;
        };
        let had = player
            .views
            .borrow()
            .last()
            .is_some_and(|last| last.ptr_eq(&self.this));
        player
            .views
            .borrow_mut()
            .retain(|view| !view.ptr_eq(&self.this));
        if !had {
            return;
        }
        let before = player.views.borrow().last().and_then(Weak::upgrade);
        match before {
            Some(view) => view.show(),
            None => drop(dom::park(&player.video)),
        }
    }

    fn drawn(&self) {
        self.emitter.emit(event::DRAWN, Vec::new());
    }

    /// `video`'s one event.
    fn picture_in_picture(&self, on: bool) {
        if self.shape == Shape::Picture {
            self.emitter.say(0, &on);
        }
    }

    /// `video_controls`' one event.
    fn full_screen(&self, on: bool) {
        if self.shape == Shape::Controls {
            self.emitter.say(0, &on);
        }
    }
}

impl RustInlay for View {
    fn view(&self) -> Option<NonNull<c_void>> {
        dom::pointer(&self.place)
    }

    fn apply(&self, mask: u64, from: &mut Reader, peers: &Peers) {
        let mask = match self.shape {
            Shape::Picture => mask,
            // Every bit is set at first, those past the last prop too.
            Shape::Controls => mask & 0b11,
        };
        if take_props!(
            from,
            mask,
            self.props.borrow_mut(),
            [player, fit, auto_picture_in_picture]
        )
        .is_none()
        {
            log::error!("inlay-video: a view's props do not decode");
            return;
        }
        if mask & 1 != 0 {
            self.leave();
            self.take(peers.get(self.props.borrow().player));
        } else if let Some(player) = &*self.player.borrow() {
            self.dress(player);
        }
    }

    /// Out of sight is back in the pool: the player goes to its other view, or with its last handle. The next inlay
    /// sends its own.
    fn sight(&self, sight: Sight) {
        if sight == Sight::Far {
            View::leave(self);
        }
    }

    fn leave(&self) {
        View::leave(self);
    }

    fn command(&self, index: u16, _: &mut Reader, _: &Peers) {
        let Some(player) = self.player.borrow().clone() else {
            return;
        };
        let asked = match index {
            0 => dom::call(&player.video, "requestPictureInPicture", &[]),
            _ => dom::document().map_or(Ok(JsValue::UNDEFINED), |document| {
                dom::call(&document, "exitPictureInPicture", &[])
            }),
        };
        spawn_local(async move {
            let done = match asked.map(JsValue::dyn_into::<Promise>) {
                Ok(Ok(promise)) => JsFuture::from(promise).await.map(drop),
                Ok(Err(_)) => Ok(()),
                Err(error) => Err(error),
            };
            // It must follow the person's click, and `exit` fails with none open.
            if let Err(error) = done {
                log::warn!("inlay-video: picture in picture: {}", dom::message(&error));
            }
        });
    }
}

impl Drop for View {
    fn drop(&mut self) {
        self.leave();
    }
}
