//! GPUI's prompt, `open_url` and file prompts on Android: the Rust end of Java's `DialogModule` (React Native's),
//! `UrlLauncher` (Flutter's) and `FilePicker` (Tauri's and Expo's), which each `ParallaxActivityHost` holds. Answers
//! come back later, on their own looper turns, through `nativeDialogResult` / `nativePathsResult` with the token the
//! request was opened under (docs/android-dialogs.md).

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    path::{Path, PathBuf},
    rc::Rc,
};

use futures::channel::oneshot;
use gpui::{PathFilter, PromptButton};
use jni::{
    JNIEnv,
    objects::{JObject, JObjectArray, JString, JValue},
    sys::jint,
};

use crate::{
    Error,
    activity_window::ActivityWindow,
    dialog::{Alert, Layout, Outcome, Slot},
    host::Shell,
    jni_helpers::{framed, optional_string, read_string_array, string_array},
};

type PathsSender = oneshot::Sender<anyhow::Result<Option<Vec<PathBuf>>>>;
type NewPathSender = oneshot::Sender<anyhow::Result<Option<PathBuf>>>;

/// Where a folder prompt's document tree URI goes.
pub(crate) type FolderTreeUriSender = oneshot::Sender<Result<Option<String>, Error>>;

/// A request Java answers later, and where its answer goes.
pub(crate) enum Request {
    Prompt {
        alert: Alert,
        answer: oneshot::Sender<usize>,
    },
    Paths(PathsSender),
    NewPath(NewPathSender),
    FolderTreeUri(FolderTreeUriSender),
}

/// The requests Java has not answered yet, by token. Lives in the [`Shell`]: Java's static natives carry only the
/// token, so the main-thread host is the one place to find them.
#[derive(Default)]
pub(crate) struct Requests {
    next: Cell<jint>,
    open: RefCell<BTreeMap<jint, Request>>,
}

impl Requests {
    fn open(&self, request: Request) -> jint {
        let token = self.next.get();
        self.next.set(token.wrapping_add(1));
        self.open.borrow_mut().insert(token, request);
        token
    }

    fn take(&self, token: jint) -> Option<Request> {
        self.open.borrow_mut().remove(&token)
    }
}

/// Runs `f` on the field `field` (of JNI type `class`) of `window`'s `ParallaxActivityHost` (both its kinds have the
/// same). A Java exception becomes an error and is cleared.
fn call_module<T>(
    window: &ActivityWindow,
    field: &str,
    class: &str,
    f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<T>,
) -> Result<T, Error> {
    window.native_views.with_parallax_host(|env, host| {
        framed(env, |env| {
            let module = env.get_field(host, field, class)?.l()?;
            f(env, &module)
        })
    })
}

/// `PlatformWindow::prompt`: an alert on `window`'s Activity. `None` (GPUI draws its own) for no answers or when Java
/// cannot show one (the Activity is finishing).
pub(crate) fn prompt(
    shell: &Shell,
    window: &ActivityWindow,
    msg: &str,
    detail: Option<&str>,
    answers: &[PromptButton],
) -> Option<oneshot::Receiver<usize>> {
    let alert = Alert::new(answers)?;
    let label = |slot| {
        alert
            .button(slot)
            .map(|index| answers[index].label().to_string())
    };
    let [positive, negative, neutral] = [Slot::Positive, Slot::Negative, Slot::Neutral].map(label);
    let list = matches!(alert.layout, Layout::List(_));
    let cancelable = alert.cancel.is_some();
    let (answer, receiver) = oneshot::channel();
    let token = shell.requests.open(Request::Prompt { alert, answer });
    let shown = call_module(
        window,
        "dialogModule",
        "Lio/github/xuckless/parallax/DialogModule;",
        |env, module| {
            let title = optional_string(env, Some(msg))?;
            // Android shows a message or a list, never both (DialogModule): a list drops `detail`.
            let message = optional_string(env, detail.filter(|_| !list))?;
            let positive = optional_string(env, positive.as_deref())?;
            let negative = optional_string(env, negative.as_deref())?;
            let neutral = optional_string(env, neutral.as_deref())?;
            let items = if list {
                JObject::from(string_array(
                    env,
                    answers.iter().map(|answer| answer.label().as_ref()),
                )?)
            } else {
                JObject::null()
            };
            env.call_method(
                module,
                "showAlertForNative",
                "(ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Z)Z",
                &[
                    JValue::Int(token),
                    JValue::Object(&title),
                    JValue::Object(&message),
                    JValue::Object(&positive),
                    JValue::Object(&negative),
                    JValue::Object(&neutral),
                    JValue::Object(&items),
                    JValue::Bool(u8::from(cancelable)),
                ],
            )?
            .z()
        },
    );
    match shown {
        Ok(true) => Some(receiver),
        Ok(false) => {
            shell.requests.take(token);
            None
        }
        Err(error) => {
            shell.requests.take(token);
            log::error!("parallax: cannot show an alert: {error}");
            None
        }
    }
}

