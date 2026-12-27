//! `cargo parallax run|build linux|windows [--release]`: plain `cargo run` / `cargo build` of the app crate for the
//! host, so every target has one entry point. No bundle, no extra features: the workspace's `gpui_platform` features
//! pick the windowing backends (docs/cli-desktop.md). `app.assets` is copied to `assets/` next to the binary first.
//! macOS builds a real `.app` instead (macos.rs).

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::Verb;
use crate::cargo::{self, App, CARGO_FIX, Profile, step};
use crate::config::Config;
use crate::error::CliError;
use crate::template;

/// `<bin>.app-identity` beside the Windows executable: `app.id`, then `app.name`, a line each. An app that is not
/// installed from an MSIX has no identity of its own, and Windows shows no notification of an app without one; the
/// facade reads the file at launch (crates/parallax/src/app_identity.rs). Answers its name.
pub fn write_app_identity(config: &Config, binaries: &Path, bin: &str) -> Result<String, CliError> {
    let name = format!("{bin}.app-identity");
    let text = format!("{}\n{}\n", config.id, config.name);
    template::write(&binaries.join(&name), text.as_bytes())?;
    Ok(name)
}

/// `run linux|windows [--release] [-- <app args>]` is `cargo run`, the app's arguments after cargo run's own `--`;
/// `build` is `cargo build`.
pub fn command(
    verb: Verb,
    app_dir: &Path,
    config: &Config,
    flags: &[String],
    app: &[String],
) -> Result<Vec<PathBuf>, CliError> {
    let profile = Profile::from_flags(flags)?;
    let found = App::find(app_dir)?;
    let binaries = found.metadata.target_directory.join(profile.row().dir);
    template::copy_assets(app_dir, config, &binaries.join("assets"))?;
    // A package with no one bin (a library) makes nothing to name.
    let bin = found.package.bin().ok();
    if let Some(bin) = bin.as_ref().filter(|_| cfg!(windows)) {
        write_app_identity(config, &binaries, bin)?;
    }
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
    )?;
    Ok(bin
        .filter(|_| verb == Verb::Build)
        .map(|bin| binaries.join(format!("{bin}{}", std::env::consts::EXE_SUFFIX)))
        .into_iter()
        .collect())
}
