//! Android: `PickedFiles` (Java): the storage access framework's pickers, persisted URI permissions and
//! DocumentsContract.

use std::ffi::c_void;
use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use futures_channel::oneshot;
use parallax::android::jni::objects::{JByteArray, JClass, JObject, JString, JValue};
use parallax::android::jni::sys::{jboolean, jint, jlong};
use parallax::android::jni::{JNIEnv, NativeMethod, errors};
use parallax::android::jni_helpers::{framed, load_class, string_array};
use parallax::gpui::{App, Task, Window};
use serde_json::Value;

use crate::{Error, PickLocations, PickedDetails, PickedKind, PickedLocation};

/// The class, by its binary name.
const CLASS: &str = "io.github.xuckless.parallax.pickedfiles.PickedFiles";

/// A document: its URI, and what the pick or the persisted permission allows (`Intent`'s grant flags).
#[derive(Clone, Debug)]
pub(crate) struct Handle {
    uri: String,
    folder: bool,
    grant: jint,
}

/// Java's answer: text (JSON) and bytes.
type Reply = Result<(String, Vec<u8>), Error>;
type Answer = oneshot::Sender<Reply>;

pub(crate) fn pick(
    folder: bool,
    pick: PickLocations,
    window: &mut Window,
    cx: &mut App,
) -> Task<Result<Vec<PickedLocation>, Error>> {
    // A filter with neither extensions nor MIME types offers every file, so no other filter narrows.
    let everything = pick
        .filters
        .iter()
        .any(|filter| filter.extensions.is_empty() && filter.mime.is_empty());
    let filters: Vec<&str> = pick
        .filters
        .iter()
        .filter(|_| !everything)
        .flat_map(|filter| filter.extensions.iter().chain(&filter.mime))
        .map(|text| text.as_ref())
        .collect();
    let (send, receiver) = oneshot::channel();
    let started = start(Some(window), |env, activity, class| {
        let filters = string_array(env, filters.iter().copied())?;
        // Java's from here: it gives the pointer back to `native_answer` exactly once. Boxed last, so a failure
        // before the call drops `send`. A failed call leaks the few bytes: Java may have answered before it threw,
        // and freeing them here could free them twice.
        let reply = Box::into_raw(Box::new(send)) as jlong;
        env.call_static_method(
            class,
            "pick",
            "(Landroid/app/Activity;JZZ[Ljava/lang/String;)V",
            &[
                JValue::Object(activity),
                JValue::Long(reply),
                JValue::Bool(jboolean::from(folder)),
                JValue::Bool(jboolean::from(pick.multiple)),
                JValue::Object(&filters),
            ],
        )?
        .v()
    });
    answered(started.map(|()| receiver), cx, |text, _| locations(&text))
}

pub(crate) fn open_saved(
    saved: &str,
    window: &mut Window,
    cx: &mut App,
) -> Task<Result<PickedLocation, Error>> {
    // The saved text is the kind and the URI; Java reads the kind back from the document itself.
    let Some((_, uri)) = saved
        .split_once(':')
        .filter(|(kind, uri)| matches!(*kind, "file" | "folder") && uri.starts_with("content://"))
    else {
        return Task::ready(Err(Error::AccessGone));
    };
    let started = call(Some(window), "open", uri, "", 0, &[]);
    answered(started, cx, |text, _| first(&text))
}

pub(crate) fn forget(saved: &str, cx: &mut App) -> Task<Result<(), Error>> {
    // Text that is not a saved access holds no grant.
    let Some((_, uri)) = saved.split_once(':') else {
        return Task::ready(Ok(()));
    };
    let started = call(None, "forget", uri, "", 0, &[]);
    answered(started, cx, |_, _| Ok(()))
}

impl Handle {
    pub(crate) fn path(&self) -> Option<PathBuf> {
        None
    }

    pub(crate) fn save(&self, cx: &mut App) -> Task<Result<String, Error>> {
        let kind = if self.folder { "folder" } else { "file" };
        let saved = format!("{kind}:{}", self.uri);
        let started = call(None, "save", &self.uri, "", self.grant, &[]);
        answered(started, cx, |_, _| Ok(saved))
    }

