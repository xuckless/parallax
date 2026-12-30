//! iPhone and Mac: the Swift file in `apple/`, C functions linked by cargo-parallax. A sound is a number on both sides.

use std::ffi::{CStr, CString, c_char, c_void};
use std::io::Write as _;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_channel::oneshot;
use parallax::gpui::{App, Task};

use crate::types::Events;
use crate::{AudioSource, Error, PlayerEvent, PlayerOptions, PlayerState};

/// `(context, kind, value, text)`, on the main thread.
type Event = unsafe extern "C" fn(*mut c_void, i32, f64, *const c_char);

unsafe extern "C" {
    fn parallax_audio_open(
        id: u64,
        location: *const c_char,
        is_file: bool,
        background: bool,
        mix: bool,
        context: *mut c_void,
        event: Event,
    );
    fn parallax_audio_command(id: u64, command: i32, value: f64) -> i64;
    fn parallax_audio_read(id: u64, reading: i32) -> f64;
    fn parallax_audio_close(id: u64);
    fn parallax_audio_sound_load(id: u64, bytes: *const u8, count: usize) -> i64;
    fn parallax_audio_sound_play(id: u64, volume: f64) -> i64;
    fn parallax_audio_sound_close(id: u64);
}

// The numbers below are apple/AudioPlayback.swift's too.
const RELEASED: i32 = 0;
const OPENED: i32 = 1;
const FAILED: i32 = 2;
const STATE: i32 = 3;
const DURATION: i32 = 4;
const INTERRUPTED: i32 = 5;
const OUTPUT_LOST: i32 = 6;

const STATES: [PlayerState; 7] = [
    PlayerState::Loading,
    PlayerState::Ready,
    PlayerState::Playing,
    PlayerState::Paused,
    PlayerState::Buffering,
    PlayerState::Ended,
    PlayerState::Failed,
];

#[derive(Clone, Copy)]
enum Command {
    Play,
    Pause,
    Stop,
    Seek,
    Volume,
    Speed,
    Looping,
}

#[derive(Clone, Copy)]
enum Reading {
    Position,
    Duration,
    State,
}

fn error(code: i64, words: String) -> Error {
    match code {
        1 => Error::NoOutput,
        2 => Error::UnknownFormat,
        3 => Error::NotFound,
        4 => Error::Network(words),
        _ => Error::Os(format!("{words} ({code})")),
    }
}

fn check(code: i64) -> Result<(), Error> {
    match code {
        0 => Ok(()),
        _ => Err(error(code, "the sound did not play".into())),
    }
}

fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Where a player's news goes. Swift holds it until its `released` event.
struct Sink {
    events: Events,
    /// Until the sound is ready or has failed.
    opened: Option<oneshot::Sender<Result<(), Error>>>,
}

unsafe extern "C" fn event(context: *mut c_void, kind: i32, value: f64, text: *const c_char) {
    let context = context.cast::<Sink>();
    if kind == RELEASED {
        // SAFETY: the box leaked in `Player::new`; Swift sends this once, last, and never uses the pointer again.
        drop(unsafe { Box::from_raw(context) });
        return;
    }
    // SAFETY: the box is alive until `released`, and only this function, on the main thread, reads it. Nothing here
    // calls back into Swift, so no second borrow exists.
    let sink = unsafe { &mut *context };
    let event = match kind {
        OPENED => {
            if let Some(opened) = sink.opened.take() {
                // The task may be gone already.
                opened.send(Ok(())).ok();
            }
            return;
        }
        FAILED => {
            // SAFETY: Swift passes a NUL-terminated string that lives through the call.
            let words = unsafe { CStr::from_ptr(text) }
                .to_string_lossy()
                .into_owned();
            let error = error(value as i64, words);
            match sink.opened.take() {
                Some(opened) => {
                    opened.send(Err(error)).ok();
                    return;
                }
                None => PlayerEvent::Failed(error),
            }
        }
        STATE => match STATES.get(value as usize) {
            Some(state) => PlayerEvent::StateChanged(*state),
            None => return,
        },
        DURATION => match Duration::try_from_secs_f64(value) {
            Ok(duration) => PlayerEvent::DurationKnown(duration),
            Err(_) => return,
        },
        INTERRUPTED => PlayerEvent::Interrupted {
            may_resume: value != 0.0,
        },
        OUTPUT_LOST => PlayerEvent::OutputLost,
        _ => return,
    };
    // The player may be gone already.
    sink.events.unbounded_send(event).ok();
}

/// Bytes as a file, for AVPlayer: only this user can read it, and it is removed when dropped.
struct TempFile(PathBuf);

impl TempFile {
    fn write(bytes: &[u8]) -> Result<Self, Error> {
        // AVFoundation goes by the extension.
        let extension = match bytes {
            [
                b'R',
                b'I',
                b'F',
                b'F',
                _,
                _,
                _,
                _,
                b'W',
                b'A',
                b'V',
                b'E',
                ..,
            ] => "wav",
            [b'F', b'O', b'R', b'M', _, _, _, _, b'A', b'I', b'F', ..] => "aiff",
            [b'c', b'a', b'f', b'f', ..] => "caf",
            [b'f', b'L', b'a', b'C', ..] => "flac",
            [_, _, _, _, b'f', b't', b'y', b'p', ..] => "m4a",
            [b'#', b'!', b'A', b'M', b'R', ..] => "amr",
            [0xff, 0xf1 | 0xf9, ..] => "aac",
            [b'I', b'D', b'3', ..] | [0xff, 0xe0..=0xff, ..] => "mp3",
            _ => return Err(Error::UnknownFormat),
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "parallax-audio-{}-{now}-{}.{extension}",
            std::process::id(),
            next_id()
        ));
        let os = |error: std::io::Error| Error::Os(error.to_string());
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .map_err(os)?;
        let temp = Self(path);
        file.write_all(bytes).map_err(os)?;
        Ok(temp)
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_file(&self.0) {
            log::warn!("a sound's temporary file stayed: {error}");
        }
    }
}

