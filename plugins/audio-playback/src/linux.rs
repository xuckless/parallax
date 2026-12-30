//! The system's GStreamer, opened at run time (LGPL, so never linked): long sounds on `playbin3`, short ones decoded by
//! `uridecodebin` and mixed here into one `appsrc`. Declared by hand from GStreamer's headers.
//!
//! The library loader is ported from expo/exact host/linux/web/src/api.rs @ dab971559dfb6d46160f9fb068a512146c95b8cc
//! (its `api!` macro). Copyright (c) 2026 650 Industries, Inc. (Expo). MIT, see third_party/exact/LICENSE.
//! The `playbin` use is ported from jazzfool/iced_video_player src/video.rs @
//! a822ce08757c949a5e49298e63c5ad2e16c2bd3c. Copyright jazzfool. MIT OR Apache-2.0 (taken under Apache-2.0), see
//! third_party/iced-video-player/LICENSE.

use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_void};
use std::fs::File;
use std::io::Write as _;
use std::os::fd::{AsRawFd as _, FromRawFd as _};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use crate::desktop::{self, Heard, Order, Pcm, VOICES};
pub(crate) use crate::desktop::{Player, Short};
use crate::{AudioSource, Error};

type Ptr = *mut c_void;
type Text = *const c_char;

/// A struct of C functions found in the named system libraries, and `open()`, whose error says what is missing.
macro_rules! system_library {
    ($api:ident from [$($library:expr),+ $(,)?]; $($name:ident: $ty:ty;)*) => {
        struct $api {
            $($name: $ty,)*
            _libraries: Vec<libloading::Library>,
        }

        impl $api {
            fn open() -> Result<Self, String> {
                let names = [$($library),+];
                let mut libraries = Vec::with_capacity(names.len());
                for name in names {
                    // SAFETY: the system's own library, whose initialisers are its own.
                    let opened = unsafe { libloading::Library::new(name) };
                    libraries.push(opened.map_err(|error| error.to_string())?);
                }
                $(
                    let name = concat!(stringify!($name), "\0").as_bytes();
                    let $name = *libraries
                        .iter()
                        // SAFETY: read as the type its header declares.
                        .find_map(|library| unsafe { library.get::<$ty>(name) }.ok())
                        .ok_or_else(|| format!("{names:?} have no {}", stringify!($name)))?;
                )*
                Ok(Self { $($name,)* _libraries: libraries })
            }
        }
    };
}

system_library! {
    Gst from ["libgstreamer-1.0.so.0", "libgstapp-1.0.so.0", "libgobject-2.0.so.0", "libglib-2.0.so.0"];
    g_free: unsafe extern "C" fn(Ptr);
    g_error_free: unsafe extern "C" fn(*mut GError);
    g_quark_to_string: unsafe extern "C" fn(u32) -> Text;
    g_object_set: unsafe extern "C" fn(Ptr, Text, ...);
    gst_init_check: unsafe extern "C" fn(*mut c_int, *mut *mut *mut c_char, *mut *mut GError) -> c_int;
    gst_parse_launch: unsafe extern "C" fn(Text, *mut *mut GError) -> Ptr;
    gst_object_ref_sink: unsafe extern "C" fn(Ptr) -> Ptr;
    gst_object_unref: unsafe extern "C" fn(Ptr);
    gst_bin_get_by_name: unsafe extern "C" fn(Ptr, Text) -> Ptr;
    gst_element_set_state: unsafe extern "C" fn(Ptr, c_int) -> c_int;
    gst_element_get_bus: unsafe extern "C" fn(Ptr) -> Ptr;
    gst_element_seek: unsafe extern "C" fn(Ptr, f64, c_int, c_int, c_int, i64, c_int, i64) -> c_int;
    gst_element_query_position: unsafe extern "C" fn(Ptr, c_int, *mut i64) -> c_int;
    gst_element_query_duration: unsafe extern "C" fn(Ptr, c_int, *mut i64) -> c_int;
    gst_bus_set_sync_handler: unsafe extern "C" fn(Ptr, Option<unsafe extern "C" fn(Ptr, Ptr, Ptr) -> c_int>, Ptr, Option<unsafe extern "C" fn(Ptr)>);
    gst_message_parse_error: unsafe extern "C" fn(Ptr, *mut *mut GError, *mut *mut c_char);
    gst_message_parse_buffering: unsafe extern "C" fn(Ptr, *mut c_int);
    gst_mini_object_unref: unsafe extern "C" fn(Ptr);
    gst_filename_to_uri: unsafe extern "C" fn(Text, *mut *mut GError) -> *mut c_char;
    gst_sample_get_buffer: unsafe extern "C" fn(Ptr) -> Ptr;
    gst_buffer_get_size: unsafe extern "C" fn(Ptr) -> usize;
    gst_buffer_extract: unsafe extern "C" fn(Ptr, usize, Ptr, usize) -> usize;
    gst_buffer_new_allocate: unsafe extern "C" fn(Ptr, usize, Ptr) -> Ptr;
    gst_buffer_fill: unsafe extern "C" fn(Ptr, usize, *const c_void, usize) -> usize;
    gst_app_sink_try_pull_sample: unsafe extern "C" fn(Ptr, u64) -> Ptr;
    gst_app_sink_is_eos: unsafe extern "C" fn(Ptr) -> c_int;
    gst_app_src_push_buffer: unsafe extern "C" fn(Ptr, Ptr) -> c_int;
    gst_app_src_get_current_level_bytes: unsafe extern "C" fn(Ptr) -> u64;
}