/// `Platform::open_url` on the newest Activity: an `ACTION_VIEW` intent, logged when no app takes it.
pub(crate) fn open_url(shell: &Shell, url: &str) {
    let Some(window) = shell.newest_window() else {
        return log::warn!("parallax: open_url before any Activity: {url}");
    };
    let launched = call_module(
        &window,
        "urlLauncher",
        "Lio/github/xuckless/parallax/UrlLauncher;",
        |env, launcher| {
            let url = env.new_string(url)?;
            env.call_method(
                launcher,
                "launchUrl",
                "(Ljava/lang/String;)Z",
                &[JValue::Object(&url)],
            )?
            .z()
        },
    );
    match launched {
        Ok(true) => {}
        Ok(false) => log::warn!("parallax: no app opens {url}"),
        Err(error) => log::error!("parallax: cannot open {url}: {error}"),
    }
}

/// `PlatformWindow::restoration_data`: what Android kept for `window`'s Activity (docs/android-lifecycle.md).
pub(crate) fn restoration_data(window: &ActivityWindow) -> Option<String> {
    let data = window.native_views.with_parallax_host(|env, host| {
        framed(env, |env| {
            let data = env
                .call_method(host, "getRestorationData", "()Ljava/lang/String;", &[])?
                .l()?;
            match data.is_null() {
                true => Ok(None),
                false => Ok(Some(env.get_string(&JString::from(data))?.into())),
            }
        })
    });
    data.unwrap_or_else(|error| {
        log::error!("parallax: cannot read the restoration data: {error}");
        None
    })
}

/// `PlatformWindow::set_restoration_data`.
pub(crate) fn set_restoration_data(window: &ActivityWindow, data: Option<&str>) {
    let set = window.native_views.with_parallax_host(|env, host| {
        framed(env, |env| {
            let data = optional_string(env, data)?;
            env.call_method(
                host,
                "setRestorationData",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&data)],
            )?
            .v()
        })
    });
    if let Err(error) = set {
        log::error!("parallax: cannot set the restoration data: {error}");
    }
}

/// A file prompt Java can show: what to ask and where its answer goes.
pub(crate) enum FilePrompt<'a> {
    Open {
        multiple: bool,
        answer: PathsSender,
    },
    Save {
        suggested_name: Option<&'a str>,
        answer: NewPathSender,
    },
    FolderTreeUri {
        answer: FolderTreeUriSender,
    },
}

/// What Java's `FilePicker` is asked to show: a [`FilePrompt`] without its sender, which waits in [`Request`].
enum Ask<'a> {
    Open { multiple: bool },
    Save { suggested_name: Option<&'a str> },
    FolderTreeUri,
}

/// `Platform::prompt_for_paths` / `prompt_for_new_path` and [`crate::prompt_for_folder_tree_uri`] on `window`'s
/// Activity (`None`: there is none, an error): the storage access framework, through `FilePicker`. `filters` are
/// extensions or MIME types (Tauri's rule). Errors go to the prompt's own sender.
pub(crate) fn prompt_for_file(
    shell: &Shell,
    window: Option<Rc<ActivityWindow>>,
    prompt: FilePrompt,
    filters: &[String],
) {
    let (request, ask) = match prompt {
        FilePrompt::Open { multiple, answer } => (Request::Paths(answer), Ask::Open { multiple }),
        FilePrompt::Save {
            suggested_name,
            answer,
        } => (Request::NewPath(answer), Ask::Save { suggested_name }),
        FilePrompt::FolderTreeUri { answer } => {
            (Request::FolderTreeUri(answer), Ask::FolderTreeUri)
        }
    };
    let token = shell.requests.open(request);
    let shown = window.ok_or(Error::NoActivityForWindow).and_then(|window| {
        call_module(
            &window,
            "filePicker",
            "Lio/github/xuckless/parallax/FilePicker;",
            |env, picker| {
                let filters = string_array(env, filters.iter().map(String::as_str))?;
                match ask {
                    Ask::Open { multiple } => env.call_method(
                        picker,
                        "showFilePicker",
                        "(IZ[Ljava/lang/String;)Z",
                        &[
                            JValue::Int(token),
                            JValue::Bool(u8::from(multiple)),
                            JValue::Object(&filters),
                        ],
                    ),
                    Ask::Save { suggested_name } => {
                        let name = optional_string(env, suggested_name)?;
                        env.call_method(
                            picker,
                            "showSaveDialog",
                            "(ILjava/lang/String;[Ljava/lang/String;)Z",
                            &[
                                JValue::Int(token),
                                JValue::Object(&name),
                                JValue::Object(&filters),
                            ],
                        )
                    }
                    Ask::FolderTreeUri => env.call_method(
                        picker,
                        "showOpenDocumentTree",
                        "(I)Z",
                        &[JValue::Int(token)],
                    ),
                }?
                .z()
            },
        )
    });
    match shown {
        Ok(true) => {}
        Ok(false) => send_paths(shell, token, Err(Error::Busy("a file prompt"))),
        Err(error) => send_paths(shell, token, Err(error)),
    }
}

