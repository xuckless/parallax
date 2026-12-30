//! Android: `Microphone` (Java) reads and asks for `RECORD_AUDIO`; the sound itself is cpal's AAudio.

use std::ffi::c_void;

use futures_channel::oneshot;
use parallax::android::jni::objects::{JClass, JObject, JString, JValue};
use parallax::android::jni::sys::{jboolean, jlong};
use parallax::android::jni::{JNIEnv, NativeMethod, errors};
use parallax::android::jni_helpers::framed;
use parallax::gpui::{App, Task, Window};
use parallax_permissions::PermissionAnswer;

use crate::Error;

/// The class, by its binary name.
const CLASS: &str = "io.github.xuckless.parallax.microphone.Microphone";

/// A native call's answer: a permission word, or what went wrong.
type Answer = oneshot::Sender<Result<String, String>>;

/// Nothing to set up around a recording.
pub(crate) struct Session;

pub(crate) fn session() -> Result<Session, Error> {
    Ok(Session)
}

pub(crate) fn permission(ask: bool, cx: &mut App) -> Task<Result<PermissionAnswer, Error>> {
    let window = cx.active_window().or_else(|| cx.windows().first().copied());
    cx.spawn(async move |cx| {
        let (send, answer) = oneshot::channel();
        // In a task of its own: the caller's window may be in the middle of an update.
        match window {
            Some(window) => window
                .update(cx, |_, window, _| call(ask, send, Some(window)))
                .map_err(|error| Error::Os(error.to_string()))??,
            None => call(ask, send, None)?,
        }
        let word = answer
            .await
            .map_err(|_| Error::Os("the call never answered".into()))?
            .map_err(Error::Os)?;
        PermissionAnswer::from_word(&word)
            .ok_or_else(|| Error::Os(format!("the OS answered {word:?}")))
    })
}

/// Calls Java with the window's Activity when there is a window, else the app's context.
fn call(ask: bool, send: Answer, window: Option<&Window>) -> Result<(), Error> {
    let run = |env: &mut JNIEnv, context: &JObject| {
        framed(env, |env| {
            let class = class(env, context)?;
            // Java's from here: it gives the pointer back to `native_answer` exactly once. Boxed last, so a failure
            // before the call drops `send` and the task hears the cancel. A failed call leaks the few bytes: Java may
            // have answered before it threw, and freeing them here could free them twice.
            let reply = Box::into_raw(Box::new(send)) as jlong;
            env.call_static_method(
                &class,
                "call",
                "(Landroid/content/Context;JZ)V",
                &[
                    JValue::Object(context),
                    JValue::Long(reply),
                    JValue::Bool(u8::from(ask)),
                ],
            )?
            .v()
        })
    };
    match window {
        Some(window) => parallax::android::with_activity(window, run),
        None => parallax::android::with_application(run),
    }
    .map_err(|error| Error::Os(error.to_string()))?
    .map_err(|error| Error::Os(error.to_string()))
}

/// The class, with its native bound.
fn class<'a>(env: &mut JNIEnv<'a>, context: &JObject) -> errors::Result<JClass<'a>> {
    // The app's class loader: JNI's FindClass from a native frame sees only the system classes.
    let loader = env
        .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let name = env.new_string(CLASS)?;
    let class = env
        .call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&name)],
        )?
        .l()?;
    let class = JClass::from(class);
    // Bound with RegisterNatives: a plugin rlib's `#[no_mangle]` symbols may be dropped from the app's library.
    let natives = [NativeMethod {
        name: "nativeAnswer".into(),
        sig: "(JLjava/lang/String;Z)V".into(),
        fn_ptr: native_answer as *mut c_void,
    }];
    env.register_native_methods(&class, &natives)?;
    Ok(class)
}

/// `nativeAnswer`: a permission word, or with `failed` the words of what went wrong.
extern "system" fn native_answer(
    mut env: JNIEnv,
    _class: JClass,
    reply: jlong,
    text: JString,
    failed: jboolean,
) {
    // SAFETY: `call`'s pointer, which Java gives back once per call.
    let send = unsafe { Box::from_raw(reply as *mut Answer) };
    let answer = match env.get_string(&text) {
        Ok(text) if failed == 0 => Ok(String::from(text)),
        Ok(text) => Err(String::from(text)),
        Err(error) => Err(error.to_string()),
    };
    // The task may be gone already.
    let _ = send.send(answer);
}
