//! The web: an `<audio>` element that is in no page for a long sound, one shared Web Audio context for short ones.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use js_sys::{Array, Uint8Array};
use parallax::gpui::{App, Global, Task};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AudioBuffer, AudioContext, AudioContextState, Blob, DomException, HtmlAudioElement, Url,
};

use crate::types::Events;
use crate::{AudioSource, Error, PlayerEvent, PlayerOptions, PlayerState};

/// What can change the state or the length. Extend with the element's event's name.
const EVENTS: [&str; 11] = [
    "loadedmetadata",
    "durationchange",
    "canplay",
    "play",
    "playing",
    "waiting",
    "pause",
    "seeked",
    "ended",
    "emptied",
    "error",
];

/// What counts as the person's press, for a browser that plays nothing before one.
const PRESSES: [&str; 3] = ["pointerdown", "keydown", "touchend"];

/// `readyState`s.
const HAVE_METADATA: u16 = 1;
const HAVE_FUTURE_DATA: u16 = 3;

fn os(error: JsValue) -> Error {
    Error::Os(format!("{error:?}"))
}

/// The state is the element's own; nothing keeps a second copy.
fn state_of(element: &HtmlAudioElement) -> PlayerState {
    if element.error().is_some() {
        PlayerState::Failed
    } else if element.ended() {
        PlayerState::Ended
    } else if element.ready_state() < HAVE_METADATA {
        PlayerState::Loading
    } else if !element.paused() {
        match element.ready_state() < HAVE_FUTURE_DATA {
            true => PlayerState::Buffering,
            false => PlayerState::Playing,
        }
    } else if element.current_time() == 0. {
        PlayerState::Ready
    } else {
        PlayerState::Paused
    }
}

/// Finite and above zero: NaN before it is known, infinite for a live stream.
fn length_of(element: &HtmlAudioElement) -> Option<Duration> {
    let seconds = element.duration();
    (seconds > 0.)
        .then(|| Duration::try_from_secs_f64(seconds).ok())
        .flatten()
}

/// The browser's `MediaError.code`. It answers 4 for an address that is not there, too.
fn failure(element: &HtmlAudioElement) -> Option<Error> {
    let error = element.error()?;
    Some(match error.code() {
        2 => Error::Network(error.message()),
        3 | 4 => Error::UnknownFormat,
        _ => Error::Os(error.message()),
    })
}

pub(crate) struct Player {
    element: HtmlAudioElement,
    events: Events,
    listener: Closure<dyn FnMut(web_sys::Event)>,
    /// The object URL of a sound given as bytes, revoked on drop.
    object_url: Option<String>,
}

impl Player {
    /// A browser plays on in the background and mixes by its own rules, so the options change nothing here.
    pub(crate) fn open(
        source: AudioSource,
        _: PlayerOptions,
        events: Events,
        _: &mut App,
    ) -> Task<Result<Self, Error>> {
        Task::ready(Self::make(source, events))
    }

    fn make(source: AudioSource, events: Events) -> Result<Self, Error> {
        let (url, object_url) = match source {
            AudioSource::Url(url) => (url, None),
            AudioSource::Bytes(bytes) => {
                let parts = Array::of1(&Uint8Array::from(&bytes[..]));
                let blob = Blob::new_with_u8_array_sequence(&parts).map_err(os)?;
                let url = Url::create_object_url_with_blob(&blob).map_err(os)?;
                (url.clone(), Some(url))
            }
            // A page has no file system to read a path from.
            AudioSource::File(_) => return Err(Error::NotAvailable),
        };
        let element = HtmlAudioElement::new().map_err(os)?;
        let listener = Closure::<dyn FnMut(web_sys::Event)>::new({
            let (element, events) = (element.clone(), events.clone());
            let (mut state, mut length) = (PlayerState::Loading, None);
            move |event: web_sys::Event| {
                let send = |event| {
                    events.unbounded_send(event).ok();
                };
                if let Some(now) = length_of(&element).filter(|now| length != Some(*now)) {
                    length = Some(now);
                    send(PlayerEvent::DurationKnown(now));
                }
                let now = state_of(&element);
                if now != state {
                    state = now;
                    send(PlayerEvent::StateChanged(now));
                }
                if event.type_() == "error"
                    && let Some(error) = failure(&element)
                {
                    send(PlayerEvent::Failed(error));
                }
            }
        });
        // Made before the listeners, so that a failure still frees what is here.
        let player = Player {
            element,
            events,
            listener,
            object_url,
        };
        for event in EVENTS {
            player
                .element
                .add_event_listener_with_callback(event, player.listener.as_ref().unchecked_ref())
                .map_err(os)?;
        }
        player.element.set_preload("auto");
        player.element.set_src(&url);
        Ok(player)
    }

    /// A refusal comes later than this returns: as `Failed(NeedsPress)`.
    pub(crate) fn play(&self) -> Result<(), Error> {
        // After an error, again.
        if self.element.error().is_some() {
            self.element.load();
        }
        let started = self.element.play().map_err(os)?;
        let events = self.events.clone();
        spawn_local(async move {
            // A pause or another load ends the promise too, and a source that fails says so as an event.
            if let Err(refused) = JsFuture::from(started).await
                && refused
                    .dyn_ref::<DomException>()
                    .is_some_and(|refused| refused.name() == "NotAllowedError")
            {
                events
                    .unbounded_send(PlayerEvent::Failed(Error::NeedsPress))
                    .ok();
            }
        });
        Ok(())
    }

