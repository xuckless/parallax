//! Long sounds on Media Foundation's Media Engine without video, short ones decoded by Media Foundation (lewton for OGG
//! Vorbis) and mixed by XAudio2.
//!
//! The engine's setup and events are ported from microsoft/media-foundation
//! samples/MediaEngineDCompWin32Sample/src/media/MediaEngineWrapper.cpp @ 3939189dd0d02df746f9011d8ec0380ba343083b.
//! Copyright (c) Microsoft Corporation. MIT, see third_party/media-foundation/LICENSE.

use std::ffi::c_void;
use std::io::Cursor;
use std::marker::PhantomData;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::Duration;

use lewton::inside_ogg::OggStreamReader;
use windows::Win32::Media::Audio::XAudio2::*;
use windows::Win32::Media::Audio::{AudioCategory_GameEffects, AudioCategory_Media, WAVEFORMATEX};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{BSTR, HRESULT, Interface as _, PCWSTR, implement};

use crate::desktop::{self, Heard, Order, Pcm, VOICES};
pub(crate) use crate::desktop::{Player, Short};
use crate::{AudioSource, Error};

/// `WAVE_FORMAT_IEEE_FLOAT`.
const FLOAT: u16 = 3;

fn os(error: windows::core::Error) -> Error {
    Error::Os(error.to_string())
}

/// COM and Media Foundation on this thread, until dropped.
struct MediaFoundation(PhantomData<*const ()>);

impl MediaFoundation {
    fn start() -> Result<Self, Error> {
        // SAFETY: plain starts, undone by `Drop` on this same thread, which the `!Send` marker keeps it on.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(os)?;
            MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(|error| {
                CoUninitialize();
                log::error!("audio-playback: no Media Foundation: {error}");
                Error::NotAvailable
            })?;
        }
        Ok(Self(PhantomData))
    }
}

impl Drop for MediaFoundation {
    fn drop(&mut self) {
        // SAFETY: undoes the two starts, in reverse.
        unsafe {
            MFShutdown().ok();
            CoUninitialize();
        }
    }
}

fn byte_stream(bytes: &[u8]) -> Result<IMFByteStream, Error> {
    if u32::try_from(bytes.len()).is_err() {
        return Err(Error::Os("a sound in memory ends at 4 GB".into()));
    }
    // SAFETY: the stream copies the bytes.
    let stream = unsafe { SHCreateMemStream(Some(bytes)) }
        .ok_or_else(|| Error::Os("no memory for the sound".into()))?;
    // SAFETY: a live stream, which the byte stream keeps.
    unsafe { MFCreateMFByteStreamOnStream(&stream) }.map_err(os)
}

/// Hands the engine's events, which come on Media Foundation's own threads, to the player's: calling back into the
/// engine from them could deadlock.
#[implement(IMFMediaEngineNotify)]
struct Callback {
    orders: Sender<Order>,
    network: bool,
}

impl IMFMediaEngineNotify_Impl for Callback_Impl {
    fn EventNotify(&self, event: u32, code: usize, result: u32) -> windows::core::Result<()> {
        let heard = match MF_MEDIA_ENGINE_EVENT(event as i32) {
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => Heard::Loaded,
            MF_MEDIA_ENGINE_EVENT_ENDED => Heard::Ended,
            MF_MEDIA_ENGINE_EVENT_WAITING | MF_MEDIA_ENGINE_EVENT_BUFFERINGSTARTED => {
                Heard::Stalled(true)
            }
            MF_MEDIA_ENGINE_EVENT_PLAYING | MF_MEDIA_ENGINE_EVENT_BUFFERINGENDED => {
                Heard::Stalled(false)
            }
            MF_MEDIA_ENGINE_EVENT_SEEKED | MF_MEDIA_ENGINE_EVENT_DURATIONCHANGE => Heard::Moved,
            MF_MEDIA_ENGINE_EVENT_ERROR => Heard::Failed(failure(code, result, self.network)),
            _ => return Ok(()),
        };
        // Failing: the player is gone.
        self.orders.send(Order::Heard(heard)).ok();
        Ok(())
    }
}

