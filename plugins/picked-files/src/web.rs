// Ported from:
// - GoogleChromeLabs/browser-fs-access src/fs-access/file-open.mjs (`showOpenFilePicker`'s `types`) and
//   src/legacy/file-open.mjs (the `<input type=file>`: `accept`, appended to the page for Safari, `cancel` and
//   `change`) @ v0.40.0. Copyright 2020 Google LLC. Apache-2.0, see third_party/browser-fs-access/LICENSE.
// - jakearchibald/idb-keyval src/index.ts (`createStore`, `promisifyRequest`, `get`, `set`, `del`) @ v6.3.0.
//   Copyright 2016 Jake Archibald. Apache-2.0, see third_party/idb-keyval/LICENSE.
//
// Changed: JavaScript and TypeScript to Rust over `Reflect` (web-sys marks the File System Access API unstable). The
// database is opened per call and closed after it. Added: folders, the permission states, writing.

//! The web: the File System Access API, its handles kept in IndexedDB. A browser without it (Firefox, Safari) picks
//! files read only through `<input type=file>` and answers [`Error::NotAvailable`] to the rest.

use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
use parallax::gpui::{App, PathFilter, Task, Window};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{File, HtmlInputElement};

use crate::{Error, PickLocations, PickedDetails, PickedKind, PickedLocation};

/// The IndexedDB database and its object store; the saved text is a key in it.
const DATABASE: &str = "parallax-picked-files";
const STORE: &str = "handles";

#[derive(Clone, Debug)]
pub(crate) enum Handle {
    /// A `FileSystemFileHandle` or `FileSystemDirectoryHandle`, and the folder it was found in.
    System {
        handle: JsValue,
        parent: Option<JsValue>,
        folder: bool,
    },
    /// A file from `<input type=file>`: read only, gone with the page.
    Input(File),
}

pub(crate) fn pick(
    folder: bool,
    pick: PickLocations,
    _window: &mut Window,
    cx: &mut App,
) -> Task<Result<Vec<PickedLocation>, Error>> {
    // The browser opens a picker only from a click, so it is called here and awaited in the task.
    let opened = open_picker(folder, &pick);
    cx.spawn(async move |_| {
        let (picked, source) = opened?;
        let picked = match JsFuture::from(picked).await {
            Ok(picked) => picked,
            // The person closed the picker.
            Err(error) if error_name(&error) == "AbortError" => return Ok(Vec::new()),
            Err(error) => return Err(browser_error(error)),
        };
        match source {
            Source::Folder => Ok(vec![location(picked, None)?]),
            Source::Files => Array::from(&picked)
                .iter()
                .map(|handle| location(handle, None))
                .collect(),
            Source::Input => Array::from(&picked)
                .iter()
                .map(|file| {
                    let file: File = file.dyn_into().map_err(browser_error)?;
                    Ok(PickedLocation {
                        name: file.name(),
                        kind: PickedKind::File,
                        handle: Handle::Input(file),
                    })
                })
                .collect(),
        }
    })
}

/// What a picker's promise resolves to.
enum Source {
    /// One directory handle.
    Folder,
    /// An array of file handles.
    Files,
    /// An array of `File`s.
    Input,
}

fn open_picker(folder: bool, pick: &PickLocations) -> Result<(Promise, Source), Error> {
    let window: JsValue = web_sys::window().ok_or(Error::NotAvailable)?.into();
    let (name, source) = match folder {
        true => ("showDirectoryPicker", Source::Folder),
        false => ("showOpenFilePicker", Source::Files),
    };
    if !has(&window, name) {
        return match folder {
            true => Err(Error::NotAvailable),
            false => Ok((input_files(pick)?, Source::Input)),
        };
    }
    let options = Object::new();
    if !folder {
        set(&options, "multiple", &pick.multiple.into())?;
        let types = picker_types(&pick.filters)?;
        if types.length() > 0 {
            set(&options, "types", &types)?;
        }
    }
    let promise = invoke(&window, name, &[&options]).map_err(browser_error)?;
    Ok((promise.dyn_into().map_err(browser_error)?, source))
}

