//! Sound in a Parallax app. [`ShortSound`] is a click or an alert, kept in memory and played over itself and other sound. [`AudioPlayer`] is one long sound, a file or a stream. Per target: README.md.

#[cfg(not(any(
    target_os = "windows",
    target_os = "linux",
    target_vendor = "apple",
    target_os = "android",
    target_family = "wasm"
)))]
compile_error!(
    "parallax-audio-playback plays on Windows, Linux, macOS, iOS, Android and the web only"
);

mod error;
#[cfg(any(target_vendor = "apple", target_family = "wasm"))]
mod sniff;
mod types;

/// What Windows and Linux share: a player's thread and the short sounds' output thread.
#[cfg(any(windows, target_os = "linux"))]
mod desktop;

#[cfg_attr(target_os = "windows", path = "windows.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(target_vendor = "apple", path = "apple.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(target_family = "wasm", path = "web.rs")]
mod backend;

use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use futures_channel::mpsc::unbounded;
use futures_util::StreamExt;
use parallax::gpui::{App, Task};

pub use error::Error;
pub(crate) use types::Events;
pub use types::{AudioSource, PlayerEvent, PlayerOptions, PlayerState};

/// The slowest and fastest a player goes.
const SPEEDS: (f32, f32) = (0.25, 4.0);

/// A short sound, kept in memory and played with little delay: button clicks, alerts. Plays over itself and over other
/// sound; on a phone its silent mode silences it. Use it on the main thread.
#[derive(Clone)]
pub struct ShortSound {
    backend: backend::Short,
    /// Not `Send`: the phones' players belong to the main thread.
    _main: PhantomData<Rc<()>>,
}

impl ShortSound {
    /// Takes the bytes of a WAV, OGG Vorbis or MP3 file. [`Error::NoOutput`] when nothing can play them.
    pub fn load(bytes: Arc<[u8]>, cx: &mut App) -> Task<Result<Self, Error>> {
        let loading = backend::Short::load(bytes, cx);
        cx.spawn(async move |_| {
            Ok(Self {
                backend: loading.await?,
                _main: PhantomData,
            })
        })
    }

    /// Plays it now, from the start, beside whatever plays. It never waits for the sound output: one that went away is
    /// [`Error::NoOutput`] at the play after, and the one after that tries again.
    pub fn play(&self) -> Result<(), Error> {
        self.play_at_volume(1.0)
    }

    /// As [`play`](Self::play), at `volume` from 0.0 to 1.0.
    pub fn play_at_volume(&self, volume: f32) -> Result<(), Error> {
        self.backend.play(unit(volume))
    }
}

/// One long sound: a file or a stream. Dropping it stops it. Use it on the main thread.
pub struct AudioPlayer {
    backend: backend::Player,
    _pump: Task<()>,
    /// Gone with the player, so that no event reaches the app after it, even one already queued.
    _alive: Rc<()>,
}

impl AudioPlayer {
    /// Opens `source`. It answers as soon as the player exists, in [`PlayerState::Loading`]; `on_event` then hears, on
    /// the main thread, that it is ready or why it failed.
    pub fn open(
        source: AudioSource,
        options: PlayerOptions,
        mut on_event: impl FnMut(PlayerEvent, &mut App) + 'static,
        cx: &mut App,
    ) -> Task<Result<Self, Error>> {
        let (events, mut receiver) = unbounded();
        let opening = backend::Player::open(source, options, events, cx);
        cx.spawn(async move |cx| {
            let backend = opening.await?;
            let alive = Rc::new(());
            let watched = Rc::downgrade(&alive);
            let pump = cx.update(|cx| {
                cx.spawn(async move |cx| {
                    while let Some(event) = receiver.next().await {
                        if watched.upgrade().is_none() {
                            break;
                        }
                        cx.update(|cx| on_event(event, cx));
                    }
                })
            });
            Ok(Self {
                backend,
                _pump: pump,
                _alive: alive,
            })
        })
    }

    /// Plays, from where it is; from the start after the end. A player that failed stays failed: open another.
    pub fn play(&self) -> Result<(), Error> {
        if self.state() == PlayerState::Failed {
            return Err(Error::Os("the sound failed: open it again".into()));
        }
        self.backend.play()
    }

    /// Pauses.
    pub fn pause(&self) -> Result<(), Error> {
        self.backend.pause()
    }

    /// Stops and goes back to the start.
    pub fn stop(&self) -> Result<(), Error> {
        self.backend.stop()
    }

    /// Goes to `to`. A live stream cannot.
    pub fn seek(&self, to: Duration) -> Result<(), Error> {
        self.backend.seek(to)
    }

    /// The volume, from 0.0 to 1.0.
    pub fn set_volume(&self, volume: f32) -> Result<(), Error> {
        self.backend.set_volume(unit(volume))
    }

    /// The speed, 1.0 as recorded; kept between 0.25 and 4.0.
    pub fn set_speed(&self, speed: f32) -> Result<(), Error> {
        if !speed.is_finite() || speed <= 0.0 {
            return Err(Error::Os("the speed must be above 0".into()));
        }
        self.backend.set_speed(speed.clamp(SPEEDS.0, SPEEDS.1))
    }

    /// Whether it starts again at its end.
    pub fn set_looping(&self, looping: bool) -> Result<(), Error> {
        self.backend.set_looping(looping)
    }

    /// How far in it is. Cheap enough for every frame.
    pub fn position(&self) -> Duration {
        self.backend.position()
    }

    /// How long it is, once known; never for a live stream.
    pub fn duration(&self) -> Option<Duration> {
        self.backend.duration()
    }

    /// Where it is.
    pub fn state(&self) -> PlayerState {
        self.backend.state()
    }
}

/// A volume in 0.0 to 1.0; what is not a number is silence.
fn unit(volume: f32) -> f32 {
    if volume.is_nan() {
        0.0
    } else {
        volume.clamp(0.0, 1.0)
    }
}