#[repr(C)]
struct GError {
    domain: u32,
    code: c_int,
    message: *mut c_char,
}

/// `GstMessage`'s type: past the 64 bytes of its `GstMiniObject`.
const MESSAGE_TYPE: usize = 64;
const STATE_NULL: c_int = 1;
const STATE_READY: c_int = 2;
const STATE_PAUSED: c_int = 3;
const STATE_PLAYING: c_int = 4;
/// `GstStateChangeReturn`.
const CHANGE_FAILED: c_int = 0;
const CHANGE_LIVE: c_int = 3;
const FORMAT_TIME: c_int = 3;
/// Flush and accurate.
const SEEK_FLAGS: c_int = 1 | 2;
const SEEK_SET: c_int = 1;
const SEEK_NONE: c_int = 0;
const BUS_DROP: c_int = 0;
/// `playbin`'s flags: audio, software volume, buffering.
const PLAYBIN_FLAGS: c_int = 0x2 | 0x10 | 0x100;

/// The mixer's format, which short sounds are decoded to.
const RATE: u32 = 48_000;
const CHANNELS: u16 = 2;
/// 10 ms of samples.
const CHUNK: usize = 960;
/// The outputs, the first that opens, and what gives each one the mixer's little delay. Not `autoaudiosink` or the
/// playbin's own choice: with no output at all they play into nothing and say they play.
const SINKS: [(&str, &str); 3] = [
    ("pulsesink", "buffer-time=60000 latency-time=10000"),
    ("alsasink", "buffer-time=60000 latency-time=10000"),
    ("pipewiresink", ""),
];
/// The longest a short sound may take to decode.
const DECODE_LIMIT: Duration = Duration::from_secs(30);

/// Starts GStreamer; the first time reads its plugins, which can take a second.
fn gst() -> Result<&'static Gst, Error> {
    // GStreamer is one per process; never changed once set.
    static GST: OnceLock<Result<Gst, String>> = OnceLock::new();
    let gst = GST.get_or_init(|| {
        let gst = Gst::open()?;
        let mut error = std::ptr::null_mut();
        // SAFETY: no arguments.
        let started =
            unsafe { (gst.gst_init_check)(std::ptr::null_mut(), std::ptr::null_mut(), &mut error) };
        match started {
            0 => Err("it did not start".into()),
            _ => Ok(gst),
        }
    });
    gst.as_ref().map_err(|missing| {
        log::error!("audio-playback: no GStreamer on this system: {missing}");
        Error::NotAvailable
    })
}