/// browser-fs-access's `types`: each filter's MIME types, or `*/*`, with its extensions. None when a filter offers
/// every file.
fn picker_types(filters: &[PathFilter]) -> Result<Array, Error> {
    let types = Array::new();
    if filters
        .iter()
        .any(|filter| filter.extensions.is_empty() && filter.mime.is_empty())
    {
        return Ok(types);
    }
    for filter in filters {
        let extensions: Array = filter
            .extensions
            .iter()
            .map(|extension| JsValue::from(format!(".{}", extension.trim_start_matches('.'))))
            .collect();
        let accept = Object::new();
        if filter.mime.is_empty() {
            set(&accept, "*/*", &extensions)?;
        } else {
            for mime in &filter.mime {
                set(&accept, mime, &extensions)?;
            }
        }
        let kind = Object::new();
        set(&kind, "description", &filter.name.as_ref().into())?;
        set(&kind, "accept", &accept)?;
        types.push(&kind);
    }
    Ok(types)
}

/// browser-fs-access's legacy open: a promise of the input's files, rejected with `AbortError` when it is closed.
fn input_files(pick: &PickLocations) -> Result<Promise, Error> {
    // Without a click, `click()` does nothing and no event would ever come.
    if !activated() {
        return Err(Error::NeedsPress);
    }
    let document = web_sys::window()
        .and_then(|window| window.document())
        .ok_or(Error::NotAvailable)?;
    let input: HtmlInputElement = document
        .create_element("input")
        .map_err(browser_error)?
        .dyn_into()
        .map_err(|element| browser_error(element.into()))?;
    input.set_type("file");
    input.set_multiple(pick.multiple);
    let everything = pick
        .filters
        .iter()
        .any(|filter| filter.extensions.is_empty() && filter.mime.is_empty());
    let accept: Vec<String> = pick
        .filters
        .iter()
        .filter(|_| !everything)
        .flat_map(|filter| {
            let extensions = filter
                .extensions
                .iter()
                .map(|extension| format!(".{}", extension.trim_start_matches('.')));
            filter
                .mime
                .iter()
                .map(|mime| mime.to_string())
                .chain(extensions)
        })
        .collect();
    input.set_accept(&accept.join(","));
    input
        .set_attribute("style", "display: none")
        .map_err(browser_error)?;
    document
        .body()
        .ok_or(Error::NotAvailable)?
        .append_child(&input)
        .map_err(browser_error)?;
    let promise = Promise::new(&mut |resolve, reject| {
        let element = input.clone();
        let change = Closure::once_into_js(move || {
            element.remove();
            let files = element
                .files()
                .map_or_else(Array::new, |files| Array::from(&files));
            let _ = resolve.call1(&JsValue::NULL, &files);
        });
        let element = input.clone();
        let cancel = Closure::once_into_js(move || {
            element.remove();
            let abort = Object::new();
            let _ = Reflect::set(&abort, &"name".into(), &"AbortError".into());
            let _ = reject.call1(&JsValue::NULL, &abort);
        });
        for (event, listener) in [("change", change), ("cancel", cancel)] {
            let _ = input.add_event_listener_with_callback(event, listener.unchecked_ref());
        }
    });
    input.click();
    Ok(promise)
}

pub(crate) fn open_saved(
    saved: &str,
    _window: &mut Window,
    cx: &mut App,
) -> Task<Result<PickedLocation, Error>> {
    let key = saved.to_owned();
    cx.spawn(async move |_| {
        let handle = stored("readonly", "get", &[&key.into()]).await?;
        if handle.is_undefined() {
            return Err(Error::AccessGone);
        }
        // Read only: writing asks for more when it happens.
        allow(&handle, "read").await?;
        let location = location(handle.clone(), None)?;
        // A file that was moved or deleted answers here, not at the first read.
        if matches!(location.kind, PickedKind::File) {
            call(&handle, "getFile", &[]).await.map_err(gone)?;
        } else {
            entries(&handle).await.map_err(|error| match error {
                Error::NotFound => Error::AccessGone,
                other => other,
            })?;
        }
        Ok(location)
    })
}

pub(crate) fn forget(saved: &str, cx: &mut App) -> Task<Result<(), Error>> {
    let key = saved.to_owned();
    cx.spawn(async move |_| {
        stored("readwrite", "delete", &[&key.into()]).await?;
        Ok(())
    })
}

impl Handle {
    pub(crate) fn path(&self) -> Option<PathBuf> {
        None
    }

    pub(crate) fn save(&self, cx: &mut App) -> Task<Result<String, Error>> {
        let Handle::System { handle, .. } = self else {
            return Task::ready(Err(Error::NotAvailable));
        };
        let handle = handle.clone();
        cx.spawn(async move |_| {
            let crypto =
                Reflect::get(&js_sys::global(), &"crypto".into()).map_err(browser_error)?;
            let key = invoke(&crypto, "randomUUID", &[])
                .map_err(browser_error)?
                .as_string()
                .ok_or(Error::NotAvailable)?;
            stored("readwrite", "put", &[&handle, &key.as_str().into()]).await?;
            Ok(key)
        })
    }

