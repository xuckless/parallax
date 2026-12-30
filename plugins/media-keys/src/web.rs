//! The web: `navigator.mediaSession`, reached by name so that a browser without a part of it is not an exception.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use js_sys::{Array, Date, Function, Object, Reflect};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

use crate::{Error, MediaControlsConfig, MediaKey, NowPlaying, Playback};

/// Reads the key out of an action's details.
type ReadKey = fn(&JsValue) -> Option<MediaKey>;

/// The browser's action names, and the key each one is. A browser refuses the names it does not know.
const ACTIONS: [(&str, ReadKey); 8] = [
    ("play", |_| Some(MediaKey::Play)),
    ("pause", |_| Some(MediaKey::Pause)),
    ("stop", |_| Some(MediaKey::Stop)),
    ("nexttrack", |_| Some(MediaKey::Next)),
    ("previoustrack", |_| Some(MediaKey::Previous)),
    ("seekforward", |_| Some(MediaKey::SeekForward)),
    ("seekbackward", |_| Some(MediaKey::SeekBackward)),
    ("seekto", |details| {
        let seconds = Reflect::get(details, &"seekTime".into()).ok()?.as_f64()?;
        Duration::try_from_secs_f64(seconds)
            .ok()
            .map(MediaKey::SeekTo)
    }),
];

thread_local! {
    // A page has one media session, so the newest controls own it and older ones must leave it alone.
    static OWNER: Cell<u32> = const { Cell::new(0) };
}

pub(crate) struct Backend {
    session: JsValue,
    owner: u32,
    duration: Cell<Option<Duration>>,
    /// The last playback said, and when (`Date.now()`): a new duration needs the position again.
    playback: Cell<(Playback, f64)>,
    _handlers: Vec<Closure<dyn FnMut(JsValue)>>,
}

fn failed(error: JsValue) -> Error {
    Error::Failed(format!("{error:?}"))
}

fn method(target: &JsValue, name: &str) -> Option<Function> {
    Reflect::get(target, &name.into()).ok()?.dyn_into().ok()
}

fn set(target: &JsValue, name: &str, value: &JsValue) -> Result<(), Error> {
    Reflect::set(target, &name.into(), value)
        .map(drop)
        .map_err(failed)
}

impl Backend {
    pub(crate) fn new(
        _config: &MediaControlsConfig,
        _hwnd: Option<isize>,
        on_key: impl Fn(MediaKey) + Send + 'static,
    ) -> Result<Self, Error> {
        let session = Reflect::get(&js_sys::global(), &"navigator".into())
            .and_then(|navigator| Reflect::get(&navigator, &"mediaSession".into()))
            .ok()
            .filter(|session| session.is_object())
            .ok_or(Error::NotAvailable)?;
        let set_handler = method(&session, "setActionHandler").ok_or(Error::NotAvailable)?;
        let owner = OWNER.get().wrapping_add(1);
        OWNER.set(owner);
        let on_key = Rc::new(on_key);
        let handlers = ACTIONS
            .iter()
            .map(|&(action, key)| {
                let on_key = on_key.clone();
                let handler = Closure::<dyn FnMut(JsValue)>::new(move |details: JsValue| {
                    if let Some(key) = key(&details) {
                        on_key(key);
                    }
                });
                // An action the browser does not know throws: it then never presses it.
                set_handler
                    .call2(&session, &action.into(), handler.as_ref())
                    .ok();
                handler
            })
            .collect();
        Ok(Self {
            session,
            owner,
            duration: Cell::new(None),
            playback: Cell::new((Playback::Stopped, 0.)),
            _handlers: handlers,
        })
    }

    fn owned(&self) -> Result<(), Error> {
        if OWNER.get() == self.owner {
            Ok(())
        } else {
            Err(Error::Failed("newer media controls took over".into()))
        }
    }

    pub(crate) fn set_now_playing(&self, now: &NowPlaying) -> Result<(), Error> {
        self.owned()?;
        let init = Object::new();
        set(&init, "title", &now.title.as_str().into())?;
        set(&init, "artist", &now.artist.as_str().into())?;
        if let Some(album) = &now.album {
            set(&init, "album", &album.as_str().into())?;
        }
        if let Some(cover) = &now.cover_url {
            let image = Object::new();
            set(&image, "src", &cover.as_str().into())?;
            set(&init, "artwork", &Array::of1(&image))?;
        }
        let constructor = method(&js_sys::global(), "MediaMetadata").ok_or(Error::NotAvailable)?;
        let metadata = Reflect::construct(&constructor, &Array::of1(&init)).map_err(failed)?;
        set(&self.session, "metadata", &metadata)?;
        self.duration.set(now.duration);
        self.set_position()
    }

    pub(crate) fn set_playback(&self, playback: Playback) -> Result<(), Error> {
        self.owned()?;
        let state = match playback {
            Playback::Stopped => "none",
            Playback::Paused { .. } => "paused",
            Playback::Playing { .. } => "playing",
        };
        set(&self.session, "playbackState", &state.into())?;
        self.playback.set((playback, Date::now()));
        self.set_position()
    }

    /// The seek bar: shown when both the duration and the position are known, cleared otherwise.
    fn set_position(&self) -> Result<(), Error> {
        let Some(set_position) = method(&self.session, "setPositionState") else {
            return Ok(());
        };
        let (playback, at) = self.playback.get();
        let position = match playback {
            Playback::Stopped => None,
            Playback::Paused { position } => position.map(|p| p.as_secs_f64()),
            Playback::Playing { position } => {
                position.map(|p| p.as_secs_f64() + (Date::now() - at).max(0.) / 1000.)
            }
        };
        let called = match (self.duration.get(), position) {
            (Some(duration), Some(position)) => {
                let duration = duration.as_secs_f64();
                let state = Object::new();
                set(&state, "duration", &duration.into())?;
                set(&state, "position", &position.min(duration).into())?;
                set(&state, "playbackRate", &1.0.into())?;
                set_position.call1(&self.session, &state)
            }
            _ => set_position.call0(&self.session),
        };
        called.map(drop).map_err(failed)
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        if self.owned().is_err() {
            return;
        }
        // Nothing to tell if the browser refuses: the page's session goes with the page.
        if let Some(set_handler) = method(&self.session, "setActionHandler") {
            for (action, _) in ACTIONS {
                set_handler
                    .call2(&self.session, &action.into(), &JsValue::NULL)
                    .ok();
            }
        }
        self.set_playback(Playback::Stopped).ok();
        set(&self.session, "metadata", &JsValue::NULL).ok();
    }
}
