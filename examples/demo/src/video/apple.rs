//! iOS and macOS: AVFoundation's own player (docs/native-view-apple.md). An `AVQueuePlayer` looped by an
//! `AVPlayerLooper` plays one progressive MP4 from the bundle: the first of AV1, HEVC, H.264 that VideoToolbox decodes
//! in hardware (`VTIsHardwareDecodeSupported`), H.264 otherwise; the data saver takes the lowest rung. Not the HLS
//! master: `AVPlayerLooper` never queues an HLS item (the player's `currentItem` stays nil), and AVFoundation's HLS
//! client wants a server, not a file URL.
//! The view is a `UIView` / `NSView` whose layer is an `AVPlayerLayer`, filled aspect-fill like X's tiles. On iOS the
//! audio session is ambient while muted (the person's music keeps playing) and playback once the sound is on.

use std::ffi::{CStr, CString, c_char};
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::OnceLock;

use objc2::encode::{Encode, Encoding};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, ClassBuilder, Sel};
use objc2::{msg_send, sel};
use parallax::gpui::{App, NativeView, Window, rgb};

use super::ladder::{CODECS, Codec};
use super::{Error, Progress, Want, asset};

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {}

#[link(name = "VideoToolbox", kind = "framework")]
unsafe extern "C" {
    /// `codec` is a `CMVideoCodecType`, the four-character code our CODECS rows start with.
    fn VTIsHardwareDecodeSupported(codec: u32) -> bool;
}

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMTimeGetSeconds(time: CmTime) -> f64;
}

/// Core Media's `CMTime`.
#[repr(C)]
#[derive(Clone, Copy)]
struct CmTime {
    value: i64,
    timescale: i32,
    flags: u32,
    epoch: i64,
}

// SAFETY: Matches CoreMedia's `CMTime`, an anonymous struct of int64, int32, uint32, int64 (`{?=qiIq}`).
unsafe impl Encode for CmTime {
    const ENCODING: Encoding = Encoding::Struct(
        "?",
        &[i64::ENCODING, i32::ENCODING, u32::ENCODING, i64::ENCODING],
    );
}

#[cfg(target_os = "macos")]
const SUPERCLASS: &CStr = c"NSView";
#[cfg(target_os = "ios")]
const SUPERCLASS: &CStr = c"UIView";

/// iOS's audio session category per sound state: (muted, `AVAudioSessionCategory…` value). Ambient mixes with the
/// person's music and obeys the silent switch, as a muted feed should; playback is what X switches to with sound on.
#[cfg(target_os = "ios")]
const AUDIO_SESSION: [(bool, &str); 2] = [
    (true, "AVAudioSessionCategoryAmbient"),
    (false, "AVAudioSessionCategoryPlayback"),
];

pub struct Native {
    view: NativeView,
    player: Retained<AnyObject>,
    /// Kept: the looper stops looping when released.
    looper: Retained<AnyObject>,
    layer: Retained<AnyObject>,
    /// Kept: `NativeView` holds the view only while it lives, this keeps it until the player is gone too.
    _host: Retained<AnyObject>,
}

fn class(name: &CStr) -> Result<&'static AnyClass, Error> {
    AnyClass::get(name).ok_or_else(|| Error::Platform(format!("no class {name:?}")))
}

fn ns_string(text: &str) -> Result<Retained<AnyObject>, Error> {
    let text = CString::new(text).map_err(|error| Error::Platform(error.to_string()))?;
    let string = class(c"NSString")?;
    // SAFETY: `stringWithUTF8String:` copies a NUL-terminated UTF-8 string that lives through the call.
    let made: Option<Retained<AnyObject>> =
        unsafe { msg_send![string, stringWithUTF8String: text.as_ptr()] };
    made.ok_or_else(|| Error::Platform("NSString refused the text".into()))
}