/// [`crate::commit_saved_file`]: `FilePicker.commitSavedFile` on `window`'s Activity, which answers null once the copy
/// is written or why it is not.
pub(crate) fn commit_saved_file(window: &ActivityWindow, path: &Path) -> Result<(), Error> {
    let failure = call_module(
        window,
        "filePicker",
        "Lio/github/xuckless/parallax/FilePicker;",
        |env, picker| {
            let path = env.new_string(path.to_string_lossy())?;
            let failure = env
                .call_method(
                    picker,
                    "commitSavedFile",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    &[JValue::Object(&path)],
                )?
                .l()?;
            if failure.is_null() {
                return Ok(None);
            }
            Ok(Some(String::from(env.get_string(&JString::from(failure))?)))
        },
    )?;
    match failure {
        None => Ok(()),
        Some(message) => Err(Error::Documents(message)),
    }
}

/// What `FilePicker` takes for `filters`: every MIME type, then every extension (Java's `parseFiltersOption` maps an
/// extension to its MIME type and drops repeats). SAF filters by MIME type only, so filter names are not shown.
pub(crate) fn filter_types(filters: &[PathFilter]) -> Vec<String> {
    let mime = filters.iter().flat_map(|filter| &filter.mime);
    let extensions = filters.iter().flat_map(|filter| &filter.extensions);
    mime.chain(extensions).map(ToString::to_string).collect()
}

/// `nativeDialogResult`: the alert opened under `token` was answered.
pub(crate) fn dialog_result(shell: &Shell, token: jint, action: &str, which: jint) {
    let Some(Request::Prompt { alert, answer }) = shell.requests.take(token) else {
        return log::error!("parallax: alert answer for no open alert ({token})");
    };
    match Outcome::from_java(action, which).and_then(|outcome| alert.answer(outcome)) {
        // The receiver may be gone (the window closed): nothing waits then.
        Some(index) => drop(answer.send(index)),
        None => log::info!("parallax: alert {token} closed without an answer"),
    }
}

/// `nativePathsResult`: the file prompt opened under `token` was answered with `paths`, a cancel (`None`) or Java's
/// error message.
pub(crate) fn paths_result(
    shell: &Shell,
    token: jint,
    paths: Result<Option<Vec<PathBuf>>, String>,
) {
    send_paths(shell, token, paths.map_err(Error::Documents));
}

/// Answers the file prompt opened under `token`. A new-path prompt takes the first path, a folder prompt the first
/// one's text (Java answers a tree URI there).
fn send_paths(shell: &Shell, token: jint, paths: Result<Option<Vec<PathBuf>>, Error>) {
    let first = |paths: Option<Vec<PathBuf>>| paths.and_then(|paths| paths.into_iter().next());
    // The receivers may be gone (the app stopped waiting): nothing waits then.
    match shell.requests.take(token) {
        Some(Request::Paths(answer)) => drop(answer.send(paths.map_err(Into::into))),
        Some(Request::NewPath(answer)) => {
            let path = paths.map(first);
            drop(answer.send(path.map_err(Into::into)));
        }
        Some(Request::FolderTreeUri(answer)) => {
            let uri = paths.map(|paths| first(paths).map(|uri| uri.to_string_lossy().into_owned()));
            drop(answer.send(uri));
        }
        Some(Request::Prompt { .. }) | None => {
            log::error!("parallax: file prompt answer for no open file prompt ({token})");
        }
    }
}

/// Java's `String[] paths, String error` as [`paths_result`] takes them: both null is a cancel.
pub(crate) fn paths_from_java(
    env: &mut JNIEnv,
    paths: &JObjectArray,
    error: &JString,
) -> jni::errors::Result<Result<Option<Vec<PathBuf>>, String>> {
    if !error.is_null() {
        return Ok(Err(env.get_string(error)?.into()));
    }
    if paths.is_null() {
        return Ok(Ok(None));
    }
    let paths = read_string_array(env, paths)?;
    Ok(Ok(Some(paths.into_iter().map(PathBuf::from).collect())))
}