/// The library, for what only it can have made.
#[expect(
    clippy::expect_used,
    reason = "every `Element` was made by the opened library"
)]
fn opened() -> &'static Gst {
    gst().expect("the library that made this value is open")
}

/// Takes GLib's error as the app's.
fn taken(gst: &Gst, error: *mut GError, network: bool) -> Error {
    let Some(error) = NonNull::new(error) else {
        return Error::Os("no reason given".into());
    };
    // SAFETY: an error this function now owns, its strings read before it is freed, once.
    unsafe {
        let GError {
            domain,
            code,
            message,
        } = *error.as_ptr();
        let why = CStr::from_ptr(message).to_string_lossy().into_owned();
        let domain = (gst.g_quark_to_string)(domain);
        let domain = match domain.is_null() {
            true => c"",
            false => CStr::from_ptr(domain),
        };
        log::warn!("audio-playback: {why}");
        let failure = classify(domain.to_bytes(), code, why, network);
        (gst.g_error_free)(error.as_ptr());
        failure
    }
}

/// `GstStreamError` and `GstResourceError` codes, as the app's errors.
fn classify(domain: &[u8], code: c_int, why: String, network: bool) -> Error {
    match (domain, code) {
        // Type not found, wrong type, no codec, cannot decode.
        (b"gst-stream-error-quark", 4..=7) => Error::UnknownFormat,
        // Busy, or cannot open to write: the output.
        (b"gst-resource-error-quark", 4 | 6 | 7) => Error::NoOutput,
        (b"gst-resource-error-quark", _) if network => Error::Network(why),
        // "Failed": a sound server that does not answer.
        (b"gst-resource-error-quark", 1) => Error::NoOutput,
        (b"gst-resource-error-quark", 3) => Error::NotFound,
        _ => Error::Os(why),
    }
}

/// An element or a pipeline; dropped, it stops.
struct Element(NonNull<c_void>);

impl Drop for Element {
    fn drop(&mut self) {
        // SAFETY: the reference this value holds. Stopping waits for its threads, so no callback comes after.
        unsafe {
            (opened().gst_element_set_state)(self.0.as_ptr(), STATE_NULL);
            (opened().gst_object_unref)(self.0.as_ptr());
        }
    }
}

impl Element {
    /// Makes the element or pipeline `description` names, as `gst-launch-1.0` reads it.
    fn launch(description: &str) -> Result<Self, Error> {
        let gst = gst()?;
        let text = CString::new(description).map_err(|error| Error::Os(error.to_string()))?;
        let mut error = std::ptr::null_mut();
        // SAFETY: a valid string; the new element's floating reference becomes this value's.
        let made = unsafe {
            let made = (gst.gst_parse_launch)(text.as_ptr(), &mut error);
            match made.is_null() {
                true => made,
                false => (gst.gst_object_ref_sink)(made),
            }
        };
        let made = NonNull::new(made).map(Self);
        match made {
            // A missing plugin gives both: a pipeline without it, and the error.
            Some(made) if error.is_null() => Ok(made),
            _ => {
                let why = taken(gst, error, false);
                log::error!("audio-playback: cannot make `{description}`: {why}");
                Err(Error::NotAvailable)
            }
        }
    }

    /// The element `name=` names inside this pipeline.
    fn child(&self, name: &CStr) -> Result<Child, Error> {
        // SAFETY: a bin; the result is a new reference.
        let found = unsafe { (opened().gst_bin_get_by_name)(self.0.as_ptr(), name.as_ptr()) };
        match found.is_null() {
            true => Err(Error::NotAvailable),
            false => Ok(Child(found)),
        }
    }

    /// Gives the element to the pipeline whose property `name` holds one, and which changes its state from then on.
    fn give(self, pipeline: &Element, name: &CStr) {
        // Dropped as a child is, which leaves the state alone.
        let given = Child(std::mem::ManuallyDrop::new(self).0.as_ptr());
        // SAFETY: a live element, whose reference the property takes for itself, then the end.
        unsafe {
            (opened().g_object_set)(
                pipeline.0.as_ptr(),
                name.as_ptr(),
                given.0,
                std::ptr::null::<c_char>(),
            )
        };
    }

