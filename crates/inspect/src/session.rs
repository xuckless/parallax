//! The file a running app leaves its port and token in, so that `cargo parallax inspect` finds it: one per process, in a
//! folder only this user reads, as `<pid>.json`. The token never goes into a URL, an argument or the log.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Error, protocol::AppInfo};

/// The folder of the files, in the app's own folder on a phone and in the user's on a desktop.
pub const FOLDER: &str = "parallax-inspect";

/// What a client needs to attach: 256 random bits as hex, made anew at every start.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Token(String);

impl Token {
    /// A new one, from the system's random source.
    pub fn random() -> Result<Self, Error> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|error| Error::Random(error.to_string()))?;
        Ok(Self(bytes.iter().map(|b| format!("{b:02x}")).collect()))
    }

    /// Whether `given` is this token, compared in a time that does not depend on where they differ.
    // Ported from longbridge/nsh crates/nsh-dev/src/server.rs (`same_token`) @ 138a434c (v0.10.0). Copyright 2026
    // Longbridge. Apache-2.0, see third_party/nsh/LICENSE-APACHE.
    pub fn matches(&self, given: &str) -> bool {
        self.0.len() == given.len()
            && self
                .0
                .bytes()
                .zip(given.bytes())
                .fold(0, |diff, (a, b)| diff | (a ^ b))
                == 0
    }

    /// The token as it is sent.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Not shown: a token in a log is a token given away.
impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(…)")
    }
}

/// A running app that can be inspected.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    /// Which app.
    pub app: AppInfo,
    /// Its listener's port on its own loopback.
    pub port: u16,
    /// What it asks for.
    pub token: Token,
}

/// Where desktop apps, and the dev server for its page, leave their files: the user's runtime folder on Linux
/// (`XDG_RUNTIME_DIR`, else `~/.cache`), the user's own temporary folder on macOS and Windows.
pub fn desktop_folder() -> Result<PathBuf, Error> {
    let base = if cfg!(target_os = "linux") {
        std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".cache")))
            .ok_or(Error::NoFolder)?
    } else {
        std::env::temp_dir()
    };
    Ok(base.join(FOLDER))
}

impl Session {
    /// Writes the session's file into `folder` (made if missing), readable by this user only; returns its path.
    pub fn write(&self, folder: &Path) -> Result<PathBuf, Error> {
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(folder)?;
        let path = folder.join(format!("{}.json", self.app.pid));
        // An ended process of the same id may have left one; made anew, so the mode below is this file's.
        match fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            Ok(()) | Err(_) => {}
        }
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options.open(&path)?.write_all(&serde_json::to_vec(self)?)?;
        Ok(path)
    }

    /// Every session file in `folder`, with its path. One that can't be read is another version's: left out.
    pub fn read_all(folder: &Path) -> Vec<(PathBuf, Session)> {
        let mut found: Vec<_> = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                let session: Session = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
                Some((path, session))
            })
            .collect();
        found.sort_by_key(|(_, session)| session.app.pid);
        found
    }
}