/// `MF_MEDIA_ENGINE_ERR` and the HRESULT behind it, as the app's error.
fn failure(code: usize, result: u32, network: bool) -> Error {
    let why = windows::core::Error::from(HRESULT(result as i32)).message();
    match code {
        2 => Error::Network(why),
        3 => Error::UnknownFormat,
        4 if !network => Error::UnknownFormat,
        4 => Error::Network(why),
        _ => Error::Os(format!("{why} (0x{result:08x})")),
    }
}

pub(crate) struct Engine {
    engine: IMFMediaEngineEx,
    _bytes: Option<IMFByteStream>,
    /// Last: the engine goes first.
    _media: MediaFoundation,
}

impl Drop for Engine {
    fn drop(&mut self) {
        // SAFETY: plain call on a live engine; its callbacks stop here.
        if let Err(error) = unsafe { self.engine.Shutdown() } {
            log::warn!("audio-playback: {error}");
        }
    }
}

impl desktop::Engine for Engine {
    const PAUSES_TO_BUFFER: bool = false;

    fn open(source: AudioSource, orders: Sender<Order>) -> Result<Self, Error> {
        if let AudioSource::File(path) = &source
            && !path.is_file()
        {
            return Err(Error::NotFound);
        }
        let media = MediaFoundation::start()?;
        let network = matches!(&source, AudioSource::Url(url) if !url.starts_with("file:"));
        let callback: IMFMediaEngineNotify = Callback { orders, network }.into();
        // SAFETY: plain creation; the out pointers outlive their calls, and the attributes keep what they are given.
        let engine: IMFMediaEngineEx = unsafe {
            let mut attributes = None;
            MFCreateAttributes(&mut attributes, 2).map_err(os)?;
            let attributes = attributes.ok_or(Error::NotAvailable)?;
            attributes
                .SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &callback)
                .map_err(os)?;
            attributes
                .SetUINT32(
                    &MF_MEDIA_ENGINE_AUDIO_CATEGORY,
                    AudioCategory_Media.0 as u32,
                )
                .map_err(os)?;
            let factory: IMFMediaEngineClassFactory =
                CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)
                    .map_err(os)?;
            factory
                .CreateInstance(MF_MEDIA_ENGINE_AUDIOONLY.0 as u32, &attributes)
                .map_err(os)?
                .cast()
                .map_err(os)?
        };
        let mut this = Self {
            engine,
            _bytes: None,
            _media: media,
        };
        // SAFETY: plain calls on a live engine; the byte stream is kept as long as the engine.
        unsafe {
            match source {
                AudioSource::Bytes(bytes) => {
                    let stream = byte_stream(&bytes)?;
                    // The address only hints at a type; the content says it.
                    this.engine
                        .SetSourceFromByteStream(&stream, &BSTR::from("sound"))
                        .map_err(os)?;
                    this._bytes = Some(stream);
                }
                AudioSource::File(path) => this
                    .engine
                    .SetSource(&BSTR::from(path.to_string_lossy().as_ref()))
                    .map_err(os)?,
                AudioSource::Url(url) => this
                    .engine
                    .SetSource(&BSTR::from(url.as_str()))
                    .map_err(os)?,
            }
        }
        Ok(this)
    }

    fn run(&mut self, playing: bool) -> Result<(), Error> {
        // SAFETY: plain calls on a live engine.
        unsafe {
            match playing {
                true => self.engine.Play(),
                false => self.engine.Pause(),
            }
        }
        .map_err(os)
    }

    fn seek(&mut self, to: Duration) -> Result<(), Error> {
        // SAFETY: plain call on a live engine.
        unsafe { self.engine.SetCurrentTime(to.as_secs_f64()) }.map_err(os)
    }

    fn set_speed(&mut self, speed: f32) -> Result<(), Error> {
        // SAFETY: plain calls on a live engine.
        unsafe {
            // A load starts again at the default rate.
            self.engine
                .SetDefaultPlaybackRate(speed.into())
                .and_then(|()| self.engine.SetPlaybackRate(speed.into()))
        }
        .map_err(os)
    }

    fn set_volume(&mut self, volume: f32) -> Result<(), Error> {
        // SAFETY: plain call on a live engine.
        unsafe { self.engine.SetVolume(volume.into()) }.map_err(os)
    }

    fn position(&self) -> Option<Duration> {
        // SAFETY: plain getter on a live engine.
        Duration::try_from_secs_f64(unsafe { self.engine.GetCurrentTime() }).ok()
    }

    fn duration(&self) -> Option<Duration> {
        // SAFETY: plain getter on a live engine. Infinite for a live stream, NaN before loading.
        Duration::try_from_secs_f64(unsafe { self.engine.GetDuration() })
            .ok()
            .filter(|duration| !duration.is_zero())
    }
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Pcm, Error> {
    match bytes.starts_with(b"OggS") {
        true => vorbis(bytes),
        false => media_foundation(bytes),
    }
}

