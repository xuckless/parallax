//! The microphone: sound as it comes ([`SampleStream`]) or a recording into a WAV file ([`Recording`]). cpal reads it on
//! Android, iPhone, Mac and Windows, the system's GStreamer on Linux, getUserMedia on the web. Per target: README.md.

mod convert;
mod error;
mod record;
mod types;

#[cfg_attr(target_vendor = "apple", path = "apple.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(target_family = "wasm", path = "web.rs")]
#[cfg_attr(
    not(any(target_vendor = "apple", target_os = "android", target_family = "wasm")),
    path = "desktop.rs"
)]
mod backend;

/// The sound's thread on every native target; the web has its own in `web.rs`.
#[cfg(not(target_family = "wasm"))]
mod native;

/// What reads the microphone there.
#[cfg(not(target_family = "wasm"))]
#[cfg_attr(target_os = "linux", path = "gstreamer.rs")]
#[cfg_attr(not(target_os = "linux"), path = "cpal.rs")]
mod device;

#[cfg(target_family = "wasm")]
use backend as capture;
#[cfg(not(target_family = "wasm"))]
use native as capture;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use parallax::gpui::{App, Task};
use parallax_permissions::PermissionAnswer;

pub use error::Error;
pub use types::{RecordedSound, RecordingOptions, Samples};

/// What the sound thread and the app share. Nothing here makes the sound thread wait.
#[derive(Default)]
struct State {
    paused: AtomicBool,
    /// The microphone did start.
    started: AtomicBool,
    /// Frames handed to the recording.
    frames: AtomicU64,
    /// The last block's peak, as an `f32`'s bits.
    level: AtomicU32,
    /// The file's writer fell behind.
    #[cfg(not(target_family = "wasm"))]
    lost: AtomicBool,
    /// The first thing that ended the sound.
    failed: OnceLock<Error>,
}

impl State {
    fn fail(&self, error: Error) {
        // The first failure is the one told.
        let _ = self.failed.set(error);
    }

    fn check(&self) -> Result<(), Error> {
        self.failed.get().map_or(Ok(()), |error| Err(error.clone()))
    }

    fn set_paused(&self, paused: bool) -> Result<(), Error> {
        self.check()?;
        self.paused.store(paused, Ordering::Relaxed);
        Ok(())
    }
}

/// What the person has said to the microphone for this app, without asking.
pub fn microphone_permission(cx: &mut App) -> Task<Result<PermissionAnswer, Error>> {
    backend::permission(false, cx)
}

/// Asks the person to allow the microphone. After a refusal the OS will not repeat, [`PermissionAnswer::Blocked`] says to
/// send the person to `parallax_permissions::open_settings`. Windows and Linux have no question: the answer is what the OS
/// says now. In a browser, call it from a click.
pub fn request_microphone_permission(cx: &mut App) -> Task<Result<PermissionAnswer, Error>> {
    backend::permission(true, cx)
}

/// [`Error::NotAllowed`] unless the app may use the microphone now.
fn allowed(cx: &mut App) -> Task<Result<(), Error>> {
    let answer = microphone_permission(cx);
    cx.spawn(async move |_| {
        let answer = answer.await?;
        match answer.may_use() {
            true => Ok(()),
            false => Err(Error::NotAllowed(answer)),
        }
    })
}

/// Sound as it comes. Dropping it stops the microphone.
pub struct SampleStream {
    state: Arc<State>,
    _capture: capture::Stream,
}

