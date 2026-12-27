//! `cargo parallax dev <target>`: runs the app and changes it as its files are saved (docs/cli-dev.md).
//!
//! One loop on one thread takes [`Event`]s: saved files, keys, the lines and the end of the programs it runs, an app that
//! answers. Those come from threads that only send. The programs are `dx serve` where the target takes hot patches, else
//! this same `cargo parallax` with `run` and `build`; the app is reached as `cargo parallax inspect` reaches it.

mod dx;
mod keys;
mod patchable;
mod process;
mod shape;
mod watch;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant, SystemTime};

use base64::Engine as _;
use parallax_inspect::protocol::{Change, FrameTimes, Outcome, Request, Shown};

use crate::cargo::App;
use crate::config::Config;
use crate::error::CliError;
use crate::inspect::find::{self, Connection, Started};
use dx::Said;
use keys::Key;
use process::Process;
use watch::{Files, Kind};

/// How a target takes a change of code.
struct Row {
    /// As `cargo parallax run` names it.
    target: &'static str,
    /// dx's flag for it, where GPUI takes hot patches; the web, Android and an iPhone have none (docs/hot-reload.md).
    patches: Option<&'static str>,
    rebuild: Rebuild,
}

/// How a new build takes the old one's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rebuild {
    /// Built beside the running app, which ends once that worked.
    ThenRestart,
    /// `run` does it all, and holds the app: the new one takes the old one's place while it runs.
    RunAgain,
    /// `run` does it all, and ends once the new app is started. Until then the old one answers.
    InstallAgain,
    /// Built into the folder that is served; the page loads again.
    ThenReloadPage,
}

/// To add a target: a row.
const ROWS: [Row; 6] = [
    Row {
        target: "linux",
        patches: Some("--linux"),
        rebuild: Rebuild::ThenRestart,
    },
    Row {
        target: "macos",
        patches: Some("--macos"),
        rebuild: Rebuild::ThenRestart,
    },
    Row {
        target: "windows",
        patches: Some("--windows"),
        rebuild: Rebuild::ThenRestart,
    },
    Row {
        target: "ios",
        patches: Some("--ios"),
        rebuild: Rebuild::RunAgain,
    },
    Row {
        target: "android",
        patches: None,
        rebuild: Rebuild::InstallAgain,
    },
    Row {
        target: "web",
        patches: None,
        rebuild: Rebuild::ThenReloadPage,
    },
];

/// What the loop hears.
pub enum Event {
    Saved(watch::Change),
    Key(Key),
    /// A line a program printed.
    Line {
        process: u32,
        text: String,
    },
    /// A program and all it started are done printing.
    Ended {
        process: u32,
    },
    /// The app started by attempt `attempt` answers and has drawn.
    Attached {
        attempt: u32,
        connection: Box<Connection>,
    },
    /// Ctrl-C, or the terminal closed.
    Stop,
}

/// Something that was asked for, until it is done.
#[derive(Clone)]
struct Job {
    /// What changed, as the status line says it.
    what: String,
    at: Instant,
}

/// Where the app is.
enum Stage {
    /// Being built and started; none runs.
    Starting(Job),
    Running,
    /// Running, while its next build is made.
    Building {
        job: Job,
        build: Process,
        /// Saved meanwhile: built next.
        next: Option<Job>,
    },
    /// Running, waiting for dx's patch of what was saved.
    Patching(Job),
    /// The build failed or the app ended; the next change starts it.
    Down,
}

struct Dev<'a> {
    app_dir: &'a Path,
    app: App,
    files: Files,
    row: &'static Row,
    /// dx's flag, when it runs the app.
    patches: Option<&'static str>,
    /// The root file of the app's bin, the one crate dx patches.
    main: PathBuf,
    run_flags: &'a [String],
    app_args: &'a [String],
    device: Option<&'a str>,
    /// What its session is called on this machine.
    name: String,
    events: Sender<Event>,
    stage: Stage,
    /// What holds the app: dx, `run`, or the web's server.
    runner: Option<Process>,
    link: Option<Connection>,
    /// The attempt to reach the app that counts; threads of older ones stop.
    attempt: Arc<AtomicU32>,
    /// Each Rust file as it was built last.
    sources: HashMap<PathBuf, String>,
    /// The theme, strings and pictures saved since the start, by what the app calls them: a new process has the ones it was
    /// built with.
    changed: BTreeMap<String, Kind>,
    /// The compiler's errors since the last build began.
    errors: Vec<String>,
}

