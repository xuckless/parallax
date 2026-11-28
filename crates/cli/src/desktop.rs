//! `cargo parallax run|build linux|windows [--release]`: plain `cargo run` / `cargo build` of the app crate for the
//! host, so every target has one entry point. No bundle, no extra features: the workspace's `gpui_platform` features
//! pick the windowing backends (docs/cli-desktop.md). macOS builds a real `.app` instead (macos.rs).

use std::path::Path;
use std::process::Command;

use crate::Verb;
use crate::cargo::{self, CARGO_FIX, Profile, step};
use crate::config::Config;
use crate::error::CliError;

/// `run linux|windows [--release] [-- <app args>]` is `cargo run`, the app's arguments after cargo run's own `--`;
/// `build` is `cargo build`.
pub fn command(
    verb: Verb,
    app_dir: &Path,
    _config: &Config,
    flags: &[String],
    app: &[String],
) -> Result<(), CliError> {
    let profile = Profile::from_flags(flags)?;
    let mut cmd = Command::new(cargo::cargo());
    cmd.args([verb.name(), "--manifest-path"])
        .arg(app_dir.join("Cargo.toml"))
        .args(profile.row().cargo_args);
    if !app.is_empty() {
        cmd.arg("--").args(app);
    }
    step(
        &mut cmd,
        "cargo",
        CARGO_FIX,
        "See cargo's output above".into(),
    )
}