impl SampleStream {
    /// Starts the microphone. `on_samples` runs on the sound thread (on the web, the main thread): it must be quick, and
    /// should not allocate, lock or touch files. Ask for the permission first: [`Error::NotAllowed`] otherwise.
    pub fn start(
        options: RecordingOptions,
        mut on_samples: impl FnMut(Samples<'_>) + Send + 'static,
        cx: &mut App,
    ) -> Task<Result<Self, Error>> {
        let state = Arc::new(State::default());
        let gate = allowed(cx);
        let open = capture::open(
            options,
            state.clone(),
            gate,
            move |format| {
                let sink: convert::Sink = Box::new(move |samples| {
                    on_samples(Samples {
                        samples,
                        sample_rate: format.sample_rate,
                        channels: format.channels,
                    })
                });
                Ok((sink, ()))
            },
            cx,
        );
        cx.spawn(async move |_| {
            let (stream, ()) = open.await?;
            Ok(Self {
                state,
                _capture: stream,
            })
        })
    }

    /// Stops calling `on_samples` until [`SampleStream::resume`]. The microphone stays open. An error is what ended the
    /// sound, such as [`Error::NoMicrophone`] after it was unplugged.
    pub fn pause(&self) -> Result<(), Error> {
        self.state.set_paused(true)
    }

    /// Calls `on_samples` again. Errors as [`SampleStream::pause`].
    pub fn resume(&self) -> Result<(), Error> {
        self.state.set_paused(false)
    }
}

/// A recording into a WAV file (16 bit). On the web, into memory. Dropping it stops the microphone and keeps the file.
pub struct Recording {
    state: Arc<State>,
    capture: capture::Stream,
    output: record::Output,
    sample_rate: u32,
    to: PathBuf,
}

impl Recording {
    /// Starts recording into `to`, replacing a file there; the web ignores `to`. Ask for the permission first:
    /// [`Error::NotAllowed`] otherwise, and no file.
    pub fn start(
        to: PathBuf,
        options: RecordingOptions,
        cx: &mut App,
    ) -> Task<Result<Self, Error>> {
        let state = Arc::new(State::default());
        let gate = allowed(cx);
        let (shared, path) = (state.clone(), to.clone());
        let open = capture::open(
            options,
            state.clone(),
            gate,
            move |format| {
                let (sink, output) = record::writer(&path, format, shared)?;
                Ok((sink, (output, format.sample_rate)))
            },
            cx,
        );
        cx.spawn(async move |_| {
            let (capture, (output, sample_rate)) = open.await?;
            Ok(Self {
                state,
                capture,
                output,
                sample_rate,
                to,
            })
        })
    }

    /// Leaves out what follows until [`Recording::resume`]; the file has no gap. The microphone stays open. An error is
    /// what ended the recording; [`Recording::finish`] still completes the file.
    pub fn pause(&self) -> Result<(), Error> {
        self.state.set_paused(true)
    }

    /// Records again. Errors as [`Recording::pause`].
    pub fn resume(&self) -> Result<(), Error> {
        self.state.set_paused(false)
    }

    /// How much sound is recorded, pauses left out.
    pub fn duration(&self) -> Duration {
        duration(&self.state, self.sample_rate)
    }

    /// The last moment's peak, 0.0 to 1.0, for a meter. 0.0 while paused or ended.
    pub fn level(&self) -> f32 {
        match self.state.paused.load(Ordering::Relaxed) || self.state.failed.get().is_some() {
            true => 0.0,
            false => f32::from_bits(self.state.level.load(Ordering::Relaxed)),
        }
    }

    /// Stops the microphone and completes the file. If something ended the recording early (unplugged, disk full,
    /// [`Error::TooLong`]) the answer is still what was recorded until then, and [`RecordedSound::ended_early`] says why.
    pub fn finish(self, cx: &mut App) -> Task<Result<RecordedSound, Error>> {
        let Self {
            state,
            capture,
            output,
            sample_rate,
            to,
        } = self;
        drop(capture);
        cx.spawn(async move |_| {
            let bytes = record::complete(output).await?;
            Ok(RecordedSound {
                duration: duration(&state, sample_rate),
                path: bytes.is_none().then_some(to),
                bytes,
                ended_early: state.failed.get().cloned(),
            })
        })
    }
}

fn duration(state: &State, sample_rate: u32) -> Duration {
    Duration::from_secs_f64(state.frames.load(Ordering::Relaxed) as f64 / f64::from(sample_rate))
}
