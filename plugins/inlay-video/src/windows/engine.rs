//! A player's Media Engine, on a thread of its own in the multithreaded apartment: its calls can wait for Media
//! Foundation's workers, which its callbacks come from, so neither may hold up the app's main thread. Everything
//! reaches it as a [`Change`], its own events included, in order and without locks.
//!
//! Ported from microsoft/media-foundation samples/MediaEngineDCompWin32Sample/src/media/MediaEngineWrapper.cpp @
//! 3939189dd0d02df746f9011d8ec0380ba343083b. Copyright (c) Microsoft Corporation. MIT, see
//! third_party/media-foundation/LICENSE.

use std::os::windows::io::{FromRawHandle as _, OwnedHandle};
use std::sync::mpsc;
use std::time::Duration;

use parallax::gpui::SharedString;
use parallax_inlay::Emitter;
use parallax_inlay::value::Value;
use windows::Win32::Foundation::{HMODULE, RECT};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP,
};
use windows::Win32::Graphics::Direct3D10::ID3D10Multithread;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_FLAG, D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
    D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
};
use windows::Win32::Media::Audio::AudioCategory_Media;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::core::{BSTR, Error, Interface as _, Result, implement};

use crate::{PlayerStatus, PlayerTime, VideoSize};

/// `player`'s events, in the spec's order.
mod say {
    pub const STATUS: u16 = 0;
    pub const TIME: u16 = 1;
    pub const PLAYING: u16 = 2;
    pub const SIZED: u16 = 3;
    pub const FAILED: u16 = 4;
}

/// `player`'s props, in the spec's order.
mod bit {
    pub const SOURCE: u64 = 1;
    pub const PLAYING: u64 = 1 << 1;
    pub const HEADERS: u64 = 1 << 7;
    pub const DRM: u64 = 1 << 8;
    /// Muted, volume, rate, looped.
    pub const SOUND: u64 = 0b11_1100;
}

/// What the engine's thread hears.
pub enum Change {
    Props(u64, Box<crate::Player>),
    /// Seconds.
    Seek(f64),
    /// The picture's size, in device px.
    Size([u32; 2]),
    /// The person played or paused it from Windows' own media controls.
    Person(bool),
    /// The engine's own: what happened, and its two numbers.
    Happened(MF_MEDIA_ENGINE_EVENT, usize, u32),
    End,
}

/// What the main thread hears of the picture.
pub enum Notice {
    /// The engine's swap chain, and the video's size in its own pixels.
    Picture {
        swap_chain: OwnedHandle,
        size: [f64; 2],
    },
    /// A frame is in it.
    Drawn,
}

/// The main thread's handle. Dropping it ends the playback and the thread.
pub struct Engine(mpsc::Sender<Change>);

impl Engine {
    pub fn start(
        emitter: Emitter,
        notices: async_channel::Sender<Notice>,
    ) -> std::io::Result<Self> {
        let (to, changes) = mpsc::channel();
        let callbacks = to.clone();
        std::thread::Builder::new()
            .name("parallax-video".into())
            .spawn(move || {
                let said = emitter.clone();
                if let Err(error) = run(emitter, notices, callbacks, &changes) {
                    say(
                        &said,
                        say::FAILED,
                        &SharedString::from(format!("Media Foundation cannot start: {error}")),
                    );
                }
            })?;
        Ok(Self(to))
    }

    pub fn tell(&self, change: Change) {
        // The thread ended: it said why.
        self.0.send(change).ok();
    }

    pub fn sender(&self) -> mpsc::Sender<Change> {
        self.0.clone()
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.tell(Change::End);
    }
}

fn say(emitter: &Emitter, index: u16, value: &impl Value) {
    let mut bytes = Vec::new();
    value.put(&mut bytes);
    emitter.emit(index, bytes);
}