pub(crate) struct Player {
    id: u64,
    /// Removed after `drop` has closed the player.
    _file: Option<TempFile>,
}

impl Player {
    pub(crate) fn open(
        source: AudioSource,
        options: PlayerOptions,
        events: Events,
        cx: &mut App,
    ) -> Task<Result<Self, Error>> {
        cx.spawn(async move |cx| {
            let (location, is_file, file) = match source {
                AudioSource::Bytes(bytes) => {
                    let file = cx
                        .background_executor()
                        .spawn(async move { TempFile::write(&bytes) })
                        .await?;
                    (file.0.as_os_str().as_bytes().to_vec(), true, Some(file))
                }
                AudioSource::File(path) => {
                    if !path.is_file() {
                        return Err(Error::NotFound);
                    }
                    (path.as_os_str().as_bytes().to_vec(), true, None)
                }
                AudioSource::Url(url) => (url.into_bytes(), false, None),
            };
            let location =
                CString::new(location).map_err(|_| Error::Os("the address holds a NUL".into()))?;
            let (player, ready) = Self::new(&location, is_file, file, options, events);
            // Dropping this task drops the player with it.
            ready
                .await
                .unwrap_or_else(|_| Err(Error::Os("the sound never opened".into())))?;
            Ok(player)
        })
    }

    fn new(
        location: &CStr,
        is_file: bool,
        file: Option<TempFile>,
        options: PlayerOptions,
        events: Events,
    ) -> (Self, oneshot::Receiver<Result<(), Error>>) {
        let (opened, ready) = oneshot::channel();
        let sink = Box::into_raw(Box::new(Sink {
            events,
            opened: Some(opened),
        }));
        let id = next_id();
        // SAFETY: the string is NUL-terminated and lives through the call, which copies it; `sink` is reclaimed by
        // `event` on `released`, exactly once.
        unsafe {
            parallax_audio_open(
                id,
                location.as_ptr(),
                is_file,
                options.play_in_background,
                options.mix_with_others,
                sink.cast(),
                event,
            )
        };
        (Self { id, _file: file }, ready)
    }

    fn run(&self, command: Command, value: f64) -> Result<(), Error> {
        // SAFETY: plain numbers; an unknown one is ignored.
        check(unsafe { parallax_audio_command(self.id, command as i32, value) })
    }

    fn read(&self, reading: Reading) -> f64 {
        // SAFETY: plain numbers.
        unsafe { parallax_audio_read(self.id, reading as i32) }
    }

    pub(crate) fn play(&self) -> Result<(), Error> {
        if self.state() == PlayerState::Failed {
            return Err(Error::Os("the sound failed: open it again".into()));
        }
        self.run(Command::Play, 0.0)
    }

    pub(crate) fn pause(&self) -> Result<(), Error> {
        self.run(Command::Pause, 0.0)
    }

    pub(crate) fn stop(&self) -> Result<(), Error> {
        self.run(Command::Stop, 0.0)
    }

    pub(crate) fn seek(&self, to: Duration) -> Result<(), Error> {
        self.run(Command::Seek, to.as_secs_f64())
    }

    pub(crate) fn set_volume(&self, volume: f32) -> Result<(), Error> {
        self.run(Command::Volume, volume.clamp(0.0, 1.0).into())
    }

    pub(crate) fn set_speed(&self, speed: f32) -> Result<(), Error> {
        if !(speed.is_finite() && speed > 0.0) {
            return Err(Error::Os("the speed must be above 0".into()));
        }
        self.run(Command::Speed, speed.into())
    }

    pub(crate) fn set_looping(&self, looping: bool) -> Result<(), Error> {
        self.run(Command::Looping, u8::from(looping).into())
    }

    pub(crate) fn position(&self) -> Duration {
        Duration::try_from_secs_f64(self.read(Reading::Position)).unwrap_or_default()
    }

    pub(crate) fn duration(&self) -> Option<Duration> {
        Duration::try_from_secs_f64(self.read(Reading::Duration)).ok()
    }

    pub(crate) fn state(&self) -> PlayerState {
        STATES
            .get(self.read(Reading::State) as usize)
            .copied()
            .unwrap_or(PlayerState::Failed)
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // SAFETY: a plain number.
        unsafe { parallax_audio_close(self.id) };
    }
}

struct Sound(u64);

impl Drop for Sound {
    fn drop(&mut self) {
        // SAFETY: a plain number.
        unsafe { parallax_audio_sound_close(self.0) };
    }
}

#[derive(Clone)]
pub(crate) struct Short {
    sound: Arc<Sound>,
}

impl Short {
    pub(crate) fn load(bytes: Arc<[u8]>, _cx: &mut App) -> Task<Result<Self, Error>> {
        let id = next_id();
        // SAFETY: the pointer and length are one live slice, which the call copies.
        let code = unsafe { parallax_audio_sound_load(id, bytes.as_ptr(), bytes.len()) };
        Task::ready(check(code).map(|()| Self {
            sound: Arc::new(Sound(id)),
        }))
    }

    pub(crate) fn play(&self, volume: f32) -> Result<(), Error> {
        // SAFETY: plain numbers.
        check(unsafe { parallax_audio_sound_play(self.sound.0, volume.clamp(0.0, 1.0).into()) })
    }
}
