//! Finds the running app and attaches to it. An app built with `--inspect` leaves its port and token in a file only its
//! user can read (`parallax_inspect::session`); where that file is, and how the port is reached, depends on where it runs.

use std::path::Path;
use std::process::Command;
use std::time::SystemTime;

use base64::Engine as _;
use parallax_inspect::client::Client;
use parallax_inspect::protocol::{Failure, Outcome, Request, Screenshot};
use parallax_inspect::session::{self, Session};

use crate::cargo::capture;
use crate::config::Config;
use crate::error::CliError;

/// A kind of place an app runs.
#[derive(Clone, Copy, PartialEq)]
pub enum Target {
    /// This machine: a desktop app, or the web's dev server for its page; the platform the app says it is on.
    Here(&'static str),
    /// A phone or an emulator, through adb.
    Android,
    /// An iOS simulator: the booted one, when `--device` names none.
    Ios,
}

/// `--on` → where that is. To add a target: a row.
const TARGETS: [(&str, Target); 6] = [
    ("linux", Target::Here("linux")),
    ("macos", Target::Here("macos")),
    ("windows", Target::Here("windows")),
    ("web", Target::Here("web")),
    ("android", Target::Android),
    ("ios", Target::Ios),
];

pub fn target(name: &str) -> Result<Target, CliError> {
    TARGETS
        .iter()
        .find(|(target, _)| *target == name)
        .map(|(_, target)| *target)
        .ok_or_else(|| {
            let names = TARGETS.map(|(name, _)| name).join(", ");
            CliError::Inspect(format!("--on {name:?}: one of {names}"))
        })
}

/// Which app.
#[derive(Clone, Default)]
pub struct Where {
    /// `None`: any on this machine.
    pub target: Option<Target>,
    /// An Android serial, or a simulator's udid.
    pub device: Option<String>,
    /// The process, when several run.
    pub pid: Option<u64>,
}

/// An attached app.
pub struct Connection {
    pub client: Client,
    phone: Option<Phone>,
}

/// What an app on an Android phone needs besides the client.
struct Phone {
    /// `adb exec-out screencap -p`.
    screencap: Command,
    /// Kept while the client is.
    _forward: Forward,
}

impl Connection {
    /// Asks the app; the one thing asked elsewhere is an Android phone's picture, which is adb's of the whole screen: an
    /// emulator's OpenGL gives an app no pixels back.
    pub fn request(
        &mut self,
        window: Option<u64>,
        request: Request,
    ) -> Result<Outcome, parallax_inspect::Error> {
        match (&mut self.phone, &request) {
            (Some(phone), Request::Screenshot) => Ok(phone.screenshot()),
            _ => self.client.request(window, request),
        }
    }

    /// What a screenshot shows.
    pub fn screenshot_shows(&self) -> &'static str {
        match self.phone {
            Some(_) => "the whole screen, by adb",
            None => "the window",
        }
    }
}

impl Phone {
    fn screenshot(&mut self) -> Outcome {
        let png = self.screencap.output().map(|out| out.stdout);
        let png = png.unwrap_or_default();
        // A PNG's size: two big-endian numbers after its signature and its first chunk's length and name.
        let size = png
            .strip_prefix(b"\x89PNG\r\n\x1a\n")
            .and_then(|rest| rest.get(8..16))
            .and_then(|size| Some(size.as_chunks::<4>().0).filter(|size| size.len() == 2))
            .map(|size| [u32::from_be_bytes(size[0]), u32::from_be_bytes(size[1])]);
        match size {
            Some([width, height]) => Outcome::Done {
                value: serde_json::json!(Screenshot {
                    width,
                    height,
                    png_base64: base64::engine::general_purpose::STANDARD.encode(&png),
                }),
            },
            None => Outcome::Failed {
                error: Failure::NotAvailable {
                    what: "a screenshot".into(),
                    reason: "`adb exec-out screencap -p` gave no picture".into(),
                },
            },
        }
    }
}

/// A port of this machine that adb takes to the phone's; given back when dropped.
struct Forward {
    port: u16,
    remove: Command,
}

impl Drop for Forward {
    fn drop(&mut self) {
        // An unplugged phone has already dropped it.
        let _ = self.remove.output();
    }
}

const ADB_FIX: &str = "Install the Android SDK's platform-tools";
const XCRUN_FIX: &str = "The iOS simulator needs a Mac with Xcode";

/// How to get an app that can be found, for every error that found none.
const START_ONE: &str = "start it with: cargo parallax run <target> --inspect";

pub fn connect(place: &Where, app_dir: &Path) -> Result<Connection, CliError> {
    match place.target {
        Some(Target::Android) => android(place.device.as_deref(), &app_id(app_dir)?),
        Some(Target::Ios) => ios(place.device.as_deref(), &app_id(app_dir)?),
        Some(Target::Here(platform)) => here(Some(platform), place.pid),
        None => here(None, place.pid),
    }
}

fn failed(what: impl std::fmt::Display) -> CliError {
    CliError::Inspect(what.to_string())
}

/// The app's id, from its parallax.toml: what its phone knows it by.
fn app_id(app_dir: &Path) -> Result<String, CliError> {
    let config: Config = crate::read_config(app_dir)?;
    Ok(config.id)
}

