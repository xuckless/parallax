//! Android: `AudioPlayer` (Java, on Media3's ExoPlayer) and `ShortSound` (Java, on SoundPool).

use std::ffi::c_void;
use std::sync::Arc;
use std::time::Duration;

use futures_channel::oneshot;
use parallax::android::jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use parallax::android::jni::sys::{jint, jlong};
use parallax::android::jni::{JNIEnv, JavaVM, NativeMethod, errors};
use parallax::android::jni_helpers::{framed, load_class, optional_string};
use parallax::gpui::{App, Task};

use crate::types::Events;
use crate::{AudioSource, Error, PlayerEvent, PlayerOptions, PlayerState};

/// The classes, by their binary names.
const PLAYER: &str = "io.github.xuckless.parallax.audio.AudioPlayer";
const SHORT: &str = "io.github.xuckless.parallax.audio.ShortSound";

/// By the number AudioPlayer.java gives.
const STATES: [PlayerState; 7] = [
    PlayerState::Loading,
    PlayerState::Ready,
    PlayerState::Playing,
    PlayerState::Paused,
    PlayerState::Buffering,
    PlayerState::Ended,
    PlayerState::Failed,
];

/// What a ShortSound's load answers on.
type Loaded = oneshot::Sender<Result<(), Error>>;

fn os(error: impl ToString) -> Error {
    Error::Os(error.to_string())
}

/// An error by the name the Java side gives it.
fn named(name: &str, words: String) -> Error {
    match name {
        "NotFound" => Error::NotFound,
        "Network" => Error::Network(words),
        "UnknownFormat" => Error::UnknownFormat,
        "NoOutput" => Error::NoOutput,
        _ => Error::Os(words),
    }
}

/// A Java object of ours, released when dropped. The VM is kept so that a call costs no look for the Activity.
struct Java {
    vm: JavaVM,
    object: GlobalRef,
}

impl Java {
    /// Makes one of `class`, its natives bound, with the application's context.
    fn new(
        class: &str,
        natives: &[NativeMethod],
        make: impl for<'a> FnOnce(&mut JNIEnv<'a>, &JClass<'a>, &JObject) -> errors::Result<JObject<'a>>,
    ) -> Result<Self, Error> {
        parallax::android::with_application(|env, context| {
            framed(env, |env| {
                // Not FindClass: from a native frame it sees only the system classes.
                let class = load_class(env, context, class)?;
                // Bound with RegisterNatives: a plugin rlib's `#[no_mangle]` symbols may be dropped.
                env.register_native_methods(&class, natives)?;
                let object = make(env, &class, context)?;
                Ok(Java {
                    vm: env.get_java_vm()?,
                    object: env.new_global_ref(object)?,
                })
            })
        })
        .map_err(os)?
        .map_err(os)
    }

    fn with<T>(
        &self,
        f: impl FnOnce(&mut JNIEnv, &JObject) -> errors::Result<T>,
    ) -> Result<T, Error> {
        let mut env = self.vm.attach_current_thread().map_err(os)?;
        framed(&mut env, |env| f(env, self.object.as_obj())).map_err(os)
    }

    /// A method that answers nothing.
    fn run(&self, name: &str, signature: &str, arguments: &[JValue]) -> Result<(), Error> {
        self.with(|env, object| env.call_method(object, name, signature, arguments)?.v())
    }
}

impl Drop for Java {
    fn drop(&mut self) {
        // A VM that takes no call keeps the object; there is nobody to tell.
        self.run("release", "()V", &[]).ok();
    }
}

pub(crate) struct Player {
    java: Java,
}

impl Player {
    pub(crate) fn open(
        source: AudioSource,
        options: PlayerOptions,
        events: Events,
        _: &mut App,
    ) -> Task<Result<Self, Error>> {
        Task::ready(Self::make(source, options, events))
    }

