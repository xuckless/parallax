//! Android (docs/native-view-android.md): a `MediaPlayer` drawing into a `SurfaceControl` that GPUI places under its
//! hole (API 29+; older Androids show the poster). The rung's codec is the first of AV1, HEVC, H.264 that the device
//! decodes in hardware (`MediaCodecList`), H.264 in software otherwise, as X's Android client picks. The file is
//! opened from the APK's `assets/` (AAPT stores `.mp4` uncompressed, so `openFd` maps it).

use std::path::PathBuf;
use std::ptr::NonNull;

use parallax::android::{
    self,
    jni::{
        self, JNIEnv, JavaVM,
        objects::{GlobalRef, JObject, JObjectArray, JValue},
    },
    jni_helpers::{framed, read_string_array},
};
use parallax::gpui::{App, NativeView, Window, rgb};

use super::ladder::{CODECS, Codec};
use super::{Error, Progress, Want, asset};

/// `SurfaceControl` and `Surface(SurfaceControl)` arrived in API 29.
const MIN_SDK: i32 = 29;
/// `MediaCodecList.REGULAR_CODECS`: codecs for ordinary playback.
const REGULAR_CODECS: i32 = 0;
/// `MediaPlayer.VIDEO_SCALING_MODE_SCALE_TO_FIT_WITH_CROPPING`: fill the tile, cropping, as the other targets do.
const SCALE_TO_FIT_WITH_CROPPING: i32 = 2;

pub struct Native {
    view: NativeView,
    vm: JavaVM,
    player: GlobalRef,
    control: GlobalRef,
    surface: GlobalRef,
}

fn jni_error(error: jni::errors::Error) -> Error {
    Error::Platform(error.to_string())
}