    pub(crate) fn details(&self, cx: &mut App) -> Task<Result<PickedDetails, Error>> {
        let this = self.clone();
        cx.spawn(async move |_| {
            let (file, writable) = match &this {
                Handle::Input(file) => (file.clone(), false),
                Handle::System { handle, folder, .. } => {
                    // Writable unless the person refused: the browser may still ask when writing.
                    let writable =
                        permission(handle, "queryPermission", "readwrite").await? != "denied";
                    if *folder {
                        return Ok(PickedDetails {
                            size: None,
                            modified: None,
                            mime: None,
                            writable,
                        });
                    }
                    (this.file().await?, writable)
                }
            };
            let mime = file.type_();
            Ok(PickedDetails {
                size: Some(file.size() as u64),
                modified: UNIX_EPOCH
                    .checked_add(Duration::from_millis(file.last_modified().max(0.0) as u64)),
                mime: (!mime.is_empty()).then_some(mime),
                writable,
            })
        })
    }

    /// The browser's `File` as it is now.
    async fn file(&self) -> Result<File, Error> {
        match self {
            Handle::Input(file) => Ok(file.clone()),
            Handle::System { folder: true, .. } => Err(Error::NotAFile),
            Handle::System { handle, .. } => call(handle, "getFile", &[])
                .await
                .map_err(browser_error)?
                .dyn_into()
                .map_err(browser_error),
        }
    }

    pub(crate) fn read(&self, cx: &mut App) -> Task<Result<Vec<u8>, Error>> {
        let this = self.clone();
        cx.spawn(async move |_| {
            let file = this.file().await?;
            let buffer = JsFuture::from(file.array_buffer())
                .await
                .map_err(browser_error)?;
            Ok(Uint8Array::new(&buffer).to_vec())
        })
    }

    pub(crate) fn write(&self, contents: Vec<u8>, cx: &mut App) -> Task<Result<(), Error>> {
        let (handle, folder) = match self {
            Handle::Input(_) => return Task::ready(Err(Error::NotAvailable)),
            Handle::System { handle, folder, .. } => (handle.clone(), *folder),
        };
        if folder {
            return Task::ready(Err(Error::NotAFile));
        }
        cx.spawn(async move |_| {
            allow(&handle, "readwrite").await?;
            // The browser writes to a copy and puts it in place at `close`, so a failure leaves the old file.
            let writable = call(&handle, "createWritable", &[])
                .await
                .map_err(browser_error)?;
            let bytes = Uint8Array::from(contents.as_slice());
            let written = match call(&writable, "write", &[&bytes]).await {
                Ok(_) => call(&writable, "close", &[]).await,
                Err(error) => Err(error),
            };
            if let Err(error) = written {
                // The write's own error is the one to tell; an abort of a closed stream adds nothing.
                let _ = call(&writable, "abort", &[]).await;
                return Err(browser_error(error));
            }
            Ok(())
        })
    }

    /// The directory handle, for what only a folder does.
    fn folder(&self) -> Result<JsValue, Error> {
        match self {
            Handle::System {
                handle,
                folder: true,
                ..
            } => Ok(handle.clone()),
            Handle::System { .. } | Handle::Input(_) => Err(Error::NotAFolder),
        }
    }

    pub(crate) fn list(&self, cx: &mut App) -> Task<Result<Vec<PickedLocation>, Error>> {
        let folder = self.folder();
        cx.spawn(async move |_| {
            let folder = folder?;
            entries(&folder)
                .await?
                .into_iter()
                .map(|entry| location(entry, Some(folder.clone())))
                .collect()
        })
    }

    pub(crate) fn make_file(
        &self,
        name: &str,
        cx: &mut App,
    ) -> Task<Result<PickedLocation, Error>> {
        self.make("getFileHandle", name, cx)
    }

    pub(crate) fn make_folder(
        &self,
        name: &str,
        cx: &mut App,
    ) -> Task<Result<PickedLocation, Error>> {
        self.make("getDirectoryHandle", name, cx)
    }

