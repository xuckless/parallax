//! The app's side, debug builds only: takes the client's requests on GPUI's main thread and answers each once.
//! [`answer`] sorts them; [`tree`], [`input`], [`change`], [`frames`] and [`logs`] do the work.

mod answer;
mod change;
mod frames;
mod input;
mod logs;
#[cfg(target_family = "wasm")]
mod page;
mod selector;
mod tree;

use std::{cell::RefCell, rc::Rc};

use gpui::App;

use crate::{Job, protocol::Outcome};

pub use logs::keep_logs;

/// Opens the app to `cargo parallax inspect`: a listener on 127.0.0.1 whose port and token go into a file only this user
/// (on a phone, only this app) reads; on the web a connection to the dev server, when it is one that inspects.
/// `parallax::run` and `android_main!` call it before the app's `launch` when the `inspect` feature is on. What goes wrong
/// is logged; the app runs on without it.
pub fn start(cx: &mut App) {
    let (jobs, taken) = async_channel::unbounded::<Job>();
    #[cfg(target_family = "wasm")]
    if let Err(error) = page::connect(jobs, cx) {
        return log::error!("cargo parallax inspect: {error}");
    }
    #[cfg(not(target_family = "wasm"))]
    match native::open(jobs) {
        Ok((port, file)) => {
            log::info!("cargo parallax inspect: this debug build answers on 127.0.0.1:{port}");
            cx.on_app_quit(move |_| {
                // Best effort: a client passes over the file of an app that ended.
                let _ = std::fs::remove_file(&file);
                async {}
            })
            .detach();
        }
        Err(error) => return log::error!("cargo parallax inspect: {error}"),
    }
    #[cfg(target_family = "wasm")]
    turn_semantics_on(cx);
    let frames = Rc::new(RefCell::new(frames::Frames::record()));
    // The dev overlay shows the same frames and the same tree (docs/inspector.md).
    cx.set_global(frames::Recorded(frames.clone()));
    cx.set_global(parallax_widgets::dev::Reads {
        frames: frames::bars,
        semantics: tree::rows,
    });
    cx.spawn(async move |cx| {
        while let Ok(job) = taken.recv().await {
            // Each on its own, so one that waits holds up nobody else's.
            let frames = frames.clone();
            cx.spawn(async move |cx| {
                let outcome = match answer::answer(job.request, job.window, &frames, cx).await {
                    Ok(value) => Outcome::Done { value },
                    Err(error) => Outcome::Failed { error },
                };
                (job.reply)(outcome);
            })
            .detach();
        }
    })
    .detach();
}

/// The web builds its semantics tree once a screen reader asks; here the client does.
#[cfg(target_family = "wasm")]
fn turn_semantics_on(cx: &mut App) {
    parallax_web::set_semantics_mode(cx, parallax_web::SemanticsMode::On);
}

#[cfg(not(target_family = "wasm"))]
mod native {
    use std::path::PathBuf;

    use crate::protocol::AppInfo;
    use crate::session::{Session, Token};
    use crate::{Error, Job, listener};

    /// Listens and leaves the session's file; returns the port and the file.
    pub(super) fn open(jobs: async_channel::Sender<Job>) -> Result<(u16, PathBuf), Error> {
        let app = AppInfo {
            name: name(),
            platform: std::env::consts::OS.to_owned(),
            pid: std::process::id(),
        };
        let token = Token::random()?;
        let port = listener::listen(app.clone(), token.clone(), move |job| {
            // The channel closes only with the app; the dropped reply says so.
            let _ = jobs.try_send(job);
        })?;
        let folder = folder()?;
        if cfg!(any(target_os = "android", target_os = "ios")) {
            // The app's own folder: what is in it is from a run the system killed. None is no error.
            let _ = std::fs::remove_dir_all(&folder);
        }
        let file = Session { app, port, token }.write(&folder)?;
        Ok((port, file))
    }

    /// Where the client looks on this target (docs/cli-inspect.md).
    fn folder() -> Result<PathBuf, Error> {
        cfg_select! {
            // The app's own folder, which `adb shell run-as <package>` reads in a debuggable app.
            target_os = "android" => Ok(PathBuf::from("/data/data").join(name()).join(crate::session::FOLDER)),
            // The simulator's app container, a folder of the Mac's.
            target_os = "ios" => Ok(std::env::temp_dir().join(crate::session::FOLDER)),
            _ => crate::session::desktop_folder(),
        }
    }

    /// The program's name; on Android the package, which is what the process is called.
    fn name() -> String {
        cfg_select! {
            target_os = "android" => {{
                let line = std::fs::read("/proc/self/cmdline").unwrap_or_default();
                let name = line.split(|b| *b == 0 || *b == b':').next().unwrap_or_default();
                String::from_utf8_lossy(name).into_owned()
            }},
            _ => std::env::current_exe()
                .ok()
                .and_then(|path| Some(path.file_stem()?.to_string_lossy().into_owned()))
                .unwrap_or_default(),
        }
    }
}
