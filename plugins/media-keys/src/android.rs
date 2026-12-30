//! Android: `MediaKeys` (Java), a media session, its notification and the playback service.

use std::ffi::c_void;
use std::marker::PhantomData;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use parallax::android::jni::objects::{JClass, JObject, JString, JValue};
use parallax::android::jni::sys::{jint, jlong};
use parallax::android::jni::{JNIEnv, NativeMethod, errors};
use parallax::android::jni_helpers::{framed, load_class, optional_string};

use crate::{Error, MediaControlsConfig, MediaKey, NowPlaying, Playback};

/// The class, by its binary name.
const CLASS: &str = "io.github.xuckless.parallax.mediakeys.MediaKeys";

/// Who hears Java's presses. Static because Java calls back with a session's number and nothing else.
struct Hearing {
    session: i64,
    on_key: Box<dyn Fn(MediaKey) + Send>,
}

static HEARING: Mutex<Option<Hearing>> = Mutex::new(None);
/// The last session's number: Java outlives any one `Backend`, so a number is never given twice.
static SESSIONS: AtomicI64 = AtomicI64::new(0);

pub(crate) struct Backend {
    session: i64,
    /// Java's side is main thread only.
    _main_thread: PhantomData<*const ()>,
}

/// Calls the class with the app's `Context`. It answers null, or why it could not.
fn java(
    f: impl for<'a> FnOnce(&mut JNIEnv<'a>, &JClass<'a>, &JObject) -> errors::Result<JObject<'a>>,
) -> Result<(), Error> {
    let answer = parallax::android::with_application(|env, context| {
        framed(env, |env| {
            let class = load_class(env, context, CLASS)?;
            let answer = f(env, &class, context)?;
            if answer.is_null() {
                return Ok(None);
            }
            env.get_string(&JString::from(answer))
                .map(|text| Some(String::from(text)))
        })
    })
    .map_err(Error::failed)?
    .map_err(Error::failed)?;
    match answer {
        None => Ok(()),
        Some(word) if word == "background" => Err(Error::NotAllowedInBackground),
        Some(words) => Err(Error::Failed(words)),
    }
}

fn millis(duration: Option<Duration>) -> jlong {
    duration.map_or(-1, |d| jlong::try_from(d.as_millis()).unwrap_or(jlong::MAX))
}

impl Backend {
    /// `on_key` is called on the main thread. A second set of controls takes the session over from the first.
    pub(crate) fn new(
        config: &MediaControlsConfig,
        _hwnd: Option<isize>,
        on_key: impl Fn(MediaKey) + Send + 'static,
    ) -> Result<Self, Error> {
        let session = SESSIONS.fetch_add(1, Ordering::Relaxed) + 1;
        java(|env, class, context| {
            // Bound with RegisterNatives: a plugin rlib's `#[no_mangle]` symbols may be dropped from the app's library.
            let natives = [NativeMethod {
                name: "nativeKey".into(),
                sig: "(JIJ)V".into(),
                fn_ptr: native_key as *mut c_void,
            }];
            env.register_native_methods(class, &natives)?;
            let tag = env.new_string(&config.app_id)?;
            let name = env.new_string(&config.display_name)?;
            let icon = optional_string(env, config.android_small_icon.as_deref())?;
            env.call_static_method(
                class,
                "create",
                "(Landroid/content/Context;JLjava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                &[
                    JValue::Object(context),
                    JValue::Long(session),
                    JValue::Object(&tag),
                    JValue::Object(&name),
                    JValue::Object(&icon),
                ],
            )?
            .l()
        })?;
        *HEARING
            .lock()
            .map_err(|_| Error::Failed("the key listener is poisoned".into()))? = Some(Hearing {
            session,
            on_key: Box::new(on_key),
        });
        Ok(Self {
            session,
            _main_thread: PhantomData,
        })
    }

    pub(crate) fn set_now_playing(&self, now: &NowPlaying) -> Result<(), Error> {
        java(|env, class, context| {
            let title = env.new_string(&now.title)?;
            let artist = env.new_string(&now.artist)?;
            let album = optional_string(env, now.album.as_deref())?;
            let cover = optional_string(env, now.cover_url.as_deref())?;
            env.call_static_method(
                class,
                "nowPlaying",
                "(Landroid/content/Context;JLjava/lang/String;Ljava/lang/String;Ljava/lang/String;JLjava/lang/String;)Ljava/lang/String;",
                &[
                    JValue::Object(context),
                    JValue::Long(self.session),
                    JValue::Object(&title),
                    JValue::Object(&artist),
                    JValue::Object(&album),
                    JValue::Long(millis(now.duration)),
                    JValue::Object(&cover),
                ],
            )?
            .l()
        })
    }

    pub(crate) fn set_playback(&self, playback: Playback) -> Result<(), Error> {
        // MediaKeys.java's STOPPED, PAUSED, PLAYING.
        let (state, position) = match playback {
            Playback::Stopped => (0, None),
            Playback::Paused { position } => (1, position),
            Playback::Playing { position } => (2, position),
        };
        java(|env, class, context| {
            env.call_static_method(
                class,
                "playback",
                "(Landroid/content/Context;JIJ)Ljava/lang/String;",
                &[
                    JValue::Object(context),
                    JValue::Long(self.session),
                    JValue::Int(state),
                    JValue::Long(millis(position)),
                ],
            )?
            .l()
        })
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        if let Ok(mut hearing) = HEARING.lock()
            && hearing.as_ref().is_some_and(|h| h.session == self.session)
        {
            *hearing = None;
        }
        // Nothing to tell if the app has no Context left.
        java(|env, class, context| {
            env.call_static_method(
                class,
                "release",
                "(Landroid/content/Context;J)Ljava/lang/String;",
                &[JValue::Object(context), JValue::Long(self.session)],
            )?
            .l()
        })
        .ok();
    }
}

/// `nativeKey`: MediaKeys.java's key numbers, with the position of a seek in milliseconds.
extern "system" fn native_key(
    _env: JNIEnv,
    _class: JClass,
    session: jlong,
    key: jint,
    position: jlong,
) {
    let key = match key {
        0 => MediaKey::Play,
        1 => MediaKey::Pause,
        2 => MediaKey::PlayPause,
        3 => MediaKey::Stop,
        4 => MediaKey::Next,
        5 => MediaKey::Previous,
        6 => MediaKey::SeekForward,
        7 => MediaKey::SeekBackward,
        8 => MediaKey::SeekTo(Duration::from_millis(position.max(0).unsigned_abs())),
        _ => return,
    };
    if let Ok(hearing) = HEARING.lock()
        && let Some(hearing) = hearing.as_ref().filter(|h| h.session == session)
    {
        (hearing.on_key)(key);
    }
}