/// The lines of a compiler's error the app shows; the terminal has them all.
const SHOWN_ERRORS: usize = 12;
/// How often the app is looked for: on a phone each look is an adb command.
const LOOK: Duration = Duration::from_millis(100);
const LOOK_AT_PHONE: Duration = Duration::from_millis(500);

/// `dev …` as the `run …` it is a kind of; `None` for another command.
pub fn parse(args: &[String]) -> Option<Vec<String>> {
    let (first, rest) = crate::args_after_parallax(args).split_first()?;
    (first == "dev").then(|| {
        let run = std::iter::once("run".to_owned());
        run.chain(rest.iter().cloned()).collect()
    })
}

/// Runs the loop until `q`, Ctrl-C or the app's own end. `flags`: `run <target>`'s, and `--install-dx`.
pub fn command(
    app_dir: &Path,
    config: &Config,
    target: &str,
    flags: &[String],
    app_args: &[String],
) -> Result<(), CliError> {
    let usage = |what: &str| Err(CliError::Usage(what.to_owned()));
    if flags.iter().any(|flag| flag == "--release") {
        return usage("dev runs a debug build: not with --release");
    }
    let Some(row) = ROWS.iter().find(|row| row.target == target) else {
        return usage("dev has no such target");
    };
    let (dx_flags, run_flags): (Vec<String>, Vec<String>) = flags
        .iter()
        .filter(|flag| *flag != "--inspect")
        .cloned()
        .partition(|flag| flag == "--install-dx");
    if !dx_flags.is_empty() {
        dx::install()?;
    }
    let named = |name: &str| {
        let at = run_flags.iter().position(|flag| flag == name)?;
        Some(run_flags.get(at + 1).map(String::as_str))
    };
    let iphone = row.target == "ios" && named("--device").is_some();
    let device = named("--simulator").or(named("--device")).flatten();
    let app = App::find(app_dir)?;
    let (events, heard) = channel();
    let files = Files::of(app_dir, &app, config)?;
    let bin = app.package.bin()?;
    let main = app
        .package
        .targets
        .iter()
        .find(|target| target.name == bin && target.crate_types == ["bin"])
        .map(|target| target.src_path.clone())
        .unwrap_or_default();
    let main = main.canonicalize().unwrap_or(main);
    let patches = match row.patches {
        Some(_)
            if app.package.targets.iter().any(|target| target.is_lib())
                && patchable::files(&main).len() == 1 =>
        {
            say(
                "no hot patches: the app's code is in its library, which dx does not patch (docs/cli-dev.md); each change of code is a new build",
            );
            None
        }
        // dx runs the booted simulator only, and signs for no iPhone here.
        Some(_) if row.target == "ios" && (iphone || device.is_some()) => {
            say(
                "a named device: each change of code is a new build (dx takes the booted simulator)",
            );
            None
        }
        Some(flag) => match dx::find() {
            Ok(_) => Some(flag),
            Err(why) => {
                say(&format!("no hot patches: {why}"));
                say("until then each change of code is a new build");
                None
            }
        },
        None => None,
    };
    if iphone {
        say(
            "an iPhone can't be reached from here: a theme, a string or a picture is a new build too",
        );
    }
    if patches == Some("--ios") {
        dx::booted_simulator()?;
    }
    let _watcher = files.watch(&events)?;
    let stop = events.clone();
    ctrlc::set_handler(move || {
        // The loop is gone: so is the process, any moment.
        let _ = stop.send(Event::Stop);
    })
    .map_err(|error| CliError::Dev(format!("cannot catch Ctrl-C: {error}")))?;
    let _terminal = keys::listen(&events);
    let mut dev = Dev {
        app_dir,
        name: match row.rebuild {
            Rebuild::ThenReloadPage => config.name.clone(),
            Rebuild::ThenRestart => bin,
            Rebuild::RunAgain | Rebuild::InstallAgain => String::new(),
        },
        sources: files
            .sources()
            .into_iter()
            .filter_map(|file| Some((file.clone(), std::fs::read_to_string(&file).ok()?)))
            .collect(),
        app,
        files,
        row,
        patches,
        main,
        run_flags: &run_flags,
        app_args,
        device,
        events,
        stage: Stage::Down,
        runner: None,
        link: None,
        attempt: Arc::default(),
        changed: BTreeMap::new(),
        errors: Vec::new(),
    };
    say(&format!("{} (keys: {})", row.target, keys::help()));
    dev.start(Job::now("the app"))?;
    for event in heard {
        if dev.take(event)? == Next::Leave {
            break;
        }
    }
    Ok(())
}

