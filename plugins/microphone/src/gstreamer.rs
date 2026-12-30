//! The microphone through the system's GStreamer, opened at run time (LGPL, so never linked). Declared by hand from
//! GStreamer's headers, as `plugins/audio-playback/src/linux.rs`.
//!
//! The library loader is ported from expo/exact host/linux/web/src/api.rs @ dab971559dfb6d46160f9fb068a512146c95b8cc
//! (its `api!` macro). Copyright (c) 2026 650 Industries, Inc. (Expo). MIT, see third_party/exact/LICENSE.

use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_void};
use std::ptr::NonNull;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use crate::convert::{Feed, Format, Sink};
use crate::{Error, RecordingOptions, State};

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
    g_error_free: unsafe extern "C" fn(*mut GError);
    g_quark_to_string: unsafe extern "C" fn(u32) -> Text;
    gst_init_check: unsafe extern "C" fn(*mut c_int, *mut *mut *mut c_char, *mut *mut GError) -> c_int;
    gst_parse_launch: unsafe extern "C" fn(Text, *mut *mut GError) -> Ptr;
    gst_object_ref_sink: unsafe extern "C" fn(Ptr) -> Ptr;
    gst_object_unref: unsafe extern "C" fn(Ptr);
    gst_bin_get_by_name: unsafe extern "C" fn(Ptr, Text) -> Ptr;
    gst_element_set_state: unsafe extern "C" fn(Ptr, c_int) -> c_int;
    gst_element_get_bus: unsafe extern "C" fn(Ptr) -> Ptr;
    gst_bus_timed_pop_filtered: unsafe extern "C" fn(Ptr, u64, c_uint) -> Ptr;
    gst_message_parse_error: unsafe extern "C" fn(Ptr, *mut *mut GError, *mut *mut c_char);
    gst_mini_object_unref: unsafe extern "C" fn(Ptr);
    gst_sample_get_buffer: unsafe extern "C" fn(Ptr) -> Ptr;
    gst_sample_get_caps: unsafe extern "C" fn(Ptr) -> Ptr;
    gst_caps_get_structure: unsafe extern "C" fn(Ptr, c_uint) -> Ptr;
    gst_structure_get_int: unsafe extern "C" fn(Ptr, Text, *mut c_int) -> c_int;
    gst_buffer_get_size: unsafe extern "C" fn(Ptr) -> usize;
    gst_buffer_extract: unsafe extern "C" fn(Ptr, usize, Ptr, usize) -> usize;
    gst_app_sink_try_pull_sample: unsafe extern "C" fn(Ptr, u64) -> Ptr;
    gst_app_sink_is_eos: unsafe extern "C" fn(Ptr) -> c_int;
}

#[repr(C)]
struct GError {
    domain: u32,
    code: c_int,
    message: *mut c_char,
}

const STATE_NULL: c_int = 1;
const STATE_PLAYING: c_int = 4;
/// `GstStateChangeReturn`.
const CHANGE_FAILED: c_int = 0;
const MESSAGE_ERROR: c_uint = 0x2;

/// The microphones, the first that opens; short blocks, for a meter. Not `autoaudiosrc`: with no microphone at all it
/// records a test source.
const SOURCES: [&str; 3] = [
    "pulsesrc buffer-time=200000 latency-time=10000",
    "alsasrc buffer-time=200000 latency-time=10000",
    "pipewiresrc",
];
/// How long the first sound may take: a sleeping device needs a moment to wake.
const START: Duration = Duration::from_secs(5);
/// How long one look for sound waits, and so the longest a stop takes.
const WAIT: Duration = Duration::from_millis(50);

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
        log::error!("microphone: no GStreamer on this system: {missing}");
        Error::NotAvailable
    })
}