    /// The first output that opens.
    fn output() -> Result<Self, Error> {
        SINKS
            .iter()
            .filter_map(|(sink, _)| Self::launch(sink).ok())
            .find(|sink| sink.state(STATE_READY) != CHANGE_FAILED)
            .ok_or(Error::NoOutput)
    }

    fn state(&self, state: c_int) -> c_int {
        // SAFETY: a live element.
        unsafe { (opened().gst_element_set_state)(self.0.as_ptr(), state) }
    }

    fn time(&self, query: unsafe extern "C" fn(Ptr, c_int, *mut i64) -> c_int) -> Option<Duration> {
        let mut time = -1;
        // SAFETY: a live element, and a time to write.
        let known = unsafe { query(self.0.as_ptr(), FORMAT_TIME, &mut time) } != 0;
        let time = u64::try_from(time).ok().filter(|_| known)?;
        Some(Duration::from_nanos(time))
    }

    /// `hear` gets what the pipeline says, on whichever of its threads says it: pass it on, don't act there.
    fn listen(&self, network: bool, hear: impl Fn(Heard) + Send + Sync + 'static) {
        type Hear = Box<dyn Fn(Heard) + Send + Sync>;
        struct Listener {
            network: bool,
            hear: Hear,
        }
        unsafe extern "C" fn handler(_: Ptr, message: Ptr, listener: Ptr) -> c_int {
            // SAFETY: the box given below, kept until the handler goes; the message is alive, its parser is the one for
            // its type, and the bus gives it away to a handler that answers `BUS_DROP`.
            unsafe {
                let (gst, listener) = (opened(), &*listener.cast::<Listener>());
                let heard = match *message.cast::<u8>().add(MESSAGE_TYPE).cast::<c_uint>() {
                    0x1 => Some(Heard::Ended),
                    0x2 => {
                        let mut error = std::ptr::null_mut();
                        (gst.gst_message_parse_error)(message, &mut error, std::ptr::null_mut());
                        Some(Heard::Failed(taken(gst, error, listener.network)))
                    }
                    0x20 => {
                        let mut percent = 0;
                        (gst.gst_message_parse_buffering)(message, &mut percent);
                        Some(Heard::Stalled(percent < 100))
                    }
                    // A state change or seek finished.
                    0x20_0000 => Some(Heard::Loaded),
                    _ => None,
                };
                if let Some(heard) = heard {
                    (listener.hear)(heard);
                }
                (gst.gst_mini_object_unref)(message);
            }
            BUS_DROP
        }
        unsafe extern "C" fn free(listener: Ptr) {
            // SAFETY: the box leaked below, once.
            drop(unsafe { Box::from_raw(listener.cast::<Listener>()) });
        }
        let listener = Box::new(Listener {
            network,
            hear: Box::new(hear),
        });
        // SAFETY: the pipeline's bus, a new reference let go after; the box is freed by `free`.
        unsafe {
            let bus = (opened().gst_element_get_bus)(self.0.as_ptr());
            (opened().gst_bus_set_sync_handler)(
                bus,
                Some(handler),
                Box::into_raw(listener).cast(),
                Some(free),
            );
            (opened().gst_object_unref)(bus);
        }
    }
}

/// Sets a string property of a live object that has it.
fn set_text(object: Ptr, name: &CStr, value: &str) -> Result<(), Error> {
    let value = CString::new(value).map_err(|error| Error::Os(error.to_string()))?;
    // SAFETY: GObject reads one string, which it copies, then the end.
    unsafe {
        (opened().g_object_set)(
            object,
            name.as_ptr(),
            value.as_ptr(),
            std::ptr::null::<c_char>(),
        )
    };
    Ok(())
}