#[derive(PartialEq, Eq)]
enum Next {
    Go,
    Leave,
}

impl Job {
    fn now(what: &str) -> Self {
        Self {
            what: what.to_owned(),
            at: Instant::now(),
        }
    }

    /// The status line: what changed, how it was applied, how long that took.
    fn done(&self, how: &str) {
        say(&format!(
            "{}: {how}, {} ms",
            self.what,
            self.at.elapsed().as_millis()
        ));
    }
}

fn say(text: &str) {
    println!("cargo parallax dev: {text}");
}

impl Dev<'_> {
    fn take(&mut self, event: Event) -> Result<Next, CliError> {
        match event {
            Event::Stop | Event::Key(Key::Quit) => return Ok(Next::Leave),
            Event::Key(Key::Reload) => {
                self.send_changed();
                if self.patches.is_none() {
                    self.build(Job::now("reload"))?;
                }
            }
            Event::Key(Key::Restart) => self.restart(Job::now("restart"))?,
            Event::Saved(change) => self.saved(&change)?,
            Event::Line { process, text } => self.line(process, &text),
            Event::Ended { process } => return self.ended(process),
            Event::Attached {
                attempt,
                connection,
            } => {
                if attempt == self.attempt.load(Ordering::Relaxed) {
                    self.attached(*connection);
                }
            }
        }
        Ok(Next::Go)
    }

    /// `cargo parallax <verb> <target>`, this same program.
    fn own(&self, verb: &str, flags: &[String]) -> Result<Command, CliError> {
        let program = std::env::current_exe().map_err(|source| CliError::Io {
            path: "cargo-parallax".into(),
            source,
        })?;
        let mut cmd = Command::new(program);
        cmd.args([verb, self.row.target, "--inspect"])
            .args(flags)
            .current_dir(self.app_dir);
        if verb == "run" && !self.app_args.is_empty() {
            cmd.arg("--").args(self.app_args);
        }
        Ok(cmd)
    }

    fn spawn(&self, mut cmd: Command) -> Result<Process, CliError> {
        Process::start(&mut cmd, dx::FIX, &self.events)
    }

    /// Builds and starts the app where none runs.
    fn start(&mut self, job: Job) -> Result<(), CliError> {
        // First, so that two never run at once.
        self.runner = None;
        self.link = None;
        self.errors.clear();
        if self.row.rebuild != Rebuild::InstallAgain {
            self.look_for_app(SystemTime::now());
        }
        let cmd = match self.patches {
            Some(platform) => dx::serve(&self.app, platform, self.app_args)?,
            None => self.own("run", self.run_flags)?,
        };
        self.runner = Some(self.spawn(cmd)?);
        self.stage = Stage::Starting(job);
        Ok(())
    }

    fn restart(&mut self, job: Job) -> Result<(), CliError> {
        match (self.patches, self.row.rebuild) {
            (Some(_), _) | (None, Rebuild::ThenRestart) => self.start(job),
            (None, Rebuild::RunAgain | Rebuild::InstallAgain | Rebuild::ThenReloadPage) => {
                self.build(job)
            }
        }
    }

    /// Makes a new build while the app runs on.
    fn build(&mut self, job: Job) -> Result<(), CliError> {
        if let Stage::Building { next, .. } = &mut self.stage {
            *next = Some(job);
            return Ok(());
        }
        if matches!(self.stage, Stage::Down) && self.row.rebuild != Rebuild::ThenReloadPage {
            return self.start(job);
        }
        self.errors.clear();
        let build = match self.row.rebuild {
            Rebuild::RunAgain => {
                self.look_for_app(SystemTime::now());
                self.own("run", self.run_flags)?
            }
            Rebuild::InstallAgain => self.own("run", self.run_flags)?,
            Rebuild::ThenRestart | Rebuild::ThenReloadPage => self.own("build", &[])?,
        };
        say(&format!("{}: building", job.what));
        self.stage = Stage::Building {
            job,
            build: self.spawn(build)?,
            next: None,
        };
        Ok(())
    }

    /// Looks for the app that is about to start until it answers and has drawn, or a later look replaces this one.
    fn look_for_app(&self, after: SystemTime) {
        let attempt = self.attempt.fetch_add(1, Ordering::Relaxed) + 1;
        let (current, events) = (self.attempt.clone(), self.events.clone());
        // Checked by `run`'s own table before.
        let Ok(target) = find::target(self.row.target) else {
            return;
        };
        let (device, app_dir) = (self.device.map(str::to_owned), self.app_dir.to_path_buf());
        let name = self.name.clone();
        let pause = match self.row.target {
            "android" => LOOK_AT_PHONE,
            _ => LOOK,
        };
        std::thread::spawn(move || {
            while current.load(Ordering::Relaxed) == attempt {
                let started = Started {
                    target,
                    device: device.as_deref(),
                    app_dir: &app_dir,
                    name: &name,
                    after,
                };
                if let Some(mut connection) = started.connect()
                    && has_drawn(&mut connection)
                {
                    // The receiver goes with the loop.
                    let _ = events.send(Event::Attached {
                        attempt,
                        connection: Box::new(connection),
                    });
                    return;
                }
                std::thread::sleep(pause);
            }
        });
    }

    fn attached(&mut self, connection: Connection) {
        self.link = Some(connection);
        match std::mem::replace(&mut self.stage, Stage::Running) {
            Stage::Starting(job) | Stage::Patching(job) => job.done("started"),
            // `run` again: its app has taken the old one's place.
            Stage::Building { job, build, next } if self.row.rebuild == Rebuild::RunAgain => {
                job.done("installed again");
                self.runner = Some(build);
                if let Some(next) = next
                    && let Err(error) = self.build(next)
                {
                    say(&error.to_string());
                }
            }
            // The app from before the build, only now, or its page loaded again by hand.
            building @ Stage::Building { .. } => self.stage = building,
            Stage::Running | Stage::Down => {}
        }
        self.show_problem("the build", None);
        self.send_changed();
    }

    fn line(&mut self, process: u32, text: &str) {
        let from_dx = self.patches.is_some()
            && self
                .runner
                .as_ref()
                .is_some_and(|runner| runner.id == process);
        let text = match from_dx {
            true => dx::plain(text),
            false => text,
        };
        match dx::said(text).filter(|_| from_dx) {
            Some(Said::Chatter) => return,
            Some(Said::Patched) => {
                // With no job it patched for a file sent as data: nothing to say.
                if let Stage::Patching(job) = &self.stage {
                    job.done("patched");
                    self.stage = Stage::Running;
                    self.show_problem("the build", None);
                }
                return;
            }
            Some(Said::Rebuilding) => {
                self.link = None;
                self.look_for_app(SystemTime::now());
                if let Stage::Running = self.stage {
                    self.stage = Stage::Patching(Job::now("the app"));
                }
            }
            Some(Said::Failed) => {
                println!("{text}");
                self.build_failed();
                return;
            }
            None => {}
        }
        // dx leaves out the `error` a compiler's message begins with, so all it says while it makes a patch counts.
        let begins =
            text.starts_with("error") || matches!(self.stage, Stage::Patching(_)) && from_dx;
        if self.errors.len() < SHOWN_ERRORS && (begins || !self.errors.is_empty()) {
            self.errors.push(text.to_owned());
        }
        println!("{text}");
    }

    /// The new build does not compile: the app runs on as it is, and says so.
    fn build_failed(&mut self) {
        let stage = std::mem::replace(&mut self.stage, Stage::Running);
        let (what, next) = match stage {
            Stage::Starting(job) => {
                self.stage = Stage::Down;
                (job.what, None)
            }
            Stage::Building { job, next, .. } => (job.what, next),
            Stage::Patching(job) => (job.what, None),
            Stage::Running => ("the app".to_owned(), None),
            Stage::Down => {
                self.stage = Stage::Down;
                return;
            }
        };
        say(&format!(
            "{what}: does not build; waiting for the next change"
        ));
        self.show_problem("the build", Some(self.errors.join("\n")));
        if let Some(next) = next
            && let Err(error) = self.build(next)
        {
            say(&error.to_string());
        }
    }

    fn ended(&mut self, process: u32) -> Result<Next, CliError> {
        if let Stage::Building { build, .. } = &mut self.stage
            && build.id == process
        {
            return match build.succeeded() {
                true => self.built(),
                false => {
                    self.build_failed();
                    Ok(Next::Go)
                }
            };
        }
        let Some(runner) = self.runner.as_mut().filter(|runner| runner.id == process) else {
            // One that was replaced.
            return Ok(Next::Go);
        };
        let well = runner.succeeded();
        if self.row.rebuild == Rebuild::InstallAgain && well {
            self.look_for_app(SystemTime::now());
            return Ok(Next::Go);
        }
        self.runner = None;
        self.link = None;
        match self.stage {
            Stage::Starting(_) => {
                self.build_failed();
                Ok(Next::Go)
            }
            // The build goes on: where `run` installs, installing is what ended the app.
            Stage::Building { .. } => Ok(Next::Go),
            Stage::Running if well => {
                say("the app ended");
                Ok(Next::Leave)
            }
            Stage::Running | Stage::Patching(_) | Stage::Down => {
                say("the app ended with an error; waiting for the next change");
                self.stage = Stage::Down;
                Ok(Next::Go)
            }
        }
    }

    /// The build beside the running app worked.
    fn built(&mut self) -> Result<Next, CliError> {
        let Stage::Building { job, next, .. } = std::mem::replace(&mut self.stage, Stage::Running)
        else {
            return Ok(Next::Go);
        };
        match self.row.rebuild {
            Rebuild::ThenRestart => self.start(job)?,
            // Its server ended meanwhile.
            Rebuild::ThenReloadPage if self.runner.is_none() => self.start(job)?,
            // It ended before its app answered: the app did not stay.
            Rebuild::RunAgain => self.stage = Stage::Down,
            // Installed and started: what is left is that it answers.
            Rebuild::InstallAgain => {
                self.link = None;
                self.look_for_app(SystemTime::now());
                self.stage = Stage::Starting(job);
            }
            Rebuild::ThenReloadPage => {
                let reloads = self.send(Change::ReloadPage).is_ok();
                self.look_for_app(SystemTime::UNIX_EPOCH);
                match reloads {
                    true => self.stage = Stage::Starting(job),
                    false => job.done("built; no page is open"),
                }
            }
        }
        if let Some(next) = next {
            self.build(next)?;
        }
        Ok(Next::Go)
    }

    fn saved(&mut self, change: &watch::Change) -> Result<(), CliError> {
        let mut code = Vec::new();
        // The file, and why no patch will do where that needs saying.
        let mut restart = None;
        let patchable = self.patches.map(|_| patchable::files(&self.main));
        let mut data = BTreeMap::new();
        for file in &change.files {
            let shown = file
                .strip_prefix(self.app_dir)
                .unwrap_or(file)
                .display()
                .to_string();
            match self.files.kind(file) {
                None => {}
                Some(Kind::Theme) => {
                    data.insert(watch::THEME.to_owned(), Kind::Theme);
                }
                Some(Kind::Strings) => {
                    data.insert(watch::LOCALES.to_owned(), Kind::Strings);
                }
                Some(Kind::Picture(path)) => {
                    data.insert(path.clone(), Kind::Picture(path));
                }
                Some(Kind::Build) => restart = Some((shown, None)),
                Some(Kind::Code) => {
                    let after = std::fs::read_to_string(file).unwrap_or_default();
                    let before = self.sources.insert(file.clone(), after.clone());
                    if before.as_ref() == Some(&after) {
                        // Saved with nothing changed.
                        continue;
                    }
                    if patchable
                        .as_ref()
                        .is_some_and(|files| !files.contains(file))
                    {
                        restart = Some((
                            shown.clone(),
                            Some(
                                "it is not one of the bin's own modules, all that dx patches"
                                    .into(),
                            ),
                        ));
                    } else if let Some(item) =
                        before.and_then(|before| shape::changed(&before, &after))
                    {
                        restart = Some((
                            shown.clone(),
                            Some(format!(
                                "`{item}` has another shape, which no patch can give the running app"
                            )),
                        ));
                    }
                    code.push(shown);
                }
            }
        }
        for (name, kind) in data {
            let job = Job {
                what: name.clone(),
                at: change.at,
            };
            self.changed.insert(name.clone(), kind.clone());
            self.show_data(&name, &kind, Some(&job));
        }
        let job = |what: String| Job {
            what,
            at: change.at,
        };
        match (restart, self.patches) {
            (Some((file, Some(why))), Some(_)) => {
                say(&format!("{file}: {why}; starting the app again"));
                self.start(job(file))
            }
            (Some((file, _)), _) => match self.patches {
                Some(_) => self.start(job(file)),
                None => self.build(job(file)),
            },
            (None, _) if code.is_empty() => Ok(()),
            (None, None) => self.build(job(code.join(", "))),
            (None, Some(_)) => {
                match self.stage {
                    // dx drops what is saved before its first build is done.
                    Stage::Down | Stage::Starting(_) => {
                        return self.start(job(code.join(", ")));
                    }
                    Stage::Running | Stage::Patching(_) => {
                        self.errors.clear();
                        self.stage = Stage::Patching(job(code.join(", ")));
                    }
                    // Never with dx.
                    Stage::Building { .. } => {}
                }
                Ok(())
            }
        }
    }

    fn send_changed(&mut self) {
        for (name, kind) in self.changed.clone() {
            self.show_data(&name, &kind, None);
        }
    }

    /// Reads the file and puts it into the running app; `job` gets the status line.
    fn show_data(&mut self, name: &str, kind: &Kind, job: Option<&Job>) {
        if self.link.is_none() {
            // The app gets it once it answers.
            return;
        }
        let change = match self.read_data(name, kind) {
            Ok(change) => change,
            Err(problem) => {
                say(&format!("{name}: {problem}; the last good one stays"));
                self.show_problem(name, Some(problem));
                return;
            }
        };
        if matches!(change, Change::Strings { .. }) {
            // The one kind read here and not by the app.
            self.show_problem(name, None);
        }
        let asked = Instant::now();
        match (self.send(change), job) {
            (Ok(shown), Some(job)) => match shown.after_ms {
                Some(after_ms) => say(&format!(
                    "{name}: shown, {:.0} ms",
                    asked.duration_since(job.at).as_secs_f32() * 1000. + after_ms
                )),
                None => say(&format!("{name}: sent; the app draws nothing now")),
            },
            (Ok(_), None) => {}
            (Err(problem), _) => say(&format!("{name}: {problem}; the last good one stays")),
        }
    }

    fn read_data(&self, name: &str, kind: &Kind) -> Result<Change, String> {
        let said = |error: std::io::Error| error.to_string();
        match kind {
            Kind::Theme => {
                let text = std::fs::read_to_string(self.app_dir.join(name)).map_err(said)?;
                Ok(Change::Theme {
                    file: name.to_owned(),
                    text,
                })
            }
            Kind::Strings => {
                // As `i18n!` reads them.
                let folder = self.app_dir.join(name).display().to_string();
                let strings = rust_i18n_support::try_load_locales(&folder, |_| false, true)?;
                Ok(Change::Strings { strings })
            }
            Kind::Picture(path) => {
                let bytes = std::fs::read(self.files.asset(path)).map_err(said)?;
                Ok(Change::Picture {
                    path: path.clone(),
                    base64: base64::engine::general_purpose::STANDARD.encode(bytes),
                })
            }
            Kind::Code | Kind::Build => Err("not data".into()),
        }
    }

    /// Shows in the app what is wrong with `file`, or that nothing is any more.
    fn show_problem(&mut self, file: &str, problem: Option<String>) {
        // An app that can't show it: the terminal has it.
        let _ = self.send(Change::Problem {
            file: file.to_owned(),
            problem,
        });
    }

    fn send(&mut self, change: Change) -> Result<Shown, String> {
        let Some(link) = &mut self.link else {
            return Err("the app does not answer".into());
        };
        match link.client.request(None, Request::Change { change }) {
            Ok(Outcome::Done { value }) => {
                serde_json::from_value(value).map_err(|error| error.to_string())
            }
            Ok(Outcome::Failed { error }) => Err(error.to_string()),
            Err(error) => {
                self.link = None;
                Err(error.to_string())
            }
        }
    }
}

/// Whether the app at the other end has drawn a frame. The web's end answers before its page does.
fn has_drawn(connection: &mut Connection) -> bool {
    match connection.client.request(None, Request::FrameTimes) {
        Ok(Outcome::Done { value }) => {
            serde_json::from_value::<FrameTimes>(value).is_ok_and(|times| times.frames > 0)
        }
        Ok(Outcome::Failed { .. }) | Err(_) => false,
    }
}