/// Takes GLib's error as the app's.
fn taken(gst: &Gst, error: *mut GError) -> Error {
    let Some(error) = NonNull::new(error) else {
        return Error::Os("no reason given".into());
    };
    // SAFETY: an error this function now owns, its strings read before it is freed, once.
    let (domain, code, why) = unsafe {
        let GError {
            domain,
            code,
            message,
        } = *error.as_ptr();
        let why = CStr::from_ptr(message).to_string_lossy().into_owned();
        let domain = (gst.g_quark_to_string)(domain);
        let domain = match domain.is_null() {
            true => Vec::new(),
            false => CStr::from_ptr(domain).to_bytes().to_vec(),
        };
        (gst.g_error_free)(error.as_ptr());
        (domain, code, why)
    };
    log::warn!("microphone: {why}");
    match (domain.as_slice(), code) {
        (b"gst-resource-error-quark", 4) => Error::Busy,
        // Failed, not found, or cannot open or read: no server, no device, or it went away.
        (b"gst-resource-error-quark", 1 | 3 | 5 | 7 | 9) => Error::NoMicrophone,
        _ => Error::Os(why),
    }
}

/// An object of GStreamer's: one reference, let go when dropped.
struct Object(&'static Gst, NonNull<c_void>);

impl Object {
    /// Takes over a new reference.
    fn new(gst: &'static Gst, made: Ptr) -> Result<Self, Error> {
        NonNull::new(made)
            .map(|made| Self(gst, made))
            .ok_or(Error::NotAvailable)
    }

    fn ptr(&self) -> Ptr {
        self.1.as_ptr()
    }
}

impl Drop for Object {
    fn drop(&mut self) {
        // SAFETY: the reference this value holds.
        unsafe { (self.0.gst_object_unref)(self.ptr()) };
    }
}

/// The open microphone. Made, used and dropped on one thread.
pub(crate) struct Device {
    pipeline: Object,
    sink: Object,
    bus: Object,
    feed: Option<Feed>,
    state: Arc<State>,
    /// A buffer's bytes, kept so that a block allocates nothing.
    bytes: Vec<u8>,
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: a live pipeline. Stopping waits for its threads.
        unsafe { (self.pipeline.0.gst_element_set_state)(self.pipeline.ptr(), STATE_NULL) };
    }
}

impl Device {
    /// Opens the default microphone and waits for its first sound, which says its shape; `make` gives the sink for that.
    pub(crate) fn start<T>(
        options: RecordingOptions,
        state: &Arc<State>,
        make: impl FnOnce(Format) -> Result<(Sink, T), Error>,
    ) -> Result<(Self, T), Error> {
        let gst = gst()?;
        let mut refused = Error::NoMicrophone;
        for source in SOURCES {
            let opened = Self::open(gst, source, state.clone()).and_then(|mut device| {
                let started = Instant::now();
                loop {
                    if let Some((rate, channels)) = device.pull()? {
                        return Ok((device, rate, channels));
                    }
                    if started.elapsed() > START {
                        return Err(Error::Os("the microphone gives no sound".into()));
                    }
                }
            });
            match opened {
                Ok((mut device, rate, channels)) => {
                    let format = Format::new(options, rate)?;
                    let (sink, kept) = make(format)?;
                    let mut feed = Feed::new(state.clone(), sink, channels, rate, format);
                    feed.push(samples(&device.bytes));
                    device.feed = Some(feed);
                    return Ok((device, kept));
                }
                // The first refusal with a reason is the one told.
                Err(error) if refused == Error::NoMicrophone => refused = error,
                Err(_) => {}
            }
        }
        Err(refused)
    }

    fn open(gst: &'static Gst, source: &str, state: Arc<State>) -> Result<Self, Error> {
        let description = CString::new(format!(
            "{source} ! audioconvert ! audio/x-raw,format=F32LE,layout=interleaved ! appsink name=to sync=false"
        ))
        .map_err(|error| Error::Os(error.to_string()))?;
        let mut error = std::ptr::null_mut();
        // SAFETY: a valid string; the new pipeline's floating reference becomes this value's.
        let made = unsafe {
            let made = (gst.gst_parse_launch)(description.as_ptr(), &mut error);
            match made.is_null() {
                true => made,
                false => (gst.gst_object_ref_sink)(made),
            }
        };
        let pipeline = Object::new(gst, made);
        // A missing plugin gives both: a pipeline without it, and the error.
        if !error.is_null() {
            taken(gst, error);
            return Err(Error::NoMicrophone);
        }
        let pipeline = pipeline?;
        // SAFETY: a live pipeline; both results are new references.
        let (sink, bus) = unsafe {
            (
                (gst.gst_bin_get_by_name)(pipeline.ptr(), c"to".as_ptr()),
                (gst.gst_element_get_bus)(pipeline.ptr()),
            )
        };
        let device = Self {
            pipeline,
            sink: Object::new(gst, sink)?,
            bus: Object::new(gst, bus)?,
            feed: None,
            state,
            bytes: Vec::new(),
        };
        // SAFETY: a live pipeline.
        let changed = unsafe { (gst.gst_element_set_state)(device.pipeline.ptr(), STATE_PLAYING) };
        match changed {
            CHANGE_FAILED => Err(device.failure().unwrap_or(Error::NoMicrophone)),
            _ => Ok(device),
        }
    }