/// The bytes as a file that is only in memory, and its address. It goes when closed.
fn memory_file(bytes: &[u8]) -> Result<(File, String), Error> {
    let os = |error: std::io::Error| Error::Os(error.to_string());
    // SAFETY: a valid name; the result is a new descriptor or -1.
    let made = unsafe { libc::memfd_create(c"parallax-audio".as_ptr(), libc::MFD_CLOEXEC) };
    if made < 0 {
        return Err(os(std::io::Error::last_os_error()));
    }
    // SAFETY: a descriptor nothing else owns.
    let mut file = unsafe { File::from_raw_fd(made) };
    file.write_all(bytes).map_err(os)?;
    let uri = format!("file:///proc/self/fd/{}", file.as_raw_fd());
    Ok((file, uri))
}

fn file_uri(path: &std::path::Path) -> Result<String, Error> {
    if !path.is_file() {
        return Err(Error::NotFound);
    }
    let gst = gst()?;
    let os = |error: &dyn std::fmt::Display| Error::Os(error.to_string());
    let path = std::path::absolute(path).map_err(|error| os(&error))?;
    let path =
        CString::new(path.into_os_string().into_encoded_bytes()).map_err(|error| os(&error))?;
    let mut error = std::ptr::null_mut();
    // SAFETY: a valid string; the result is this function's to free, or the error is.
    unsafe {
        let made = (gst.gst_filename_to_uri)(path.as_ptr(), &mut error);
        if made.is_null() {
            return Err(taken(gst, error, false));
        }
        let uri = CStr::from_ptr(made).to_string_lossy().into_owned();
        (gst.g_free)(made.cast());
        Ok(uri)
    }
}

pub(crate) struct Engine {
    /// First: it stops before what it reads is closed.
    play: Element,
    _memory: Option<File>,
    speed: f32,
    /// Where the last seek goes. Until it is there the pipeline knows no position.
    aim: Duration,
    seeking: Arc<AtomicBool>,
}

impl desktop::Engine for Engine {
    const PAUSES_TO_BUFFER: bool = true;

    fn open(source: AudioSource, orders: Sender<Order>) -> Result<Self, Error> {
        let network = matches!(&source, AudioSource::Url(url) if !url.starts_with("file:"));
        let (memory, uri) = match source {
            AudioSource::Bytes(bytes) => {
                let (file, uri) = memory_file(&bytes)?;
                (Some(file), uri)
            }
            AudioSource::File(path) => (None, file_uri(&path)?),
            AudioSource::Url(url) => (None, url),
        };
        let play = Element::launch("playbin3")?;
        // SAFETY: `flags` is a flags property, read as an int, then the end.
        unsafe {
            (opened().g_object_set)(
                play.0.as_ptr(),
                c"flags".as_ptr(),
                PLAYBIN_FLAGS,
                std::ptr::null::<c_char>(),
            )
        };
        // Keeps the pitch at another speed; without the plugin the pitch follows the speed.
        if let Ok(scale) = Element::launch("scaletempo") {
            scale.give(&play, c"audio-filter");
        }
        Element::output()?.give(&play, c"audio-sink");
        set_text(play.0.as_ptr(), c"uri", &uri)?;
        let live = Arc::new(AtomicBool::new(false));
        let seeking = Arc::new(AtomicBool::new(false));
        let (heard, buffers, sought) = (orders.clone(), live.clone(), seeking.clone());
        play.listen(network, move |said| {
            // A live stream is never paused for its buffer.
            if matches!(said, Heard::Stalled(_)) && buffers.load(Ordering::Relaxed) {
                return;
            }
            if matches!(said, Heard::Loaded) {
                sought.store(false, Ordering::Relaxed);
            }
            // Failing: the player is gone.
            heard.send(Order::Heard(said)).ok();
        });
        // A failure says why on the bus.
        if play.state(STATE_PAUSED) == CHANGE_LIVE {
            live.store(true, Ordering::Relaxed);
            orders.send(Order::Heard(Heard::Loaded)).ok();
        }
        Ok(Self {
            play,
            _memory: memory,
            speed: 1.0,
            aim: Duration::ZERO,
            seeking,
        })
    }