/// The view class whose layer is an `AVPlayerLayer`: `+layerClass` on iOS, `-makeBackingLayer` on macOS.
fn view_class() -> Result<&'static AnyClass, Error> {
    static CLASS: OnceLock<Option<&'static AnyClass>> = OnceLock::new();
    let made = CLASS.get_or_init(|| {
        let superclass = AnyClass::get(SUPERCLASS)?;
        let mut builder = ClassBuilder::new(c"ParaphraseVideoView", superclass)?;
        // SAFETY: Each function matches its selector's signature.
        unsafe {
            #[cfg(target_os = "ios")]
            builder.add_class_method(sel!(layerClass), layer_class as extern "C" fn(_, _) -> _);
            #[cfg(target_os = "macos")]
            builder.add_method(
                sel!(makeBackingLayer),
                make_backing_layer as extern "C" fn(_, _) -> _,
            );
        }
        Some(builder.register())
    });
    made.ok_or_else(|| Error::Platform("cannot make the video view class".into()))
}

#[cfg(target_os = "ios")]
extern "C" fn layer_class(_: &AnyClass, _: Sel) -> *const AnyClass {
    AnyClass::get(c"AVPlayerLayer").map_or(std::ptr::null(), |class| class as *const AnyClass)
}

#[cfg(target_os = "macos")]
extern "C" fn make_backing_layer(_: &AnyObject, _: Sel) -> *mut AnyObject {
    let Some(class) = AnyClass::get(c"AVPlayerLayer") else {
        return std::ptr::null_mut();
    };
    // SAFETY: `+[AVPlayerLayer layer]` makes a layer; returned at +0 (autoreleased) as AppKit expects of a getter.
    unsafe {
        let layer: Option<Retained<AnyObject>> = msg_send![class, layer];
        layer.map_or(std::ptr::null_mut(), Retained::autorelease_return)
    }
}