    /// What the pipeline says went wrong, if anything did.
    fn failure(&self) -> Option<Error> {
        let gst = self.bus.0;
        // SAFETY: a live bus; the message is a new reference, let go after its error is taken.
        unsafe {
            let message = (gst.gst_bus_timed_pop_filtered)(self.bus.ptr(), 0, MESSAGE_ERROR);
            if message.is_null() {
                return None;
            }
            let mut error = std::ptr::null_mut();
            (gst.gst_message_parse_error)(message, &mut error, std::ptr::null_mut());
            (gst.gst_mini_object_unref)(message);
            Some(taken(gst, error))
        }
    }

    /// The next block into `bytes`, and its rate and channels; `None` when none came within [`WAIT`].
    fn pull(&mut self) -> Result<Option<(u32, u16)>, Error> {
        let gst = self.sink.0;
        // SAFETY: a live appsink. A sample is a new reference, let go after its buffer is copied and its caps are read.
        let shape = unsafe {
            let wait = WAIT.as_nanos() as u64;
            let sample = (gst.gst_app_sink_try_pull_sample)(self.sink.ptr(), wait);
            if sample.is_null() {
                if let Some(error) = self.failure() {
                    return Err(error);
                }
                return match (gst.gst_app_sink_is_eos)(self.sink.ptr()) {
                    0 => Ok(None),
                    _ => Err(Error::NoMicrophone),
                };
            }
            let buffer = (gst.gst_sample_get_buffer)(sample);
            let size = match buffer.is_null() {
                true => 0,
                false => (gst.gst_buffer_get_size)(buffer),
            };
            self.bytes.resize(size, 0);
            if size > 0 {
                let read =
                    (gst.gst_buffer_extract)(buffer, 0, self.bytes.as_mut_ptr().cast(), size);
                self.bytes.truncate(read);
            }
            let (mut rate, mut channels) = (0, 0);
            let caps = (gst.gst_sample_get_caps)(sample);
            if !caps.is_null() {
                let shape = (gst.gst_caps_get_structure)(caps, 0);
                (gst.gst_structure_get_int)(shape, c"rate".as_ptr(), &mut rate);
                (gst.gst_structure_get_int)(shape, c"channels".as_ptr(), &mut channels);
            }
            (gst.gst_mini_object_unref)(sample);
            (rate, channels)
        };
        match (u32::try_from(shape.0), u16::try_from(shape.1)) {
            (Ok(rate @ 1..), Ok(channels @ 1..)) => Ok(Some((rate, channels))),
            _ => Err(Error::Os("the microphone's sound has no shape".into())),
        }
    }

    /// Feeds the sound on, until `stopped`'s sender goes or the sound ends.
    pub(crate) fn run(mut self, stopped: &Receiver<()>) {
        while stopped.try_recv() == Err(TryRecvError::Empty) {
            match self.pull() {
                Ok(Some(_)) => {
                    if let Some(feed) = &mut self.feed {
                        feed.push(samples(&self.bytes));
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    self.state.fail(error);
                    return;
                }
            }
        }
    }
}

fn samples(bytes: &[u8]) -> impl Iterator<Item = f32> {
    bytes
        .as_chunks()
        .0
        .iter()
        .map(|four| f32::from_le_bytes(*four))
}