    pub(crate) fn details(&self, cx: &mut App) -> Task<Result<PickedDetails, Error>> {
        let started = call(None, "details", &self.uri, "", self.grant, &[]);
        answered(started, cx, |text, _| {
            let row: Value = serde_json::from_str(&text).map_err(|_| unreadable())?;
            Ok(PickedDetails {
                size: row["size"].as_u64(),
                modified: row["modified"]
                    .as_u64()
                    .and_then(|ms| UNIX_EPOCH.checked_add(Duration::from_millis(ms))),
                mime: row["mime"].as_str().map(str::to_owned),
                writable: row["writable"].as_bool().ok_or_else(unreadable)?,
            })
        })
    }

    pub(crate) fn read(&self, cx: &mut App) -> Task<Result<Vec<u8>, Error>> {
        if self.folder {
            return Task::ready(Err(Error::NotAFile));
        }
        let started = call(None, "read", &self.uri, "", self.grant, &[]);
        answered(started, cx, |_, bytes| Ok(bytes))
    }

    pub(crate) fn write(&self, contents: Vec<u8>, cx: &mut App) -> Task<Result<(), Error>> {
        if self.folder {
            return Task::ready(Err(Error::NotAFile));
        }
        let started = call(None, "write", &self.uri, "", self.grant, &contents);
        answered(started, cx, |_, _| Ok(()))
    }

    pub(crate) fn list(&self, cx: &mut App) -> Task<Result<Vec<PickedLocation>, Error>> {
        if !self.folder {
            return Task::ready(Err(Error::NotAFolder));
        }
        let started = call(None, "list", &self.uri, "", self.grant, &[]);
        answered(started, cx, |text, _| locations(&text))
    }

    pub(crate) fn make_file(
        &self,
        name: &str,
        cx: &mut App,
    ) -> Task<Result<PickedLocation, Error>> {
        self.make("make_file", name, cx)
    }

    pub(crate) fn make_folder(
        &self,
        name: &str,
        cx: &mut App,
    ) -> Task<Result<PickedLocation, Error>> {
        self.make("make_folder", name, cx)
    }

    fn make(
        &self,
        operation: &str,
        name: &str,
        cx: &mut App,
    ) -> Task<Result<PickedLocation, Error>> {
        if !self.folder {
            return Task::ready(Err(Error::NotAFolder));
        }
        let started = call(None, operation, &self.uri, name, self.grant, &[]);
        answered(started, cx, |text, _| first(&text))
    }

    pub(crate) fn delete(&self, cx: &mut App) -> Task<Result<(), Error>> {
        let started = call(None, "delete", &self.uri, "", self.grant, &[]);
        answered(started, cx, |_, _| Ok(()))
    }
}

/// The task of a call that started: Java's answer, read by `read`.
fn answered<T: 'static>(
    started: Result<oneshot::Receiver<Reply>, Error>,
    cx: &mut App,
    read: impl FnOnce(String, Vec<u8>) -> Result<T, Error> + 'static,
) -> Task<Result<T, Error>> {
    match started {
        Err(error) => Task::ready(Err(error)),
        Ok(receiver) => cx.spawn(async move |_| {
            let (text, bytes) = receiver
                .await
                .map_err(|_| Error::Os("Android gave no answer".into()))??;
            read(text, bytes)
        }),
    }
}

/// Runs `f` with the class, and the window's Activity when there is a window, else the app's `Context`.
fn start(
    window: Option<&Window>,
    f: impl FnOnce(&mut JNIEnv, &JObject, &JClass) -> errors::Result<()>,
) -> Result<(), Error> {
    let run = |env: &mut JNIEnv, context: &JObject| {
        framed(env, |env| {
            let class = load_class(env, context, CLASS)?;
            // Bound with RegisterNatives: a plugin rlib's `#[no_mangle]` symbols may be dropped from the app's library.
            let natives = [NativeMethod {
                name: "nativeAnswer".into(),
                sig: "(JLjava/lang/String;Ljava/lang/String;[B)V".into(),
                fn_ptr: native_answer as *mut c_void,
            }];
            env.register_native_methods(&class, &natives)?;
            f(env, context, &class)
        })
    };
    match window {
        Some(window) => parallax::android::with_activity(window, run),
        None => parallax::android::with_application(run),
    }
    .map_err(|error| Error::Os(error.to_string()))?
    .map_err(|error| Error::Os(error.to_string()))
}