fn vorbis(bytes: &[u8]) -> Result<Pcm, Error> {
    let unknown = |error| {
        log::warn!("audio-playback: {error}");
        Error::UnknownFormat
    };
    let mut reader = OggStreamReader::new(Cursor::new(bytes)).map_err(unknown)?;
    let mut samples = Vec::new();
    while let Some(packet) = reader.read_dec_packet_itl().map_err(unknown)? {
        samples.extend(packet.into_iter().map(|sample| f32::from(sample) / 32768.0));
    }
    Ok(Pcm {
        samples,
        rate: reader.ident_hdr.audio_sample_rate,
        channels: reader.ident_hdr.audio_channels.into(),
    })
}

/// WAV, MP3 and whatever else this Windows reads, as `f32` at the file's own rate.
fn media_foundation(bytes: &[u8]) -> Result<Pcm, Error> {
    let _media = MediaFoundation::start()?;
    let stream = byte_stream(bytes)?;
    let unknown = |error: windows::core::Error| {
        log::warn!("audio-playback: {error}");
        Error::UnknownFormat
    };
    let audio = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
    // SAFETY: a live byte stream and the reader and types made from it; out pointers outlive their calls; a locked
    // buffer is read for its length and unlocked.
    unsafe {
        let reader = MFCreateSourceReaderFromByteStream(&stream, None).map_err(unknown)?;
        let wanted = MFCreateMediaType().map_err(os)?;
        wanted
            .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)
            .map_err(os)?;
        wanted
            .SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)
            .map_err(os)?;
        reader
            .SetCurrentMediaType(audio, None, &wanted)
            .map_err(unknown)?;
        let given = reader.GetCurrentMediaType(audio).map_err(unknown)?;
        let rate = given
            .GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)
            .map_err(unknown)?;
        let channels = given
            .GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)
            .map_err(unknown)?;
        let channels = u16::try_from(channels).map_err(|_| Error::UnknownFormat)?;
        let mut samples = Vec::new();
        loop {
            let (mut flags, mut sample) = (0, None);
            reader
                .ReadSample(audio, 0, None, Some(&mut flags), None, Some(&mut sample))
                .map_err(unknown)?;
            if let Some(sample) = sample {
                let buffer = sample.ConvertToContiguousBuffer().map_err(os)?;
                let (mut data, mut length) = (std::ptr::null_mut(), 0);
                buffer
                    .Lock(&mut data, None, Some(&mut length))
                    .map_err(os)?;
                let read = std::slice::from_raw_parts(data, length as usize);
                samples.extend(
                    read.as_chunks()
                        .0
                        .iter()
                        .map(|four| f32::from_le_bytes(*four)),
                );
                buffer.Unlock().map_err(os)?;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
        }
        Ok(Pcm {
            samples,
            rate,
            channels,
        })
    }
}

// XAudio2 2.9, which Windows 10 and later have. Declared here: the `windows` crate only binds 2.8's library.
windows_core::link!("xaudio2_9.dll" "system" fn XAudio2Create(engine: *mut *mut c_void, flags: u32, processor: u32) -> HRESULT);

/// COM on the output's thread.
struct Com(PhantomData<*const ()>);

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: undoes `Output::open`'s start, on the same thread.
        unsafe { CoUninitialize() };
    }
}