/// The apps on this machine; the one that answers, when there is one.
fn here(platform: Option<&str>, pid: Option<u64>) -> Result<Connection, CliError> {
    let folder = session::desktop_folder().map_err(failed)?;
    let mut attached = Vec::new();
    for (file, session) in Session::read_all(&folder) {
        if platform.is_some_and(|platform| platform != session.app.platform)
            || pid.is_some_and(|pid| pid != u64::from(session.app.pid))
        {
            continue;
        }
        match Client::attach(session.port, &session.token) {
            Ok(client) => attached.push(client),
            // Nobody listens: the app ended without taking its file along.
            Err(parallax_inspect::Error::Io(error))
                if error.kind() == std::io::ErrorKind::ConnectionRefused =>
            {
                let _ = std::fs::remove_file(file);
            }
            // Another program has the port of an app that ended, and hung up on our token.
            Err(parallax_inspect::Error::Closed) => {}
            Err(error) => return Err(failed(error)),
        }
    }
    match attached.len() {
        1 => Ok(Connection {
            client: attached.remove(0),
            phone: None,
        }),
        0 => Err(failed(format!(
            "no running app to inspect on this machine; {START_ONE} (for a phone also: --on android, --on ios)"
        ))),
        _ => {
            let apps: Vec<String> = attached
                .iter()
                .map(|client| {
                    let app = &client.app;
                    format!("--pid {} ({}, {})", app.pid, app.name, app.platform)
                })
                .collect();
            Err(failed(format!(
                "several apps run; pick one: {}",
                apps.join(", ")
            )))
        }
    }
}

/// The file through `run-as`, which reads a debuggable app's folder as the app; the port through `adb forward`.
fn android(device: Option<&str>, id: &str) -> Result<Connection, CliError> {
    let adb = crate::android::adb(device)?;
    // One word for the phone's shell; `id` is letters, digits, dots and underscores (config.rs checks it).
    let read = format!(
        "run-as {id} sh -c 'cat /data/data/{id}/{}/*.json'",
        session::FOLDER
    );
    let file = adb()
        .args(["shell", &read])
        .output()
        .ok()
        .and_then(|out| serde_json::from_slice::<Session>(&out.stdout).ok())
        .ok_or_else(|| failed(format!("{id} does not run on the phone; {START_ONE}")))?;
    let to = format!("tcp:{}", file.port);
    let port = capture(
        adb().args(["forward", "tcp:0", &to]),
        "adb forward",
        ADB_FIX,
    )?;
    let port: u16 = String::from_utf8_lossy(&port)
        .trim()
        .parse()
        .map_err(|_| failed("adb forward named no port"))?;
    let mut remove = adb();
    remove.args(["forward", "--remove", &format!("tcp:{port}")]);
    let forward = Forward { port, remove };
    let client = Client::attach(forward.port, &file.token)
        .map_err(|error| failed(format!("{id}: {error}; {START_ONE}")))?;
    let mut screencap = adb();
    screencap.args(["exec-out", "screencap", "-p"]);
    Ok(Connection {
        client,
        phone: Some(Phone {
            screencap,
            _forward: forward,
        }),
    })
}

/// The app `cargo parallax dev` started, once it listens. Asked again and again while it is built, so it says nothing of
/// an app that is not there yet.
pub struct Started<'a> {
    pub target: Target,
    pub device: Option<&'a str>,
    pub app_dir: &'a Path,
    /// What its program's name starts with on this machine: `dx` adds to it. The web's is the app's name.
    pub name: &'a str,
    /// Its session is no older.
    pub after: SystemTime,
}

impl Started<'_> {
    pub fn connect(&self) -> Option<Connection> {
        match self.target {
            Target::Android => android(self.device, &app_id(self.app_dir).ok()?).ok(),
            Target::Ios => {
                // dx gives the app an id of its own, so by what is new and not by the id.
                let home = Command::new("xcrun")
                    .args(["simctl", "getenv", self.device.unwrap_or("booted"), "HOME"])
                    .output()
                    .ok()?;
                let apps = Path::new(String::from_utf8_lossy(&home.stdout).trim())
                    .join("Containers/Data/Application");
                std::fs::read_dir(apps).ok()?.flatten().find_map(|app| {
                    self.newest(&app.path().join("tmp").join(session::FOLDER), "ios")
                })
            }
            Target::Here(platform) => self.newest(&session::desktop_folder().ok()?, platform),
        }
    }

    fn newest(&self, folder: &Path, platform: &str) -> Option<Connection> {
        Session::read_all(folder)
            .into_iter()
            .filter(|(file, session)| {
                let made = file.metadata().and_then(|file| file.modified());
                session.app.platform == platform
                    && session.app.name.starts_with(self.name)
                    && made.is_ok_and(|made| made >= self.after)
            })
            .find_map(|(_, session)| Client::attach(session.port, &session.token).ok())
            .map(|client| Connection {
                client,
                phone: None,
            })
    }
}

/// The simulator's app shares the Mac's loopback, and its folder is one of the Mac's.
fn ios(simulator: Option<&str>, id: &str) -> Result<Connection, CliError> {
    let simulator = simulator.unwrap_or("booted");
    let container = capture(
        Command::new("xcrun").args(["simctl", "get_app_container", simulator, id, "data"]),
        "xcrun simctl get_app_container",
        XCRUN_FIX,
    )?;
    let folder = Path::new(String::from_utf8_lossy(&container).trim())
        .join("tmp")
        .join(session::FOLDER);
    let client = Session::read_all(&folder)
        .into_iter()
        .find_map(|(_, session)| Client::attach(session.port, &session.token).ok())
        .ok_or_else(|| failed(format!("{id} does not run in the simulator; {START_ONE}")))?;
    Ok(Connection {
        client,
        phone: None,
    })
}