/// One operation on a document (PickedFiles.call).
fn call(
    window: Option<&Window>,
    operation: &str,
    uri: &str,
    argument: &str,
    grant: jint,
    bytes: &[u8],
) -> Result<oneshot::Receiver<Reply>, Error> {
    // A Java array holds at most i32::MAX bytes.
    if jint::try_from(bytes.len()).is_err() {
        return Err(Error::Os("too large to write on Android".into()));
    }
    let (send, receiver) = oneshot::channel();
    start(window, |env, context, class| {
        let (operation, uri, argument) = (
            env.new_string(operation)?,
            env.new_string(uri)?,
            env.new_string(argument)?,
        );
        let bytes = env.byte_array_from_slice(bytes)?;
        // As in `pick`: Java gives the pointer back exactly once.
        let reply = Box::into_raw(Box::new(send)) as jlong;
        env.call_static_method(
            class,
            "call",
            "(Landroid/content/Context;JLjava/lang/String;Ljava/lang/String;Ljava/lang/String;I[B)V",
            &[
                JValue::Object(context),
                JValue::Long(reply),
                JValue::Object(&operation),
                JValue::Object(&uri),
                JValue::Object(&argument),
                JValue::Int(grant),
                JValue::Object(&bytes),
            ],
        )?
        .v()
    })?;
    Ok(receiver)
}

/// `nativeAnswer`: a null `error_name` is an answer; any other is an error's name (below) and the OS's words.
extern "system" fn native_answer(
    mut env: JNIEnv,
    _class: JClass,
    reply: jlong,
    error_name: JString,
    text: JString,
    bytes: JByteArray,
) {
    // SAFETY: a pointer `pick` or `call` boxed, which Java gives back once per call.
    let send = unsafe { Box::from_raw(reply as *mut Answer) };
    let answer = (|| -> errors::Result<Reply> {
        let text = match text.is_null() {
            true => String::new(),
            false => String::from(env.get_string(&text)?),
        };
        if !error_name.is_null() {
            let name = String::from(env.get_string(&error_name)?);
            return Ok(Err(match name.as_str() {
                "access_gone" => Error::AccessGone,
                "not_found" => Error::NotFound,
                "already_exists" => Error::AlreadyExists,
                "not_available" => Error::NotAvailable,
                _ => Error::Os(text),
            }));
        }
        let bytes = match bytes.is_null() {
            true => Vec::new(),
            false => env.convert_byte_array(&bytes)?,
        };
        Ok(Ok((text, bytes)))
    })()
    .unwrap_or_else(|error| Err(Error::Os(error.to_string())));
    // The task may be gone already.
    let _ = send.send(answer);
}

fn unreadable() -> Error {
    Error::Os("Android answered something unreadable".into())
}

/// The locations of Java's JSON array.
fn locations(json: &str) -> Result<Vec<PickedLocation>, Error> {
    serde_json::from_str::<Vec<Value>>(json)
        .map_err(|_| unreadable())?
        .iter()
        .map(|item| {
            let folder = item["folder"].as_bool()?;
            Some(PickedLocation {
                name: item["name"].as_str()?.to_owned(),
                kind: if folder {
                    PickedKind::Folder
                } else {
                    PickedKind::File
                },
                handle: Handle {
                    uri: item["uri"].as_str()?.to_owned(),
                    folder,
                    grant: jint::try_from(item["grant"].as_i64()?).ok()?,
                },
            })
        })
        .collect::<Option<_>>()
        .ok_or_else(unreadable)
}

/// The one location of an `open` or a `make`.
fn first(json: &str) -> Result<PickedLocation, Error> {
    locations(json)?.pop().ok_or_else(unreadable)
}