impl Native {
    pub fn new(
        want: Want,
        muted: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<Native, Error> {
        let made = android::with_activity(window, |env, activity| {
            framed(env, |env| {
                let sdk = env
                    .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
                    .i()?;
                if sdk < MIN_SDK {
                    return Ok(None);
                }
                let hardware = hardware_decoders(env)?;
                let codec = CODECS
                    .iter()
                    .find(|(_, _, mime)| hardware.iter().any(|m| m == mime))
                    .map_or(Codec::H264, |(_, codec, _)| *codec);
                let Some(rung) = want.rung(codec) else {
                    return Ok(None);
                };
                log::info!(
                    "paraphrase: video: {} (hardware decoders: {hardware:?})",
                    rung.name
                );
                let (player, control, surface) =
                    media_player(env, activity, &asset(&rung.file()), muted)?;
                Ok(Some((
                    env.new_global_ref(player)?,
                    env.new_global_ref(control)?,
                    env.new_global_ref(surface)?,
                    env.get_java_vm()?,
                )))
            })
        });
        let (player, control, surface, vm) = made
            .map_err(|error| Error::Platform(error.to_string()))?
            .map_err(jni_error)?
            .ok_or(Error::Unsupported(
                "Android before 10, or no rung for its codec",
            ))?;
        let pointer = NonNull::new(control.as_obj().as_raw().cast())
            .ok_or_else(|| Error::Platform("a null SurfaceControl".into()))?;
        // SAFETY: a live global reference to a SurfaceControl with a buffer, kept by `Native` as long as the view.
        let view = unsafe { NativeView::new(pointer, window, cx) }
            .map_err(|error| Error::Platform(format!("{error:#}")))?;
        view.set_background(rgb(0x000000), cx);
        Ok(Native {
            view,
            vm,
            player,
            control,
            surface,
        })
    }

    pub fn view(&self) -> &NativeView {
        &self.view
    }

    /// One call on the player; a failure is logged (the overlays keep showing what GPUI knows).
    fn call<T>(
        &self,
        f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<T>,
    ) -> Option<T> {
        let mut env = self
            .vm
            .attach_current_thread()
            .inspect_err(|error| log::warn!("paraphrase: video: {error}"))
            .ok()?;
        framed(&mut env, |env| f(env, self.player.as_obj()))
            .inspect_err(|error| log::warn!("paraphrase: video: {error}"))
            .ok()
    }

    pub fn play(&self, playing: bool) {
        let method = if playing { "start" } else { "pause" };
        self.call(|env, player| env.call_method(player, method, "()V", &[]).map(drop));
    }

    pub fn set_muted(&self, muted: bool) {
        let volume = if muted { 0. } else { 1. };
        self.call(|env, player| {
            env.call_method(
                player,
                "setVolume",
                "(FF)V",
                &[JValue::Float(volume), JValue::Float(volume)],
            )
            .map(drop)
        });
    }

    pub fn progress(&self) -> Progress {
        let at = self
            .call(|env, player| {
                env.call_method(player, "getCurrentPosition", "()I", &[])?
                    .i()
            })
            .unwrap_or(0);
        Progress {
            ready: at > 0,
            at: at as f32 / 1000.,
        }
    }
}

impl Drop for Native {
    /// Frees the decoder and the surface.
    fn drop(&mut self) {
        self.call(|env, player| {
            env.call_method(player, "release", "()V", &[])?;
            env.call_method(&self.surface, "release", "()V", &[])?;
            env.call_method(&self.control, "release", "()V", &[])
                .map(drop)
        });
    }
}

/// The MIME types the device decodes in hardware (`isHardwareAccelerated`, API 29).
fn hardware_decoders(env: &mut JNIEnv) -> jni::errors::Result<Vec<String>> {
    let list = env.new_object(
        "android/media/MediaCodecList",
        "(I)V",
        &[JValue::Int(REGULAR_CODECS)],
    )?;
    let infos: JObjectArray = env
        .call_method(
            &list,
            "getCodecInfos",
            "()[Landroid/media/MediaCodecInfo;",
            &[],
        )?
        .l()?
        .into();
    let mut mimes = Vec::new();
    for index in 0..env.get_array_length(&infos)? {
        framed(env, |env| {
            let info = env.get_object_array_element(&infos, index)?;
            let encoder = env.call_method(&info, "isEncoder", "()Z", &[])?.z()?;
            let hardware = env
                .call_method(&info, "isHardwareAccelerated", "()Z", &[])?
                .z()?;
            if hardware && !encoder {
                let types: JObjectArray = env
                    .call_method(&info, "getSupportedTypes", "()[Ljava/lang/String;", &[])?
                    .l()?
                    .into();
                mimes.extend(
                    read_string_array(env, &types)?
                        .into_iter()
                        .map(|mime| mime.to_ascii_lowercase()),
                );
            }
            Ok(())
        })?;
    }
    Ok(mimes)
}

/// A `SurfaceControl` with a buffer (GPUI sizes it to the tile), its `Surface`, and a prepared, looping
/// `MediaPlayer` drawing into it from the APK asset `path`.
fn media_player<'local>(
    env: &mut JNIEnv<'local>,
    activity: &JObject,
    path: &std::path::Path,
    muted: bool,
) -> jni::errors::Result<(JObject<'local>, JObject<'local>, JObject<'local>)> {
    let builder = env.new_object("android/view/SurfaceControl$Builder", "()V", &[])?;
    let returns_builder = |args: &str| format!("({args})Landroid/view/SurfaceControl$Builder;");
    let name = env.new_string("paraphrase video")?;
    env.call_method(
        &builder,
        "setName",
        returns_builder("Ljava/lang/String;"),
        &[JValue::Object(&name)],
    )?;
    // Any size: GPUI's frames give the buffer the tile's size.
    env.call_method(
        &builder,
        "setBufferSize",
        returns_builder("II"),
        &[JValue::Int(64), JValue::Int(80)],
    )?;
    let control = env
        .call_method(&builder, "build", "()Landroid/view/SurfaceControl;", &[])?
        .l()?;
    let surface = env.new_object(
        "android/view/Surface",
        "(Landroid/view/SurfaceControl;)V",
        &[JValue::Object(&control)],
    )?;

    let assets = env
        .call_method(
            activity,
            "getAssets",
            "()Landroid/content/res/AssetManager;",
            &[],
        )?
        .l()?;
    let path = env.new_string(path.to_string_lossy())?;
    let file = env
        .call_method(
            &assets,
            "openFd",
            "(Ljava/lang/String;)Landroid/content/res/AssetFileDescriptor;",
            &[JValue::Object(&path)],
        )?
        .l()?;
    let player = env.new_object("android/media/MediaPlayer", "()V", &[])?;
    env.call_method(
        &player,
        "setDataSource",
        "(Landroid/content/res/AssetFileDescriptor;)V",
        &[JValue::Object(&file)],
    )?;
    env.call_method(&file, "close", "()V", &[])?;
    env.call_method(
        &player,
        "setSurface",
        "(Landroid/view/Surface;)V",
        &[JValue::Object(&surface)],
    )?;
    env.call_method(&player, "setLooping", "(Z)V", &[JValue::Bool(1)])?;
    let volume = if muted { 0. } else { 1. };
    env.call_method(
        &player,
        "setVolume",
        "(FF)V",
        &[JValue::Float(volume), JValue::Float(volume)],
    )?;
    // A local file: preparing takes a few milliseconds, so it is done here rather than with a listener.
    env.call_method(&player, "prepare", "()V", &[])?;
    env.call_method(
        &player,
        "setVideoScalingMode",
        "(I)V",
        &[JValue::Int(SCALE_TO_FIT_WITH_CROPPING)],
    )?;
    Ok((player, control, surface))
}

/// The APK's `assets/` root: `AssetManager` paths have no prefix.
pub fn asset_root() -> Option<PathBuf> {
    Some(PathBuf::new())
}