fn run(
    emitter: Emitter,
    notices: async_channel::Sender<Notice>,
    callbacks: mpsc::Sender<Change>,
    changes: &mpsc::Receiver<Change>,
) -> Result<()> {
    /// Undone in reverse when the thread ends, whatever ends it.
    struct Started(Option<()>);
    impl Drop for Started {
        fn drop(&mut self) {
            // SAFETY: each undoes the matching successful start, on the same thread, after everything made from them.
            unsafe {
                if self.0.is_some() {
                    MFShutdown().ok();
                }
                CoUninitialize();
            }
        }
    }
    // SAFETY: this thread's own apartment and Media Foundation, ended by `Started`.
    let mut started = unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        Started(None)
    };
    // SAFETY: as above.
    unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }?;
    started.0 = Some(());

    let mut thread = Thread::new(emitter, notices, callbacks)?;
    loop {
        let change = match thread.tick() {
            Some(every) => match changes.recv_timeout(every) {
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    thread.tell_time();
                    continue;
                }
                change => change.ok(),
            },
            None => changes.recv().ok(),
        };
        let done = match change {
            None | Some(Change::End) => break,
            Some(Change::Props(mask, props)) => thread.set(mask, *props),
            Some(Change::Seek(at)) => thread.seek(at),
            Some(Change::Size(size)) => thread.resize(size),
            Some(Change::Person(playing)) => thread.person(playing),
            Some(Change::Happened(event, code, result)) => thread.happened(event, code, result),
        };
        if let Err(error) = done {
            log::error!("inlay-video: {error}");
        }
    }
    // SAFETY: plain call on a live engine; its callbacks stop here.
    unsafe { thread.engine.Shutdown() }
}

struct Thread {
    emitter: Emitter,
    notices: async_channel::Sender<Notice>,
    engine: IMFMediaEngineEx,
    /// The engine's way to the GPU, and the token that lets this thread change it.
    devices: IMFDXGIDeviceManager,
    token: u32,
    props: crate::Player,
    size: [u32; 2],
    /// Where to go on once the media has loaded again after a lost GPU.
    resume: Option<f64>,
}