    fn make(source: AudioSource, options: PlayerOptions, events: Events) -> Result<Self, Error> {
        let (location, bytes) = match source {
            // ExoPlayer's ByteArrayDataSource takes no empty array.
            AudioSource::Bytes(bytes) if bytes.is_empty() => return Err(Error::UnknownFormat),
            AudioSource::Bytes(bytes) => (None, Some(bytes)),
            AudioSource::File(path) => (
                Some(
                    path.into_os_string()
                        .into_string()
                        .map_err(|_| Error::NotFound)?,
                ),
                None,
            ),
            AudioSource::Url(url) => (Some(url), None),
        };
        let natives = [
            NativeMethod {
                name: "nativeEvent".into(),
                sig: "(JIJLjava/lang/String;Ljava/lang/String;)V".into(),
                fn_ptr: native_event as *mut c_void,
            },
            NativeMethod {
                name: "nativeClosed".into(),
                sig: "(J)V".into(),
                fn_ptr: native_closed as *mut c_void,
            },
        ];
        let java = Java::new(PLAYER, &natives, |env, class, context| {
            let location = optional_string(env, location.as_deref())?;
            let bytes = match &bytes {
                Some(bytes) => JObject::from(env.byte_array_from_slice(bytes)?),
                None => JObject::null(),
            };
            // Java's from here: it gives the pointer back to `native_closed` once, at release. Boxed last; a failed
            // constructor leaks it rather than risk freeing it twice.
            let events = Box::into_raw(Box::new(events)) as jlong;
            env.new_object(
                class,
                "(Landroid/content/Context;JLjava/lang/String;[BZZ)V",
                &[
                    JValue::Object(context),
                    JValue::Long(events),
                    JValue::Object(&location),
                    JValue::Object(&bytes),
                    JValue::Bool(options.play_in_background.into()),
                    JValue::Bool(options.mix_with_others.into()),
                ],
            )
        })?;
        Ok(Player { java })
    }

    pub(crate) fn play(&self) -> Result<(), Error> {
        self.java.run("play", "()V", &[])
    }

    pub(crate) fn pause(&self) -> Result<(), Error> {
        self.java.run("pause", "()V", &[])
    }

    pub(crate) fn stop(&self) -> Result<(), Error> {
        self.java.run("stop", "()V", &[])
    }

    pub(crate) fn seek(&self, to: Duration) -> Result<(), Error> {
        let to = jlong::try_from(to.as_millis()).unwrap_or(jlong::MAX);
        self.java.run("seek", "(J)V", &[JValue::Long(to)])
    }

    pub(crate) fn set_volume(&self, volume: f32) -> Result<(), Error> {
        // `max` first: it turns NaN into the bound.
        let volume = volume.max(0.).min(1.);
        self.java.run("setVolume", "(F)V", &[JValue::Float(volume)])
    }

    pub(crate) fn set_speed(&self, speed: f32) -> Result<(), Error> {
        let speed = speed.max(0.1).min(8.);
        self.java.run("setSpeed", "(F)V", &[JValue::Float(speed)])
    }

    pub(crate) fn set_looping(&self, looping: bool) -> Result<(), Error> {
        self.java
            .run("setLooping", "(Z)V", &[JValue::Bool(looping.into())])
    }

    pub(crate) fn position(&self) -> Duration {
        let at = self
            .java
            .with(|env, player| env.call_method(player, "position", "()J", &[])?.j());
        Duration::from_millis(at.ok().and_then(|at| at.try_into().ok()).unwrap_or(0))
    }

    pub(crate) fn duration(&self) -> Option<Duration> {
        let length = self
            .java
            .with(|env, player| env.call_method(player, "duration", "()J", &[])?.j());
        // -1 while unknown.
        length.ok()?.try_into().ok().map(Duration::from_millis)
    }

    pub(crate) fn state(&self) -> PlayerState {
        let state = self
            .java
            .with(|env, player| env.call_method(player, "state", "()I", &[])?.i());
        state
            .ok()
            .and_then(|state| STATES.get(usize::try_from(state).ok()?).copied())
            .unwrap_or(PlayerState::Failed)
    }
}

#[derive(Clone)]
pub(crate) struct Short {
    java: Arc<Java>,
}