impl Native {
    pub fn new(
        want: Want,
        muted: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<Native, Error> {
        let codec = CODECS
            .iter()
            // SAFETY: a plain C query taking a four-character code by value.
            .find(|(fourcc, _, _)| unsafe { VTIsHardwareDecodeSupported(four_cc(fourcc)) })
            .map_or(Codec::H264, |(_, codec, _)| *codec);
        let rung = want
            .rung(codec)
            .ok_or(Error::Unsupported("no rung for the device's codec"))?;
        log::info!("paraphrase: video: {}", rung.name);
        let path = asset(&rung.file());
        if !path.is_file() {
            return Err(Error::Platform(format!(
                "{} is not in the bundle",
                path.display()
            )));
        }
        let path = ns_string(&path.to_string_lossy())?;
        let failed = |what: &str| Error::Platform(format!("AVFoundation made no {what}"));
        // SAFETY: Foundation and AVFoundation classes, messaged on the main thread with arguments of the types their
        // selectors take; every object is retained while used.
        let (player, looper, view, layer) = unsafe {
            let url: Option<Retained<AnyObject>> =
                msg_send![class(c"NSURL")?, fileURLWithPath: &*path];
            let url = url.ok_or_else(|| failed("URL"))?;
            let item: Option<Retained<AnyObject>> =
                msg_send![class(c"AVPlayerItem")?, playerItemWithURL: &*url];
            let item = item.ok_or_else(|| failed("player item"))?;
            let player: Option<Retained<AnyObject>> = msg_send![class(c"AVQueuePlayer")?, new];
            let player = player.ok_or_else(|| failed("player"))?;
            let _: () = msg_send![&*player, setMuted: muted];
            let looper: Option<Retained<AnyObject>> = msg_send![
                class(c"AVPlayerLooper")?,
                playerLooperWithPlayer: &*player,
                templateItem: &*item
            ];
            let looper = looper.ok_or_else(|| failed("looper"))?;
            let view: Option<Retained<AnyObject>> = msg_send![view_class()?, new];
            let view = view.ok_or_else(|| failed("view"))?;
            #[cfg(target_os = "macos")]
            let _: () = msg_send![&*view, setWantsLayer: true];
            let layer: Option<Retained<AnyObject>> = msg_send![&*view, layer];
            let layer = layer.ok_or_else(|| failed("player layer"))?;
            let _: () = msg_send![&*layer, setPlayer: &*player];
            // The constant's value is its own name.
            let gravity = ns_string("AVLayerVideoGravityResizeAspectFill")?;
            let _: () = msg_send![&*layer, setVideoGravity: &*gravity];
            (player, looper, view, layer)
        };
        audio_session(muted);
        // SAFETY: `view` is a live, parentless NSView / UIView, on the main thread.
        let native_view = unsafe { NativeView::new(NonNull::from(&*view).cast(), window, cx) }
            .map_err(|error| Error::Platform(format!("{error:#}")))?;
        native_view.set_background(rgb(0x000000), cx);
        Ok(Native {
            view: native_view,
            player,
            looper,
            layer,
            _host: view,
        })
    }

    pub fn view(&self) -> &NativeView {
        &self.view
    }

    pub fn play(&self, playing: bool) {
        // SAFETY: `player` is a live AVQueuePlayer, on the main thread.
        let _: () = unsafe {
            match playing {
                true => msg_send![&*self.player, play],
                false => msg_send![&*self.player, pause],
            }
        };
    }

    pub fn set_muted(&self, muted: bool) {
        audio_session(muted);
        // SAFETY: `player` is a live AVQueuePlayer, on the main thread.
        let _: () = unsafe { msg_send![&*self.player, setMuted: muted] };
    }

    pub fn progress(&self) -> Progress {
        // SAFETY: a live AVQueuePlayer and its AVPlayerLayer, on the main thread; `currentTime` returns a CMTime by
        // value.
        unsafe {
            let time: CmTime = msg_send![&*self.player, currentTime];
            let ready: bool = msg_send![&*self.layer, isReadyForDisplay];
            let at = CMTimeGetSeconds(time);
            Progress {
                ready,
                at: if at.is_finite() { at as f32 } else { 0. },
            }
        }
    }
}

impl Drop for Native {
    /// Frees the playback: the looper stops and the player lets its decoder go.
    fn drop(&mut self) {
        // SAFETY: live AVPlayerLooper and AVQueuePlayer, on the main thread.
        unsafe {
            let _: () = msg_send![&*self.looper, disableLooping];
            let _: () = msg_send![&*self.player, pause];
        }
    }
}

/// `"av01"` as a `CMVideoCodecType` (big-endian bytes, as `'av01'` reads in C).
fn four_cc(code: &str) -> u32 {
    code.bytes()
        .fold(0, |value, byte| value << 8 | u32::from(byte))
}

#[cfg(target_os = "ios")]
fn audio_session(muted: bool) {
    let Some((_, category)) = AUDIO_SESSION.iter().find(|(m, _)| *m == muted) else {
        return;
    };
    let set = || -> Result<(), Error> {
        let category = ns_string(category)?;
        // SAFETY: AVAudioSession's shared instance, a category string, a null error out-pointer; main thread.
        unsafe {
            let session: Option<Retained<AnyObject>> =
                msg_send![class(c"AVAudioSession")?, sharedInstance];
            let session = session.ok_or_else(|| Error::Platform("no audio session".into()))?;
            let _: bool = msg_send![
                &*session,
                setCategory: &*category,
                error: std::ptr::null_mut::<*mut AnyObject>()
            ];
        }
        Ok(())
    };
    if let Err(error) = set() {
        log::warn!("paraphrase: video: {error}");
    }
}

#[cfg(target_os = "macos")]
fn audio_session(_: bool) {}

/// `<bundle>/Resources/assets` (or the iOS bundle's `assets/`), where `cargo parallax` puts `app.assets`; else the
/// executable's `assets/` (an unbundled macOS run).
pub fn asset_root() -> Option<PathBuf> {
    // SAFETY: NSBundle's main bundle and its resource path, an NSString whose UTF-8 copy is read before it goes.
    let resources = unsafe {
        let bundle: Option<Retained<AnyObject>> =
            msg_send![AnyClass::get(c"NSBundle")?, mainBundle];
        let path: Option<Retained<AnyObject>> = msg_send![&*bundle?, resourcePath];
        let utf8: *const c_char = msg_send![&*path?, UTF8String];
        (!utf8.is_null())
            .then(|| PathBuf::from(CStr::from_ptr(utf8).to_string_lossy().into_owned()))
    };
    let exe = std::env::current_exe()
        .ok()?
        .parent()
        .map(|dir| dir.to_path_buf());
    resources
        .into_iter()
        .chain(exe)
        .map(|dir| dir.join("assets"))
        .find(|dir| dir.is_dir())
}