    fn run(&mut self, playing: bool) -> Result<(), Error> {
        let state = if playing { STATE_PLAYING } else { STATE_PAUSED };
        match self.play.state(state) {
            CHANGE_FAILED => Err(Error::Os("the pipeline did not change state".into())),
            _ => Ok(()),
        }
    }

    fn seek(&mut self, to: Duration) -> Result<(), Error> {
        let to_nanos = i64::try_from(to.as_nanos()).unwrap_or(i64::MAX);
        self.aim = to;
        self.seeking.store(true, Ordering::Relaxed);
        // SAFETY: a live element.
        let done = unsafe {
            (opened().gst_element_seek)(
                self.play.0.as_ptr(),
                self.speed.into(),
                FORMAT_TIME,
                SEEK_FLAGS,
                SEEK_SET,
                to_nanos,
                SEEK_NONE,
                -1,
            )
        };
        match done {
            0 => {
                self.seeking.store(false, Ordering::Relaxed);
                Err(Error::Os(format!("this source cannot go to {to:?}")))
            }
            _ => Ok(()),
        }
    }

    /// A speed is a seek's.
    fn set_speed(&mut self, speed: f32) -> Result<(), Error> {
        self.speed = speed;
        self.seek(self.position().unwrap_or_default())
    }

    fn set_volume(&mut self, volume: f32) -> Result<(), Error> {
        // SAFETY: `volume` is a double property, then the end.
        unsafe {
            (opened().g_object_set)(
                self.play.0.as_ptr(),
                c"volume".as_ptr(),
                f64::from(volume),
                std::ptr::null::<c_char>(),
            )
        };
        Ok(())
    }

    fn position(&self) -> Option<Duration> {
        match self.seeking.load(Ordering::Relaxed) {
            true => Some(self.aim),
            false => self.play.time(opened().gst_element_query_position),
        }
    }

    fn duration(&self) -> Option<Duration> {
        self.play.time(opened().gst_element_query_duration)
    }
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Pcm, Error> {
    let gst = gst()?;
    let (_memory, uri) = memory_file(bytes)?;
    let pipeline = Element::launch(&format!(
        "uridecodebin name=from ! audioconvert ! audioresample ! \
         audio/x-raw,format=F32LE,rate={RATE},channels={CHANNELS},layout=interleaved ! appsink name=to sync=false"
    ))?;
    set_text(pipeline.child(c"from")?.0, c"uri", &uri)?;
    let sink = pipeline.child(c"to")?;
    let (failed, failure) = mpsc::channel();
    pipeline.listen(false, move |said| {
        if let Heard::Failed(error) = said {
            failed.send(error).ok();
        }
    });
    pipeline.state(STATE_PLAYING);
    let mut bytes = Vec::new();
    let started = Instant::now();
    loop {
        // SAFETY: a live appsink; waits at most 50 ms. A sample is a new reference, let go after its buffer is copied.
        let pulled = unsafe {
            let sample = (gst.gst_app_sink_try_pull_sample)(sink.0, 50_000_000);
            if !sample.is_null() {
                let buffer = (gst.gst_sample_get_buffer)(sample);
                if !buffer.is_null() {
                    let (from, size) = (bytes.len(), (gst.gst_buffer_get_size)(buffer));
                    bytes.resize(from + size, 0u8);
                    let into = bytes[from..].as_mut_ptr().cast();
                    let read = (gst.gst_buffer_extract)(buffer, 0, into, size);
                    bytes.truncate(from + read);
                }
                (gst.gst_mini_object_unref)(sample);
            }
            !sample.is_null()
        };
        if let Ok(error) = failure.try_recv() {
            return Err(error);
        }
        // SAFETY: a live appsink.
        if !pulled && unsafe { (gst.gst_app_sink_is_eos)(sink.0) } != 0 {
            break;
        }
        if started.elapsed() > DECODE_LIMIT {
            return Err(Error::UnknownFormat);
        }
    }
    Ok(Pcm {
        samples: bytes
            .as_chunks()
            .0
            .iter()
            .map(|four| f32::from_le_bytes(*four))
            .collect(),
        rate: RATE,
        channels: CHANNELS,
    })
}

/// An element inside a pipeline: a reference of its own, let go without touching the element's state.
struct Child(Ptr);

impl Drop for Child {
    fn drop(&mut self) {
        // SAFETY: the reference this value holds.
        unsafe { (opened().gst_object_unref)(self.0) };
    }
}

struct Voice {
    sound: Arc<Pcm>,
    /// Samples already mixed.
    at: usize,
    volume: f32,
}

pub(crate) struct Output {
    source: Child,
    _pipeline: Element,
    voices: Vec<Voice>,
    failed: Arc<AtomicBool>,
}

impl desktop::Output for Output {
    const TICK: Duration = Duration::from_millis(5);

