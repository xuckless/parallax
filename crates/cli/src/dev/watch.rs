//! Which files the dev loop follows, and what a change to each means.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

use notify::{EventKind, RecursiveMode, Watcher as _};

use super::Event;
use crate::cargo::App;
use crate::config::Config;
use crate::error::CliError;

/// The theme file, next to parallax.toml (docs/theme-file.md).
pub const THEME: &str = "theme.toml";
/// The app's translations, where `rust-i18n` looks for them.
pub const LOCALES: &str = "locales";
/// The picture files `parallax::asset_image` draws. To follow another kind GPUI decodes: its ending.
const PICTURES: [&str; 8] = ["avif", "bmp", "gif", "jpeg", "jpg", "png", "svg", "webp"];
/// Files that change what is built, wherever they are in a crate.
const MANIFESTS: [&str; 3] = ["Cargo.toml", "build.rs", "parallax.toml"];
/// An editor writes a file in several steps; they count as one change when no longer apart than this.
const SETTLED: Duration = Duration::from_millis(20);

/// What a saved file is to the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Its theme file.
    Theme,
    /// Its translations.
    Strings,
    /// A picture it ships, by its path inside the assets.
    Picture(String),
    /// Rust, and what is beside it to be included.
    Code,
    /// What only a new build takes in: a manifest, another file the app ships.
    Build,
}

/// Saved files, and when the first of them was.
pub struct Change {
    pub files: Vec<PathBuf>,
    pub at: Instant,
}

/// The crates of the app that are edited here.
pub struct Files {
    app: PathBuf,
    assets: Option<PathBuf>,
    /// Each crate's folder, the app's first.
    crates: Vec<PathBuf>,
    /// Cargo's output, often inside a crate's folder.
    output: PathBuf,
}

impl Files {
    /// The app and every crate it depends on by path.
    pub fn of(app_dir: &Path, app: &App, config: &Config) -> Result<Self, CliError> {
        let real = |path: &Path| {
            path.canonicalize().map_err(|source| CliError::Io {
                path: path.to_path_buf(),
                source,
            })
        };
        let root = real(app_dir)?;
        let mut crates = vec![root.clone()];
        for package in app.local_dependencies() {
            if let Some(folder) = package.manifest_path.parent() {
                let folder = real(folder)?;
                if !crates.contains(&folder) {
                    crates.push(folder);
                }
            }
        }
        Ok(Self {
            assets: config.assets.as_ref().map(|assets| root.join(assets)),
            app: root,
            crates,
            output: std::path::absolute(&app.metadata.target_directory)
                .unwrap_or_else(|_| app.metadata.target_directory.clone()),
        })
    }

    /// What `file` is; `None`: nothing the app is made of.
    pub fn kind(&self, file: &Path) -> Option<Kind> {
        if file.starts_with(&self.output) {
            return None;
        }
        let name = file.file_name()?.to_str()?;
        // An editor's own: it writes beside the file and renames.
        let own = name.starts_with('.') || name.ends_with('~') || name.contains(".tmp");
        if own || !file.exists() {
            return None;
        }
        if let Some(inside) = self
            .assets
            .as_ref()
            .and_then(|assets| file.strip_prefix(assets).ok())
        {
            let ending = file.extension()?.to_str()?.to_ascii_lowercase();
            let parts: Vec<_> = inside.iter().map(|part| part.to_string_lossy()).collect();
            return Some(match PICTURES.contains(&ending.as_str()) {
                true => Kind::Picture(parts.join("/")),
                false => Kind::Build,
            });
        }
        if file == self.app.join(THEME) {
            return Some(Kind::Theme);
        }
        if file.starts_with(self.app.join(LOCALES)) {
            return Some(Kind::Strings);
        }
        let folder = self.crates.iter().find(|folder| file.starts_with(folder))?;
        if MANIFESTS.contains(&name) {
            return Some(Kind::Build);
        }
        if file.extension().is_some_and(|ending| ending == "rs") {
            return Some(Kind::Code);
        }
        // What the code may `include_str!`.
        file.starts_with(folder.join("src")).then_some(Kind::Code)
    }

    /// The file of the asset `path`.
    pub fn asset(&self, path: &str) -> PathBuf {
        self.assets.as_deref().unwrap_or(&self.app).join(path)
    }

    /// Every Rust file there is now.
    pub fn sources(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut open: Vec<PathBuf> = self
            .crates
            .iter()
            .flat_map(|folder| self.watched_folders(folder))
            .collect();
        while let Some(folder) = open.pop() {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = entry.path();
                match path.is_dir() {
                    true => open.push(path),
                    false if path.extension().is_some_and(|ending| ending == "rs") => {
                        found.push(path)
                    }
                    false => {}
                }
            }
        }
        found
    }

    /// Sends every change of these files as [`Event::Saved`] while the returned watcher lives.
    pub fn watch(&self, events: &Sender<Event>) -> Result<impl Sized + use<>, CliError> {
        let failed = |error: notify::Error| CliError::Dev(format!("cannot watch files: {error}"));
        let (saved, saves) = channel::<PathBuf>();
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                let Ok(event) = event else { return };
                if matches!(
                    event.kind,
                    EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
                ) {
                    for path in event.paths {
                        // The receiver goes with the loop.
                        let _ = saved.send(path);
                    }
                }
            })
            .map_err(failed)?;
        for folder in &self.crates {
            // Its own files, then its folders one by one: a target folder in it holds thousands more.
            watcher
                .watch(folder, RecursiveMode::NonRecursive)
                .map_err(failed)?;
            for folder in self.watched_folders(folder) {
                watcher
                    .watch(&folder, RecursiveMode::Recursive)
                    .map_err(failed)?;
            }
        }
        let events = events.clone();
        std::thread::spawn(move || {
            while let Ok(first) = saves.recv() {
                let at = Instant::now();
                let mut files = BTreeSet::from([first]);
                while let Ok(next) = saves.recv_timeout(SETTLED) {
                    files.insert(next);
                }
                let files = files.into_iter().collect();
                if events.send(Event::Saved(Change { files, at })).is_err() {
                    return;
                }
            }
        });
        Ok(watcher)
    }

    /// The folders in a crate's that hold its files: not cargo's output, not hidden ones, no crates of their own.
    fn watched_folders(&self, folder: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.is_dir()
                    && *path != self.output
                    && !path.join("Cargo.toml").exists()
                    && path
                        .file_name()
                        .is_some_and(|name| !name.to_string_lossy().starts_with('.'))
            })
            .collect()
    }
}