    pub(crate) fn pause(&self) -> Result<(), Error> {
        self.element.pause().map_err(os)
    }

    pub(crate) fn stop(&self) -> Result<(), Error> {
        self.pause()?;
        self.element.set_current_time(0.);
        Ok(())
    }

    pub(crate) fn seek(&self, to: Duration) -> Result<(), Error> {
        self.element.set_current_time(to.as_secs_f64());
        Ok(())
    }

    // The two setters below throw at a number out of range, which web-sys does not catch: hence the bounds, `max` first
    // so that NaN becomes one.
    pub(crate) fn set_volume(&self, volume: f32) -> Result<(), Error> {
        self.element.set_volume(volume.max(0.).min(1.).into());
        Ok(())
    }

    /// The browser keeps the pitch (`preservesPitch` is true unless told).
    pub(crate) fn set_speed(&self, speed: f32) -> Result<(), Error> {
        let speed = speed.max(0.1).min(8.).into();
        // A load goes back to the default one.
        self.element.set_default_playback_rate(speed);
        self.element.set_playback_rate(speed);
        Ok(())
    }

    pub(crate) fn set_looping(&self, looping: bool) -> Result<(), Error> {
        self.element.set_loop(looping);
        Ok(())
    }

    pub(crate) fn position(&self) -> Duration {
        Duration::try_from_secs_f64(self.element.current_time()).unwrap_or_default()
    }

    pub(crate) fn duration(&self) -> Option<Duration> {
        length_of(&self.element)
    }

    pub(crate) fn state(&self) -> PlayerState {
        state_of(&self.element)
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        for event in EVENTS {
            self.element
                .remove_event_listener_with_callback(event, self.listener.as_ref().unchecked_ref())
                .ok();
        }
        self.element.pause().ok();
        // Ends the download and frees the decoder.
        self.element.remove_attribute("src").ok();
        self.element.load();
        if let Some(url) = &self.object_url {
            Url::revoke_object_url(url).ok();
        }
    }
}

/// The page's one Web Audio context (a browser allows only a few), made at the first load and woken at each press.
struct SharedAudio {
    context: AudioContext,
    /// Whether the person has pressed since it was made: before that, a sleeping context may not wake.
    pressed: Rc<Cell<bool>>,
    wake: Closure<dyn FnMut()>,
}

impl Global for SharedAudio {}

impl SharedAudio {
    fn new() -> Result<Self, Error> {
        let window = web_sys::window().ok_or(Error::NoOutput)?;
        let context = AudioContext::new().map_err(|_| Error::NoOutput)?;
        let pressed = Rc::new(Cell::new(false));
        let wake = Closure::<dyn FnMut()>::new({
            let (context, pressed) = (context.clone(), pressed.clone());
            move || {
                pressed.set(true);
                if context.state() != AudioContextState::Running {
                    // Its promise says nothing the next play would not.
                    let _ = context.resume();
                }
            }
        });
        for press in PRESSES {
            // Capturing: before the app hears the press and plays.
            window
                .add_event_listener_with_callback_and_bool(
                    press,
                    wake.as_ref().unchecked_ref(),
                    true,
                )
                .map_err(os)?;
        }
        Ok(SharedAudio {
            context,
            pressed,
            wake,
        })
    }
}

impl Drop for SharedAudio {
    fn drop(&mut self) {
        let Some(window) = web_sys::window() else {
            return;
        };
        for press in PRESSES {
            window
                .remove_event_listener_with_callback_and_bool(
                    press,
                    self.wake.as_ref().unchecked_ref(),
                    true,
                )
                .ok();
        }
    }
}

#[derive(Clone)]
pub(crate) struct Short {
    context: AudioContext,
    pressed: Rc<Cell<bool>>,
    buffer: AudioBuffer,
}

impl Short {
    pub(crate) fn load(bytes: Arc<[u8]>, cx: &mut App) -> Task<Result<Self, Error>> {
        if !cx.has_global::<SharedAudio>() {
            match SharedAudio::new() {
                Ok(audio) => cx.set_global(audio),
                Err(error) => return Task::ready(Err(error)),
            }
        }
        let audio = cx.global::<SharedAudio>();
        let (context, pressed) = (audio.context.clone(), audio.pressed.clone());
        cx.spawn(async move |_| {
            // A copy of its own: decoding takes the buffer away.
            let data = Uint8Array::from(&bytes[..]).buffer();
            let decoding = context.decode_audio_data(&data).map_err(os)?;
            let buffer = JsFuture::from(decoding)
                .await
                .map_err(|_| Error::UnknownFormat)?
                .dyn_into::<AudioBuffer>()
                .map_err(os)?;
            Ok(Short {
                context,
                pressed,
                buffer,
            })
        })
    }

    pub(crate) fn play(&self, volume: f32) -> Result<(), Error> {
        if self.context.state() != AudioContextState::Running {
            // A sound started now would wait, and every one like it would sound at once on the first press.
            if !self.pressed.get() {
                return Err(Error::NeedsPress);
            }
            let _ = self.context.resume().map_err(os)?;
        }
        let source = self.context.create_buffer_source().map_err(os)?;
        source.set_buffer(Some(&self.buffer));
        let gain = self.context.create_gain().map_err(os)?;
        gain.gain().set_value(volume.max(0.).min(1.));
        source.connect_with_audio_node(&gain).map_err(os)?;
        gain.connect_with_audio_node(&self.context.destination())
            .map_err(os)?;
        source.start().map_err(os)
    }
}
