//! Android: the kinds are Kotlin, behind one `Host` object (android/kotlin/…/Runtime.kt), called over JNI: once per
//! batch and once per measure, the bytes lent as direct buffers. How it fits together: docs/inlay-android.md.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::NonNull;

use parallax::android::{
    jni::{
        JNIEnv, JavaVM, NativeMethod, errors,
        objects::{GlobalRef, JByteArray, JByteBuffer, JClass, JIntArray, JObject, JValue},
        sys::{jint, jlong},
    },
    jni_helpers::framed,
    with_activity, with_application,
};
use parallax::gpui::{App, Pixels, Size, Window, px, size};

use crate::Error;
use crate::host::{Message, SizeLimits};
use crate::kind::InlayKindSpec;
use crate::wire::{InlayId, Sent};

/// The Kotlin class, by its binary name.
const CLASS: &str = "io.github.xuckless.parallax.inlay.Host";

type Events = async_channel::Sender<Message>;

pub(crate) struct Host {
    events: Events,
    /// Made on first use, when a window (and so an Activity) exists. `None`: the app has no Kotlin of ours.
    kotlin: OnceCell<Option<Kotlin>>,
    /// InlayKind → whether the app has its class.
    kinds: RefCell<HashMap<&'static str, bool>>,
    /// The views handed out, until Kotlin destroys them.
    views: RefCell<HashMap<InlayId, GlobalRef>>,
}

struct Kotlin {
    vm: JavaVM,
    host: GlobalRef,
}

impl Kotlin {
    /// Loads `Host`, binds its native, makes the one instance.
    fn bind(events: &Events) -> Result<Self, String> {
        // Never freed: a Kotlin object may emit, from any thread, until the process ends.
        let engine = Box::into_raw(Box::new(events.clone())) as jlong;
        with_application(|env, application| {
            framed(env, |env| {
                // The app's class loader: JNI's FindClass from a native frame sees only the system classes.
                let loader = env
                    .call_method(
                        application,
                        "getClassLoader",
                        "()Ljava/lang/ClassLoader;",
                        &[],
                    )?
                    .l()?;
                let name = env.new_string(CLASS)?;
                let class = JClass::from(
                    env.call_method(
                        &loader,
                        "loadClass",
                        "(Ljava/lang/String;)Ljava/lang/Class;",
                        &[JValue::Object(&name)],
                    )?
                    .l()?,
                );
                // RegisterNatives, because a plugin rlib's `#[no_mangle]` symbols may be dropped from the app's library.
                env.register_native_methods(
                    &class,
                    &[NativeMethod {
                        name: "nativeEmit".into(),
                        sig: "(JIII[B)V".into(),
                        fn_ptr: emit as *mut c_void,
                    }],
                )?;
                let host = env.new_object(
                    &class,
                    "(JLandroid/content/Context;)V",
                    &[JValue::Long(engine), JValue::Object(application)],
                )?;
                Ok(Self {
                    vm: env.get_java_vm()?,
                    host: env.new_global_ref(host)?,
                })
            })
        })
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
    }

    /// `f` with the main thread's env, in a local frame that clears a Java exception.
    fn call<T>(
        &self,
        f: impl FnOnce(&mut JNIEnv, &JObject) -> errors::Result<T>,
    ) -> errors::Result<T> {
        framed(&mut self.vm.get_env()?, |env| f(env, self.host.as_obj()))
    }
}

impl Host {
    pub fn new(events: Events) -> Self {
        Self {
            events,
            kotlin: OnceCell::new(),
            kinds: RefCell::default(),
            views: RefCell::default(),
        }
    }

    fn kotlin(&self) -> Option<&Kotlin> {
        self.kotlin
            .get_or_init(|| match Kotlin::bind(&self.events) {
                Ok(kotlin) => Some(kotlin),
                Err(error) => {
                    log::warn!("inlay: no Kotlin host ({error}): every inlay is its fallback");
                    None
                }
            })
            .as_ref()
    }

    pub fn supports(&self, spec: &InlayKindSpec) -> bool {
        if let Some(known) = self.kinds.borrow().get(spec.name) {
            return *known;
        }
        let supported = spec
            .android_class
            .zip(self.kotlin())
            .is_some_and(|(class, kotlin)| {
                kotlin
                    .call(|env, host| {
                        let class = env.new_string(class)?;
                        env.call_method(
                            host,
                            "supports",
                            "(Ljava/lang/String;)Z",
                            &[JValue::Object(&class)],
                        )?
                        .z()
                    })
                    .unwrap_or_else(|error| {
                        log::error!("inlay: {}: {error}", spec.name);
                        false
                    })
            });
        self.kinds.borrow_mut().insert(spec.name, supported);
        supported
    }