    fn make(
        &self,
        method: &'static str,
        name: &str,
        cx: &mut App,
    ) -> Task<Result<PickedLocation, Error>> {
        let folder = self.folder();
        let name = name.to_owned();
        cx.spawn(async move |_| {
            let folder = folder?;
            allow(&folder, "readwrite").await?;
            let key = JsValue::from(name.as_str());
            // Without `create` it only looks; anything but "not there" means the name is taken or bad.
            match call(&folder, method, &[&key]).await {
                Ok(_) => return Err(Error::AlreadyExists),
                Err(error) => match error_name(&error).as_str() {
                    "NotFoundError" => {}
                    "TypeMismatchError" => return Err(Error::AlreadyExists),
                    "TypeError" => return Err(Error::BadName(name)),
                    _ => return Err(browser_error(error)),
                },
            }
            let options = Object::new();
            set(&options, "create", &true.into())?;
            let made = call(&folder, method, &[&key, &options])
                .await
                .map_err(browser_error)?;
            location(made, Some(folder))
        })
    }

    pub(crate) fn delete(&self, cx: &mut App) -> Task<Result<(), Error>> {
        let Handle::System { handle, parent, .. } = self else {
            return Task::ready(Err(Error::NotAvailable));
        };
        let (handle, parent) = (handle.clone(), parent.clone());
        cx.spawn(async move |_| {
            let options = Object::new();
            set(&options, "recursive", &true.into())?;
            match parent {
                Some(parent) => {
                    allow(&parent, "readwrite").await?;
                    let name = Reflect::get(&handle, &"name".into()).map_err(browser_error)?;
                    call(&parent, "removeEntry", &[&name, &options]).await
                }
                // A picked or reopened location has no parent here; only some browsers remove a handle itself.
                None if has(&handle, "remove") => {
                    allow(&handle, "readwrite").await?;
                    call(&handle, "remove", &[&options]).await
                }
                None => return Err(Error::NotAvailable),
            }
            .map_err(browser_error)?;
            Ok(())
        })
    }
}

/// A file or directory handle as a location.
fn location(handle: JsValue, parent: Option<JsValue>) -> Result<PickedLocation, Error> {
    let string = |property: &str| {
        Reflect::get(&handle, &property.into())
            .ok()
            .and_then(|value| value.as_string())
            .ok_or_else(|| Error::Os(format!("a handle without its {property}")))
    };
    let (name, folder) = (string("name")?, string("kind")? == "directory");
    Ok(PickedLocation {
        name,
        kind: if folder {
            PickedKind::Folder
        } else {
            PickedKind::File
        },
        handle: Handle::System {
            handle,
            parent,
            folder,
        },
    })
}

/// A directory's handles: its `values()`, an async iterator.
async fn entries(folder: &JsValue) -> Result<Vec<JsValue>, Error> {
    let iterator = invoke(folder, "values", &[]).map_err(browser_error)?;
    let mut all = Vec::new();
    loop {
        let step = call(&iterator, "next", &[]).await.map_err(browser_error)?;
        let done = Reflect::get(&step, &"done".into()).map_err(browser_error)?;
        if done.is_truthy() {
            return Ok(all);
        }
        all.push(Reflect::get(&step, &"value".into()).map_err(browser_error)?);
    }
}

/// `queryPermission` or `requestPermission`: `granted`, `denied` or `prompt`. A browser without them (handles of its
/// own storage) has nothing to refuse.
async fn permission(handle: &JsValue, method: &str, mode: &str) -> Result<String, Error> {
    if !has(handle, method) {
        return Ok("granted".into());
    }
    let options = Object::new();
    set(&options, "mode", &mode.into())?;
    call(handle, method, &[&options])
        .await
        .map_err(browser_error)?
        .as_string()
        .ok_or_else(|| Error::Os("a permission without a state".into()))
}

/// Asks for `mode` if it is not granted yet, which the browser allows only shortly after a click.
async fn allow(handle: &JsValue, mode: &str) -> Result<(), Error> {
    if permission(handle, "queryPermission", mode).await? == "granted" {
        return Ok(());
    }
    if !activated() {
        return Err(Error::NeedsPress);
    }
    match permission(handle, "requestPermission", mode)
        .await?
        .as_str()
    {
        "granted" => Ok(()),
        _ => Err(Error::AccessGone),
    }
}