struct Voice {
    source: IXAudio2SourceVoice,
    /// The voice reads these samples until it is destroyed.
    _sound: Arc<Pcm>,
}

impl Drop for Voice {
    fn drop(&mut self) {
        // SAFETY: made by the live engine and destroyed once; it reads no sample after this returns.
        unsafe { self.source.DestroyVoice() };
    }
}

pub(crate) struct Output {
    /// Fields drop in this order: voices, the engine with its mastering voice, COM.
    voices: Vec<Voice>,
    engine: IXAudio2,
    _com: Com,
}

impl desktop::Output for Output {
    const TICK: Duration = Duration::from_millis(100);

    fn open() -> Result<Self, Error> {
        let none = |error: windows::core::Error| {
            log::warn!("audio-playback: no sound output: {error}");
            Error::NoOutput
        };
        // SAFETY: plain creation; the out pointers outlive their calls, and the engine takes over the reference
        // `XAudio2Create` gives.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(os)?;
            let com = Com(PhantomData);
            let mut engine = std::ptr::null_mut();
            XAudio2Create(&mut engine, 0, XAUDIO2_DEFAULT_PROCESSOR)
                .ok()
                .map_err(none)?;
            let engine = IXAudio2::from_raw(engine);
            let mut master = None;
            engine
                .CreateMasteringVoice(
                    &mut master,
                    XAUDIO2_DEFAULT_CHANNELS,
                    XAUDIO2_DEFAULT_SAMPLERATE,
                    0,
                    PCWSTR::null(),
                    None,
                    AudioCategory_GameEffects,
                )
                .map_err(none)?;
            Ok(Self {
                voices: Vec::new(),
                engine,
                _com: com,
            })
        }
    }

    fn play(&mut self, sound: Arc<Pcm>, volume: f32) -> Result<(), Error> {
        if sound.samples.is_empty() {
            return Ok(());
        }
        let align = sound.channels * 4;
        let format = WAVEFORMATEX {
            wFormatTag: FLOAT,
            nChannels: sound.channels,
            nSamplesPerSec: sound.rate,
            nAvgBytesPerSec: sound.rate * u32::from(align),
            nBlockAlign: align,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        let buffer = XAUDIO2_BUFFER {
            Flags: XAUDIO2_END_OF_STREAM,
            AudioBytes: u32::try_from(sound.samples.len() * 4)
                .map_err(|_| Error::Os("a short sound ends at 4 GB".into()))?,
            pAudioData: sound.samples.as_ptr().cast(),
            ..Default::default()
        };
        if self.voices.len() >= VOICES {
            self.voices.remove(0);
        }
        let mut source = None;
        // SAFETY: a live engine; `format` outlives the call. The samples the buffer points at live in the `Voice`, which
        // destroys the voice before letting them go.
        unsafe {
            self.engine
                .CreateSourceVoice(
                    &mut source,
                    &format,
                    0,
                    XAUDIO2_DEFAULT_FREQ_RATIO,
                    None::<&IXAudio2VoiceCallback>,
                    None,
                    None,
                )
                .map_err(os)?;
            let voice = Voice {
                source: source.ok_or(Error::NoOutput)?,
                _sound: sound,
            };
            voice
                .source
                .SetVolume(volume, XAUDIO2_COMMIT_NOW)
                .map_err(os)?;
            voice.source.SubmitSourceBuffer(&buffer, None).map_err(os)?;
            voice.source.Start(0, XAUDIO2_COMMIT_NOW).map_err(os)?;
            self.voices.push(voice);
        }
        Ok(())
    }

    fn pump(&mut self) -> Result<bool, Error> {
        self.voices.retain(|voice| {
            let mut state = XAUDIO2_VOICE_STATE::default();
            // SAFETY: a live voice and a state to write.
            unsafe {
                voice
                    .source
                    .GetState(&mut state, XAUDIO2_VOICE_NOSAMPLESPLAYED)
            };
            state.BuffersQueued > 0
        });
        Ok(!self.voices.is_empty())
    }
}