impl Thread {
    /// As the sample's `InitializeVideo` and `CreateMediaEngine`, with a device manager of the player's own (the sample
    /// shares the process's) and no media extension: the engine opens URLs and paths by itself.
    fn new(
        emitter: Emitter,
        notices: async_channel::Sender<Notice>,
        callbacks: mpsc::Sender<Change>,
    ) -> Result<Self> {
        let callback: IMFMediaEngineNotify = Callback(callbacks).into();
        // SAFETY: plain creation; the out pointers outlive their calls, and the attributes keep what they are given.
        unsafe {
            let (mut token, mut devices) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut devices)?;
            let devices = devices.ok_or_else(Error::empty)?;
            devices.ResetDevice(&create_device()?, token)?;

            let mut attributes = None;
            MFCreateAttributes(&mut attributes, 4)?;
            let attributes = attributes.ok_or_else(Error::empty)?;
            attributes.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &callback)?;
            attributes.SetGUID(
                &MF_MEDIA_ENGINE_BROWSER_COMPATIBILITY_MODE,
                &MF_MEDIA_ENGINE_BROWSER_COMPATIBILITY_MODE_IE_EDGE,
            )?;
            attributes.SetUINT32(
                &MF_MEDIA_ENGINE_AUDIO_CATEGORY,
                AudioCategory_Media.0 as u32,
            )?;
            attributes.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &devices)?;
            let factory: IMFMediaEngineClassFactory =
                CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let engine = factory.CreateInstance(0, &attributes)?.cast()?;
            Ok(Self {
                emitter,
                notices,
                engine,
                devices,
                token,
                props: crate::Player::new(""),
                size: [640, 480],
                resume: None,
            })
        }
    }

    fn say(&self, index: u16, value: &impl Value) {
        say(&self.emitter, index, value);
    }

    fn fail(&self, why: String) {
        self.say(say::FAILED, &SharedString::from(why));
    }

    fn set(&mut self, mask: u64, props: crate::Player) -> Result<()> {
        self.props = props;
        let props = &self.props;
        if mask & bit::DRM != 0 && props.drm.is_some() {
            self.fail("protected video is not supported on Windows yet".into());
        }
        if mask & bit::HEADERS != 0 && !props.headers.is_empty() {
            log::warn!("inlay-video: Media Foundation's engine sends no headers of the app's");
        }
        // SAFETY: plain calls on a live engine.
        unsafe {
            if mask & bit::SOUND != 0 {
                self.engine.SetMuted(props.muted)?;
                self.engine.SetVolume(props.volume.clamp(0., 1.))?;
                self.engine.SetLoop(props.looped)?;
                // A load starts again at the default rate.
                self.engine.SetDefaultPlaybackRate(props.rate)?;
                self.engine.SetPlaybackRate(props.rate)?;
            }
            if mask & bit::SOURCE != 0 {
                if props.source.is_empty() {
                    return self.engine.Pause();
                }
                self.resume = None;
                self.engine.SetSource(&BSTR::from(props.source.as_ref()))?;
            }
            if mask & (bit::SOURCE | bit::PLAYING) != 0 {
                self.play(props.playing)?;
            }
        }
        Ok(())
    }

    fn play(&self, playing: bool) -> Result<()> {
        // SAFETY: plain calls on a live engine.
        unsafe {
            match playing {
                // Before the media has loaded too: it starts when it can.
                true if !self.props.source.is_empty() => self.engine.Play(),
                true => Ok(()),
                false => self.engine.Pause(),
            }
        }
    }

    fn person(&mut self, playing: bool) -> Result<()> {
        self.props.playing = playing;
        self.say(say::PLAYING, &playing);
        self.play(playing)
    }

    fn seek(&self, at: f64) -> Result<()> {
        // SAFETY: plain call on a live engine.
        unsafe { self.engine.SetCurrentTime(at) }?;
        self.tell_time();
        Ok(())
    }

    /// As the sample's `OnWindowUpdate`.
    fn resize(&mut self, size: [u32; 2]) -> Result<()> {
        if self.size == size {
            return Ok(());
        }
        self.size = size;
        self.update_stream()
    }

    fn update_stream(&self) -> Result<()> {
        let to = RECT {
            left: 0,
            top: 0,
            right: self.size[0] as i32,
            bottom: self.size[1] as i32,
        };
        // SAFETY: plain call on a live engine; `to` outlives it.
        unsafe { self.engine.UpdateVideoStream(None, Some(&to), None) }
    }

    /// How long to wait for a change before `time` is due.
    fn tick(&self) -> Option<Duration> {
        // SAFETY: plain getters on a live engine.
        let moving = unsafe {
            !self.engine.IsPaused().as_bool()
                && !self.engine.IsEnded().as_bool()
                && self.engine.GetReadyState() as i32 > MF_MEDIA_ENGINE_READY_HAVE_CURRENT_DATA.0
        };
        // A frame at the least; `try_from` also refuses a NaN.
        (moving && self.props.time_every > 0.)
            .then(|| Duration::try_from_secs_f64(self.props.time_every.max(1. / 60.)).ok())
            .flatten()
    }

    fn tell_time(&self) {
        // SAFETY: plain getters on a live engine and the ranges it made.
        let time = unsafe {
            let at = self.engine.GetCurrentTime();
            let duration = self.engine.GetDuration();
            // The end of the buffered range `at` is in.
            let buffered = self.engine.GetBuffered().ok().and_then(|ranges| {
                (0..ranges.GetLength()).find_map(|index| {
                    let (start, end) = (ranges.GetStart(index).ok()?, ranges.GetEnd(index).ok()?);
                    (start <= at && at <= end).then_some(end)
                })
            });
            PlayerTime {
                at,
                // Infinite for a live stream, NaN before the media has loaded.
                duration: if duration.is_finite() { duration } else { 0. },
                buffered: buffered.unwrap_or(at),
            }
        };
        self.say(say::TIME, &time);
    }

    fn happened(&mut self, event: MF_MEDIA_ENGINE_EVENT, code: usize, result: u32) -> Result<()> {
        // What the app is told, where that is all there is to do. To add one: its row.
        const STATUSES: [(MF_MEDIA_ENGINE_EVENT, PlayerStatus); 6] = [
            (MF_MEDIA_ENGINE_EVENT_LOADSTART, PlayerStatus::Loading),
            (MF_MEDIA_ENGINE_EVENT_CANPLAY, PlayerStatus::Ready),
            (MF_MEDIA_ENGINE_EVENT_PLAYING, PlayerStatus::Ready),
            (MF_MEDIA_ENGINE_EVENT_WAITING, PlayerStatus::Buffering),
            (
                MF_MEDIA_ENGINE_EVENT_BUFFERINGSTARTED,
                PlayerStatus::Buffering,
            ),
            (MF_MEDIA_ENGINE_EVENT_ENDED, PlayerStatus::Ended),
        ];
        if let Some((_, status)) = STATUSES.iter().find(|(on, _)| *on == event) {
            self.say(say::STATUS, status);
        }
        match event {
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => self.loaded()?,
            MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY => {
                self.notices.try_send(Notice::Drawn).ok();
            }
            MF_MEDIA_ENGINE_EVENT_DURATIONCHANGE
            | MF_MEDIA_ENGINE_EVENT_SEEKED
            | MF_MEDIA_ENGINE_EVENT_ENDED => self.tell_time(),
            MF_MEDIA_ENGINE_EVENT_ERROR => {
                // `MF_MEDIA_ENGINE_ERR`, then the HRESULT behind it.
                const WHY: [&str; 6] = [
                    "an unknown error",
                    "loading was stopped",
                    "the network failed",
                    "the media could not be decoded",
                    "the source cannot be opened, or its format is not supported",
                    "the media is encrypted",
                ];
                let why = WHY.get(code).unwrap_or(&WHY[0]);
                self.fail(format!("{why} (0x{result:08x})"));
            }
            MF_MEDIA_ENGINE_EVENT_RESOURCELOST => self.recover()?,
            _ => {}
        }
        Ok(())
    }

    /// As the sample's `OnLoaded`: the engine presents into a DirectComposition swap chain of its own.
    fn loaded(&mut self) -> Result<()> {
        if let Some(at) = self.resume.take() {
            self.seek(at)?;
        }
        self.tell_time();
        // SAFETY: plain calls on a live engine; the out pointers outlive theirs.
        unsafe {
            if !self.engine.HasVideo().as_bool() {
                return Ok(());
            }
            let (mut width, mut height) = (0, 0);
            self.engine
                .GetNativeVideoSize(Some(&mut width), Some(&mut height))?;
            let (mut across, mut down) = (0, 0);
            self.engine
                .GetVideoAspectRatio(Some(&mut across), Some(&mut down))?;
            // Pixels that aren't square: the height stands.
            let width = match (across, down) {
                (0, _) | (_, 0) => f64::from(width),
                _ => f64::from(height) * f64::from(across) / f64::from(down),
            };
            let size = [width, f64::from(height)];
            self.say(
                say::SIZED,
                &VideoSize {
                    width: size[0],
                    height: size[1],
                },
            );
            self.engine.EnableWindowlessSwapchainMode(true)?;
            self.update_stream()?;
            let swap_chain = self.engine.GetVideoSwapchainHandle()?;
            // SAFETY: the engine made the handle for its caller, who closes it, as the sample's `unique_handle` does.
            let swap_chain = OwnedHandle::from_raw_handle(swap_chain.0);
            self.notices
                .try_send(Notice::Picture { swap_chain, size })
                .ok();
        }
        Ok(())
    }

    /// The GPU was lost: the engine needs another device and the media loaded again, and goes on where it was.
    fn recover(&mut self) -> Result<()> {
        // SAFETY: plain calls on a live engine and its device manager.
        unsafe {
            self.resume = Some(self.engine.GetCurrentTime());
            self.devices.ResetDevice(&create_device()?, self.token)?;
            self.engine.Load()?;
        }
        self.play(self.props.playing)
    }
}