/// idb-keyval's `createStore` and one request on it: opens the database, runs `method` on the store, and answers the
/// request's result once the transaction is done.
async fn stored(mode: &str, method: &str, arguments: &[&JsValue]) -> Result<JsValue, Error> {
    let factory = Reflect::get(&js_sys::global(), &"indexedDB".into()).map_err(browser_error)?;
    if factory.is_undefined() || factory.is_null() {
        return Err(Error::NotAvailable);
    }
    let open = invoke(&factory, "open", &[&DATABASE.into()]).map_err(browser_error)?;
    let upgraded = open.clone();
    let upgrade = Closure::once_into_js(move || {
        // A failure here fails the first transaction, which tells it.
        if let Ok(database) = Reflect::get(&upgraded, &"result".into()) {
            let _ = invoke(&database, "createObjectStore", &[&STORE.into()]);
        }
    });
    Reflect::set(&open, &"onupgradeneeded".into(), &upgrade).map_err(browser_error)?;
    let database = JsFuture::from(promisify(&open, "onsuccess", "onerror"))
        .await
        .map_err(browser_error)?;
    let database = Reflect::get(&database, &"result".into()).map_err(browser_error)?;
    let result = async {
        let transaction = invoke(&database, "transaction", &[&STORE.into(), &mode.into()])?;
        let done = promisify(&transaction, "oncomplete", "onabort");
        let store = invoke(&transaction, "objectStore", &[&STORE.into()])?;
        let request = invoke(&store, method, arguments)?;
        JsFuture::from(done).await?;
        Ok::<JsValue, JsValue>(Reflect::get(&request, &"result".into())?)
    }
    .await;
    let _ = invoke(&database, "close", &[]);
    result.map_err(browser_error)
}

/// idb-keyval's `promisifyRequest`: resolves with the request or transaction at `success`, rejects with its error at
/// `failure`. One event each: a closure made by `once_into_js` throws when called twice.
fn promisify(target: &JsValue, success: &str, failure: &str) -> Promise {
    Promise::new(&mut |resolve, reject| {
        let done = target.clone();
        let resolved = Closure::once_into_js(move || {
            let _ = resolve.call1(&JsValue::NULL, &done);
        });
        let failed = target.clone();
        let rejected = Closure::once_into_js(move || {
            let error = Reflect::get(&failed, &"error".into()).unwrap_or(JsValue::NULL);
            let _ = reject.call1(&JsValue::NULL, &error);
        });
        let _ = Reflect::set(target, &success.into(), &resolved);
        let _ = Reflect::set(target, &failure.into(), &rejected);
    })
}

fn has(target: &JsValue, property: &str) -> bool {
    Reflect::get(target, &property.into()).is_ok_and(|value| value.is_function())
}

fn set(target: &Object, property: &str, value: &JsValue) -> Result<(), Error> {
    Reflect::set(target, &property.into(), value)
        .map(drop)
        .map_err(browser_error)
}

/// Calls `target.method(...arguments)`.
fn invoke(target: &JsValue, method: &str, arguments: &[&JsValue]) -> Result<JsValue, JsValue> {
    let function: Function = Reflect::get(target, &method.into())?.dyn_into()?;
    let arguments: Array = arguments.iter().copied().collect();
    Reflect::apply(&function, target, &arguments)
}

/// Calls a method that answers a promise, and awaits it.
async fn call(target: &JsValue, method: &str, arguments: &[&JsValue]) -> Result<JsValue, JsValue> {
    let promise: Promise = invoke(target, method, arguments)?.dyn_into()?;
    JsFuture::from(promise).await
}

/// `navigator.userActivation.isActive`; `true` where the browser cannot say, which then refuses by itself.
fn activated() -> bool {
    web_sys::window()
        .and_then(|window| Reflect::get(&window.navigator(), &"userActivation".into()).ok())
        .and_then(|activation| Reflect::get(&activation, &"isActive".into()).ok())
        .and_then(|active| active.as_bool())
        .unwrap_or(true)
}

/// A `DOMException`'s name, or `""`.
fn error_name(error: &JsValue) -> String {
    Reflect::get(error, &"name".into())
        .ok()
        .and_then(|name| name.as_string())
        .unwrap_or_default()
}

/// A browser error as this crate's.
fn browser_error(error: JsValue) -> Error {
    match error_name(&error).as_str() {
        "NotFoundError" => Error::NotFound,
        "NotAllowedError" | "SecurityError" if !activated() => Error::NeedsPress,
        "NotAllowedError" => Error::AccessGone,
        _ => Error::Os(format!("{error:?}")),
    }
}

/// An error met while reopening: what is not there any more is access lost.
fn gone(error: JsValue) -> Error {
    match browser_error(error) {
        Error::NotFound => Error::AccessGone,
        other => other,
    }
}