    pub fn create(
        &self,
        spec: &InlayKindSpec,
        id: InlayId,
        generation: u32,
        window: &mut Window,
        _: &mut App,
    ) -> Result<Option<NonNull<c_void>>, Error> {
        let (class, kotlin) = spec
            .android_class
            .zip(self.kotlin())
            .filter(|_| self.supports(spec))
            .ok_or(Error::NotSupportedOnThisTarget(spec.name))?;
        let failed = |why: String| Error::CreationFailed(spec.name, why);
        let view = with_activity(window, |env, activity| {
            framed(env, |env| {
                let class = env.new_string(class)?;
                let view = env
                    .call_method(
                        &kotlin.host,
                        "create",
                        "(Ljava/lang/String;IILandroid/app/Activity;)Landroid/view/View;",
                        &[
                            JValue::Object(&class),
                            JValue::Int(id as jint),
                            JValue::Int(generation as jint),
                            JValue::Object(activity),
                        ],
                    )?
                    .l()?;
                (!view.is_null())
                    .then(|| env.new_global_ref(view))
                    .transpose()
            })
        })
        .map_err(|error| failed(error.to_string()))?
        .map_err(|error| failed(error.to_string()))?;
        let Some(view) = view else {
            return Ok(None);
        };
        self.views.borrow_mut().insert(id, view);
        Ok(self.raw(id))
    }

    pub fn apply(&self, batch: &[u8]) {
        let Some(kotlin) = self.kotlin() else {
            return;
        };
        let destroyed = kotlin.call(|env, host| {
            let batch = lend(env, batch)?;
            let ids = JIntArray::from(
                env.call_method(
                    host,
                    "apply",
                    "(Ljava/nio/ByteBuffer;)[I",
                    &[JValue::Object(&batch)],
                )?
                .l()?,
            );
            if ids.is_null() {
                return Ok(Vec::new());
            }
            let mut destroyed = vec![0; env.get_array_length(&ids)? as usize];
            env.get_int_array_region(&ids, 0, &mut destroyed)?;
            Ok(destroyed)
        });
        match destroyed {
            Ok(ids) => {
                let mut views = self.views.borrow_mut();
                for id in ids {
                    views.remove(&(id as InlayId));
                }
            }
            Err(error) => log::error!("inlay: a batch failed: {error}"),
        }
    }

    pub fn measure(
        &self,
        spec: &InlayKindSpec,
        props: &[u8],
        limit: SizeLimits,
        window: &mut Window,
    ) -> Option<Size<Pixels>> {
        let (class, kotlin) = spec.android_class.zip(self.kotlin())?;
        // Views count device pixels, the engine logical ones.
        let scale = window.scale_factor();
        let device = |length: Option<Pixels>| {
            length.map_or(-1, |length| (length.as_f32() * scale).round() as jint)
        };
        let measured = with_activity(window, |env, activity| {
            framed(env, |env| {
                let class = env.new_string(class)?;
                let props = lend(env, props)?;
                env.call_method(
                    &kotlin.host,
                    "measure",
                    "(Ljava/lang/String;Ljava/nio/ByteBuffer;IILandroid/app/Activity;)J",
                    &[
                        JValue::Object(&class),
                        JValue::Object(&props),
                        JValue::Int(device(limit.width)),
                        JValue::Int(device(limit.height)),
                        JValue::Object(activity),
                    ],
                )?
                .j()
            })
        });
        let logical = |device: jlong| px(device as f32 / scale);
        match measured {
            Ok(Ok(packed)) => Some(size(logical(packed >> 32), logical(packed & 0xffff_ffff))),
            Ok(Err(error)) => {
                log::error!("inlay: measuring a {}: {error}", spec.name);
                None
            }
            Err(error) => {
                log::error!("inlay: measuring a {}: {error}", spec.name);
                None
            }
        }
    }

    /// The View, as a JNI global reference good until the inlay is destroyed.
    pub fn raw(&self, id: InlayId) -> Option<NonNull<c_void>> {
        NonNull::new(self.views.borrow().get(&id)?.as_raw().cast())
    }
}

/// `bytes` as a direct `ByteBuffer`, for the length of one call: Kotlin's `WireReader` copies every value out of it.
fn lend<'local>(env: &mut JNIEnv<'local>, bytes: &[u8]) -> errors::Result<JByteBuffer<'local>> {
    // SAFETY: the bytes outlive the call the buffer is made for, which keeps no reader and, through a read-only view,
    // writes nothing (Wire.kt `WireReader`).
    unsafe { env.new_direct_byte_buffer(bytes.as_ptr().cast_mut(), bytes.len()) }
}

/// `Host.nativeEmit`: an event, on whatever thread it happened.
extern "system" fn emit(
    env: JNIEnv,
    _: JObject,
    engine: jlong,
    id: jint,
    generation: jint,
    index: jint,
    bytes: JByteArray,
) {
    // SAFETY: `engine` is the sender `Kotlin::bind` leaked for this; a Sender is Sync.
    let events = unsafe { &*(engine as *const Events) };
    match env.convert_byte_array(&bytes) {
        Ok(bytes) => {
            let sent = Sent {
                id: id as InlayId,
                generation: generation as u32,
                index: index as u16,
                bytes,
            };
            // Closed: the app is quitting, and nobody is left to hear it.
            events.try_send(Message::Event(sent)).ok();
        }
        Err(error) => log::error!("inlay: an event's bytes: {error}"),
    }
}
