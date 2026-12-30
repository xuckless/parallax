//! The microphone through cpal: iPhone, Mac, Windows and Android.

use std::sync::Arc;
use std::sync::mpsc::Receiver;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use parallax_permissions::PermissionAnswer;

use crate::convert::{Feed, Format, Sink};
use crate::{Error, RecordingOptions, State};

/// The open microphone. Made, used and dropped on one thread.
pub(crate) struct Device {
    _stream: cpal::Stream,
}

impl Device {
    /// Opens the default microphone and starts it; `make` gives the sink for the sound's shape.
    pub(crate) fn start<T>(
        options: RecordingOptions,
        state: &Arc<State>,
        make: impl FnOnce(Format) -> Result<(Sink, T), Error>,
    ) -> Result<(Self, T), Error> {
        let (stream, kept) = start(options, state, make)?;
        Ok((Self { _stream: stream }, kept))
    }

    /// Until `stopped`'s sender goes. The sound comes on cpal's own thread.
    pub(crate) fn run(self, stopped: &Receiver<()>) {
        // Nothing is ever sent.
        let _ = stopped.recv();
    }
}

fn start<T>(
    options: RecordingOptions,
    state: &Arc<State>,
    make: impl FnOnce(Format) -> Result<(Sink, T), Error>,
) -> Result<(cpal::Stream, T), Error> {
    // The default device only: listing devices on Android needs `ndk_context`, which Parallax does not set.
    let device = cpal::default_host()
        .default_input_device()
        .ok_or(Error::NoMicrophone)?;
    let supported = device.default_input_config().map_err(from_cpal)?;
    let config = supported.config();
    let format = Format::new(options, config.sample_rate)?;
    let (sink, kept) = make(format)?;
    let feed = Feed::new(
        state.clone(),
        sink,
        config.channels,
        config.sample_rate,
        format,
    );
    let build = match supported.sample_format() {
        SampleFormat::I8 => input::<i8>,
        SampleFormat::I16 => input::<i16>,
        SampleFormat::I24 => input::<cpal::I24>,
        SampleFormat::I32 => input::<i32>,
        SampleFormat::I64 => input::<i64>,
        SampleFormat::U8 => input::<u8>,
        SampleFormat::U16 => input::<u16>,
        SampleFormat::U24 => input::<cpal::U24>,
        SampleFormat::U32 => input::<u32>,
        SampleFormat::U64 => input::<u64>,
        SampleFormat::F32 => input::<f32>,
        SampleFormat::F64 => input::<f64>,
        other => return Err(Error::Os(format!("the microphone speaks {other}"))),
    };
    let stream = build(&device, config, feed, state.clone()).map_err(from_cpal)?;
    stream.play().map_err(from_cpal)?;
    Ok((stream, kept))
}

fn input<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut feed: Feed,
    state: Arc<State>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    device.build_input_stream(
        config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            feed.push(data.iter().map(|&sample| f32::from_sample(sample)))
        },
        move |error: cpal::Error| {
            if ends(&error) {
                state.fail(from_cpal(error));
            }
        },
        None,
    )
}

/// Whether the stream is over after `error`.
fn ends(error: &cpal::Error) -> bool {
    use cpal::ErrorKind;
    match error.kind() {
        ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged => false,
        // iOS says this of every route and category change, our own included, and its unit plays on.
        ErrorKind::StreamInvalidated => {
            !(cfg!(target_os = "ios") && error.message() == Some("Audio route changed"))
        }
        _ => true,
    }
}

fn from_cpal(error: cpal::Error) -> Error {
    use cpal::ErrorKind;
    let words = error.to_string();
    match error.kind() {
        ErrorKind::DeviceNotAvailable | ErrorKind::HostUnavailable => Error::NoMicrophone,
        ErrorKind::DeviceBusy => Error::Busy,
        ErrorKind::PermissionDenied => Error::NotAllowed(PermissionAnswer::Blocked),
        // Windows' privacy setting: E_ACCESSDENIED, which cpal leaves in the words' error number.
        _ if cfg!(windows) && words.contains("-2147024891") => {
            Error::NotAllowed(PermissionAnswer::Blocked)
        }
        _ => Error::Os(words),
    }
}

/// Whether Windows lets the app open the microphone: the same opening as a recording's, never started.
#[cfg(windows)]
pub(crate) fn probe() -> Result<(), Error> {
    let Some(device) = cpal::default_host().default_input_device() else {
        return Err(Error::NoMicrophone);
    };
    let supported = device.default_input_config().map_err(from_cpal)?;
    device
        .build_input_stream_raw(
            supported.config(),
            supported.sample_format(),
            |_, _| {},
            |_| {},
            None,
        )
        .map(drop)
        .map_err(from_cpal)
}