/// Hands the engine's events, which come on Media Foundation's own threads, to this one: calling back into the engine
/// from them could deadlock.
#[implement(IMFMediaEngineNotify)]
struct Callback(mpsc::Sender<Change>);

impl IMFMediaEngineNotify_Impl for Callback_Impl {
    fn EventNotify(&self, event: u32, code: usize, result: u32) -> Result<()> {
        self.0
            .send(Change::Happened(
                MF_MEDIA_ENGINE_EVENT(event as i32),
                code,
                result,
            ))
            .ok();
        Ok(())
    }
}

/// A device that decodes video; a plain software one where the hardware has none (a virtual machine).
fn create_device() -> Result<ID3D11Device> {
    const KINDS: [(D3D_DRIVER_TYPE, D3D11_CREATE_DEVICE_FLAG); 2] = [
        (D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_VIDEO_SUPPORT),
        (D3D_DRIVER_TYPE_WARP, D3D11_CREATE_DEVICE_FLAG(0)),
    ];
    let mut refused = Error::empty();
    for (driver, flag) in KINDS {
        let mut device = None;
        // SAFETY: plain creation; the out pointer outlives the call. The engine uses the device from several threads.
        let made = unsafe {
            D3D11CreateDevice(
                None,
                driver,
                HMODULE::default(),
                flag | D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )
            .and_then(|()| device.ok_or_else(Error::empty))
            .and_then(|device| {
                let _ = device
                    .cast::<ID3D10Multithread>()?
                    .SetMultithreadProtected(true);
                Ok(device)
            })
        };
        match made {
            Ok(device) => return Ok(device),
            Err(error) => refused = error,
        }
    }
    Err(refused)
}