impl Short {
    pub(crate) fn load(bytes: Arc<[u8]>, cx: &mut App) -> Task<Result<Self, Error>> {
        let (send, loaded) = oneshot::channel::<Result<(), Error>>();
        let natives = [NativeMethod {
            name: "nativeLoaded".into(),
            sig: "(JLjava/lang/String;Ljava/lang/String;)V".into(),
            fn_ptr: native_loaded as *mut c_void,
        }];
        let java = Java::new(SHORT, &natives, |env, class, context| {
            let bytes = env.byte_array_from_slice(&bytes)?;
            // Java gives it back to `native_loaded` once. A failed constructor leaks it, as in `Player::make`.
            let reply = Box::into_raw(Box::new(send)) as jlong;
            env.new_object(
                class,
                "(Landroid/content/Context;[BJ)V",
                &[
                    JValue::Object(context),
                    JValue::Object(&bytes),
                    JValue::Long(reply),
                ],
            )
        });
        let short = match java {
            Ok(java) => Short {
                java: Arc::new(java),
            },
            Err(error) => return Task::ready(Err(error)),
        };
        // A dropped task drops `short`, which releases the Java side and unloads.
        cx.spawn(async move |_| {
            loaded
                .await
                .unwrap_or(Err(Error::Os("the load never answered".into())))?;
            Ok(short)
        })
    }

    pub(crate) fn play(&self, volume: f32) -> Result<(), Error> {
        let volume = volume.max(0.).min(1.);
        let played = self.java.with(|env, sound| {
            env.call_method(sound, "play", "(F)Z", &[JValue::Float(volume)])?
                .z()
        })?;
        match played {
            true => Ok(()),
            false => Err(Error::Os("SoundPool did not play it".into())),
        }
    }
}

/// A Java string, empty for null or one that cannot be read.
fn text(env: &mut JNIEnv, text: &JString) -> String {
    match text.is_null() {
        true => String::new(),
        false => env.get_string(text).map(String::from).unwrap_or_default(),
    }
}

/// `nativeEvent`, its kinds as AudioPlayer.java numbers them.
extern "system" fn native_event(
    mut env: JNIEnv,
    _class: JClass,
    events: jlong,
    kind: jint,
    value: jlong,
    error: JString,
    words: JString,
) {
    // SAFETY: `make`'s pointer. Java sends no event after `nativeClosed`, and both are on the main thread.
    let events = unsafe { &*(events as *const Events) };
    let event = match kind {
        0 => usize::try_from(value)
            .ok()
            .and_then(|state| STATES.get(state).copied())
            .map(PlayerEvent::StateChanged),
        1 => u64::try_from(value)
            .ok()
            .map(|length| PlayerEvent::DurationKnown(Duration::from_millis(length))),
        2 => Some(PlayerEvent::Interrupted {
            may_resume: value != 0,
        }),
        3 => Some(PlayerEvent::OutputLost),
        4 => {
            let (name, words) = (text(&mut env, &error), text(&mut env, &words));
            Some(PlayerEvent::Failed(named(&name, words)))
        }
        _ => None,
    };
    if let Some(event) = event {
        // The player's owner may be gone already.
        events.unbounded_send(event).ok();
    }
}

/// `nativeClosed`: the last word of a player.
extern "system" fn native_closed(_env: JNIEnv, _class: JClass, events: jlong) {
    // SAFETY: `make`'s pointer, which Java gives back once, after its last event.
    drop(unsafe { Box::from_raw(events as *mut Events) });
}

/// `nativeLoaded`: a null `error` is success.
extern "system" fn native_loaded(
    mut env: JNIEnv,
    _class: JClass,
    reply: jlong,
    error: JString,
    words: JString,
) {
    // SAFETY: `load`'s pointer, which Java gives back once per sound.
    let send = unsafe { Box::from_raw(reply as *mut Loaded) };
    let answer = match error.is_null() {
        true => Ok(()),
        false => {
            let (name, words) = (text(&mut env, &error), text(&mut env, &words));
            Err(named(&name, words))
        }
    };
    // The task may be gone already.
    let _ = send.send(answer);
}