    fn open() -> Result<Self, Error> {
        for (sink, delay) in SINKS {
            let Ok(pipeline) = Element::launch(&format!(
                "appsrc name=from format=time caps=\"audio/x-raw,format=F32LE,rate={RATE},channels={CHANNELS},layout=interleaved\" ! {sink} {delay}"
            )) else {
                continue;
            };
            let failed = Arc::new(AtomicBool::new(false));
            let flag = failed.clone();
            pipeline.listen(false, move |said| {
                if matches!(said, Heard::Failed(_)) {
                    flag.store(true, Ordering::Relaxed);
                }
            });
            // Opening the device happens in this call, so a sink that cannot says so here.
            if pipeline.state(STATE_PLAYING) == CHANGE_FAILED {
                continue;
            }
            return Ok(Self {
                source: pipeline.child(c"from")?,
                _pipeline: pipeline,
                voices: Vec::new(),
                failed,
            });
        }
        Err(Error::NoOutput)
    }

    fn play(&mut self, sound: Arc<Pcm>, volume: f32) -> Result<(), Error> {
        if self.failed.load(Ordering::Relaxed) {
            return Err(Error::NoOutput);
        }
        if self.voices.len() >= VOICES {
            self.voices.remove(0);
        }
        self.voices.push(Voice {
            sound,
            at: 0,
            volume,
        });
        Ok(())
    }

    /// Keeps 20 ms queued, silence when no sound plays: the sink plays buffers one after another.
    fn pump(&mut self) -> Result<bool, Error> {
        let gst = opened();
        // SAFETY: a live appsrc.
        while unsafe { (gst.gst_app_src_get_current_level_bytes)(self.source.0) }
            < 2 * (CHUNK * 4) as u64
        {
            if self.failed.load(Ordering::Relaxed) {
                return Err(Error::NoOutput);
            }
            let mut mixed = [0f32; CHUNK];
            self.voices.retain_mut(|voice| {
                let left = &voice.sound.samples[voice.at..];
                for (into, from) in mixed.iter_mut().zip(left) {
                    *into += from * voice.volume;
                }
                voice.at += left.len().min(CHUNK);
                voice.at < voice.sound.samples.len()
            });
            let bytes: Vec<u8> = mixed
                .iter()
                .flat_map(|sample| sample.clamp(-1.0, 1.0).to_le_bytes())
                .collect();
            // SAFETY: a new buffer of this size, filled, then given to the appsrc, which owns it from then on.
            let pushed = unsafe {
                let buffer = (gst.gst_buffer_new_allocate)(
                    std::ptr::null_mut(),
                    bytes.len(),
                    std::ptr::null_mut(),
                );
                if buffer.is_null() {
                    return Err(Error::Os("no memory for sound".into()));
                }
                (gst.gst_buffer_fill)(buffer, 0, bytes.as_ptr().cast(), bytes.len());
                (gst.gst_app_src_push_buffer)(self.source.0, buffer)
            };
            if pushed != 0 {
                return Err(Error::NoOutput);
            }
        }
        Ok(!self.voices.is_empty())
    }
}
