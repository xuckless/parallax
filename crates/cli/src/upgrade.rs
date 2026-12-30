//! `cargo parallax upgrade [--dry-run]`: every parallax requirement in the app's manifests raised to this CLI's release
//! series, the lock moved with them, and the migration rows between the two lines (migrations.rs).
//!
//! The walk over dependency tables is ported from killercup/cargo-edit src/manifest.rs
//! (`Manifest::get_dependency_tables_mut`) @ 5cf6c0b (v0.13.14), MIT OR Apache-2.0, used under Apache-2.0
//! (third_party/cargo-edit). The rule that an app's requirements become the CLI's series, `registry_packages` and
//! `minor` are ported from longbridge/nsh crates/nsh-cli/src/nsh_lock.rs @ 138a434 (v0.10.0), Apache-2.0
//! (third_party/nsh).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;
use toml_edit::{DocumentMut, Item, TableLike, Value};

use crate::args_after_parallax;
use crate::cargo::{CARGO_FIX, capture, cargo, step};
use crate::error::CliError;
use crate::migrations::MIGRATIONS;
use crate::template::{read, write};

/// The dependency tables of a manifest, and of each of its `[target.*]`s.
const KINDS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

/// The library crates this repository publishes, all at the CLI's version. Any other `parallax-*` name is someone
/// else's and is left alone. A new crate under crates/ or plugins/ without `publish = false`: a row.
const CRATES: [&str; 67] = [
    "parallax",
    "parallax-3d",
    "parallax-android",
    "parallax-animated-svg",
    "parallax-app-icon",
    "parallax-app-storage",
    "parallax-audio-playback",
    "parallax-background-location",
    "parallax-background-tasks",
    "parallax-biometric-unlock",
    "parallax-charts",
    "parallax-code-editor",
    "parallax-command-palette",
    "parallax-data-table",
    "parallax-desktop-app-lifecycle",
    "parallax-desktop-app-updater",
    "parallax-device-account-sign-in",
    "parallax-device-and-network-info",
    "parallax-diff-viewer",
    "parallax-dock-panels",
    "parallax-ext",
    "parallax-global-keyboard-shortcuts",
    "parallax-home-screen-widgets",
    "parallax-icons",
    "parallax-in-app-purchases",
    "parallax-inlay",
    "parallax-inlay-app-bars",
    "parallax-inlay-camera",
    "parallax-inlay-code-generator",
    "parallax-inlay-controls",
    "parallax-inlay-map",
    "parallax-inlay-pay-button",
    "parallax-inlay-pdf",
    "parallax-inlay-video",
    "parallax-inlay-web-view",
    "parallax-inspect",
    "parallax-ios",
    "parallax-kit-base",
    "parallax-live-activities",
    "parallax-location",
    "parallax-long-running-tasks",
    "parallax-looks",
    "parallax-media-keys",
    "parallax-microphone",
    "parallax-motion",
    "parallax-native-ui",
    "parallax-notifications",
    "parallax-os-surfaces",
    "parallax-passkeys",
    "parallax-permissions",
    "parallax-picked-files",
    "parallax-platform",
    "parallax-presets",
    "parallax-print",
    "parallax-push-notifications",
    "parallax-push-sender",
    "parallax-receive-shared-content",
    "parallax-rich-text",
    "parallax-router",
    "parallax-screen-control",
    "parallax-store-review",
    "parallax-style",
    "parallax-syntax-highlighting",
    "parallax-system",
    "parallax-system-search",
    "parallax-tray-icon",
    "parallax-voice-assistant-actions",
    "parallax-web",
    "parallax-web-sign-in",
    "parallax-widgets",
];

/// The `parallax-*` names that keep their own version scheme, never named in the output: the forks of GPUI and
/// AccessKit.
const FORKS: [&str; 2] = ["parallax-gpui", "parallax-accesskit"];

/// Where a dependency comes from when a version requirement does not decide it; such a one is left alone.
const SOURCES: [&str; 2] = ["path", "git"];

/// This CLI's line, `(major, minor)`: it moves in lockstep with the crates (docs/compatibility.md).
type Line = (u64, u64);

/// `upgrade [--dry-run]` (cargo passes a leading `parallax`); `None` when the arguments are no `upgrade` command.
/// `Some(Ok(true))`: a dry run.
pub fn parse(args: &[String]) -> Option<Result<bool, CliError>> {
    match args_after_parallax(args) {
        [verb, flags @ ..] if verb == "upgrade" => Some(match flags {
            [] => Ok(false),
            [flag] if flag == "--dry-run" => Ok(true),
            _ => Err(CliError::Usage("upgrade takes only --dry-run".into())),
        }),
        _ => None,
    }
}

/// What `upgrade` does with one parallax dependency.
#[derive(Debug, PartialEq)]
enum Change {
    Raised { from: String, line: Line },
    Left(&'static str),
    Current,
}

#[derive(Deserialize)]
struct Workspace {
    workspace_root: PathBuf,
    packages: Vec<Member>,
}

#[derive(Deserialize)]
struct Member {
    manifest_path: PathBuf,
}

pub fn command(app_dir: &Path, dry_run: bool) -> Result<(), CliError> {
    // `--no-deps`: nothing is resolved, so a requirement that no longer resolves does not stop the upgrade.
    let out = capture(
        Command::new(cargo())
            .args([
                "metadata",
                "--no-deps",
                "--format-version",
                "1",
                "--manifest-path",
            ])
            .arg(app_dir.join("Cargo.toml")),
        "cargo metadata",
        CARGO_FIX,
    )?;
    let workspace: Workspace =
        serde_json::from_slice(&out).map_err(|e| CliError::Metadata(e.to_string()))?;
    let root = workspace.workspace_root.join("Cargo.toml");
    let manifests: BTreeSet<PathBuf> = workspace
        .packages
        .into_iter()
        .map(|member| member.manifest_path)
        .chain([root.clone()])
        .collect();

    let cli: Line = (
        env!("CARGO_PKG_VERSION_MAJOR").parse().unwrap_or_default(),
        env!("CARGO_PKG_VERSION_MINOR").parse().unwrap_or_default(),
    );
    let series = minor(env!("CARGO_PKG_VERSION"));
    let mut names = BTreeSet::new();
    let mut oldest: Option<Line> = None;
    // Every manifest is read and parsed before any is written.
    let mut edited = Vec::new();
    for path in manifests {
        let text = String::from_utf8_lossy(&read(&path)?).into_owned();
        let mut document: DocumentMut =
            text.parse()
                .map_err(|e: toml_edit::TomlError| CliError::Manifest {
                    path: path.clone(),
                    reason: e.to_string(),
                })?;
        for (table, dependencies) in dependency_tables(&mut document) {
            for (key, item) in dependencies.iter_mut() {
                let name = item
                    .as_table_like()
                    .and_then(|t| t.get("package"))
                    .and_then(Item::as_str)
                    .unwrap_or(key.get())
                    .to_owned();
                if !(name == "parallax" || name.starts_with("parallax-"))
                    || FORKS.iter().any(|fork| name.starts_with(fork))
                {
                    continue;
                }
                let at = format!("{} [{table}] {name}", path.display());
                let change = match CRATES.contains(&name.as_str()) {
                    true => raise(item, cli, &series),
                    false => Change::Left("not one of Parallax's own crates"),
                };
                match change {
                    Change::Raised { from, line } => {
                        println!("  {at}: {from:?} -> {series:?}");
                        oldest = Some(oldest.map_or(line, |o| o.min(line)));
                        names.insert(name);
                    }
                    Change::Left(why) => println!("  {at}: left alone ({why})"),
                    Change::Current => {}
                }
            }
        }
        let new = document.to_string();
        if new != text {
            edited.push((path, new));
        }
    }

    let Some(oldest) = oldest else {
        println!("cargo parallax: no parallax requirement is older than {series}");
        return Ok(());
    };
    match dry_run {
        true => println!("cargo parallax: dry run, nothing written"),
        false => {
            for (path, text) in &edited {
                write(path, text.as_bytes())?;
            }
            update_lock(&root, &names)?;
        }
    }
    let rows: Vec<_> = MIGRATIONS
        .iter()
        .filter(|(line, _)| *line > oldest && *line <= cli)
        .collect();
    if !rows.is_empty() {
        println!(
            "\nTo change in the app, from {}.{} to {series} (the guides: {}/tree/main/docs/migrations):",
            oldest.0,
            oldest.1,
            env!("CARGO_PKG_REPOSITORY")
        );
        for ((major, minor), row) in rows {
            println!("  {major}.{minor}: {row}");
        }
    }
    Ok(())
}

/// Every dependency table of `document` with its name as written.
fn dependency_tables(document: &mut DocumentMut) -> Vec<(String, &mut dyn TableLike)> {
    let mut tables = Vec::new();
    for (key, item) in document.as_table_mut().iter_mut() {
        let key = key.get().to_owned();
        if KINDS.contains(&key.as_str()) {
            tables.extend(item.as_table_like_mut().map(|t| (key, t)));
        } else if key == "workspace" {
            tables.extend(
                item.as_table_like_mut()
                    .into_iter()
                    .flat_map(|t| t.iter_mut())
                    .filter(|(k, _)| k.get() == "dependencies")
                    .filter_map(|(_, v)| v.as_table_like_mut())
                    .map(|t| ("workspace.dependencies".to_owned(), t)),
            );
        } else if key == "target" {
            for (target, item) in item
                .as_table_like_mut()
                .into_iter()
                .flat_map(|t| t.iter_mut())
            {
                let target = target.get().to_owned();
                tables.extend(
                    item.as_table_like_mut()
                        .into_iter()
                        .flat_map(|t| t.iter_mut())
                        .filter(|(k, _)| KINDS.contains(&k.get()))
                        .filter_map(|(k, v)| {
                            let name = format!("target.'{target}'.{}", k.get());
                            v.as_table_like_mut().map(|t| (name, t))
                        }),
                );
            }
        }
    }
    tables
}

/// Raises one dependency's requirement to `series` when its first bound is below `cli`'s line, keeping the value's
/// spacing and comment.
fn raise(item: &mut Item, cli: Line, series: &str) -> Change {
    if let Some(table) = item.as_table_like()
        && let Some(source) = SOURCES.into_iter().find(|s| table.contains_key(s))
    {
        return Change::Left(source);
    }
    let value = match item {
        Item::Value(value @ Value::String(_)) => Some(value),
        item => item
            .as_table_like_mut()
            .and_then(|t| t.get_mut("version"))
            .and_then(Item::as_value_mut),
    };
    // No version of its own: `workspace = true`, whose entry is raised in the workspace's table.
    let Some(value) = value else {
        return Change::Current;
    };
    let from = value.as_str().unwrap_or_default().to_owned();
    let Ok(requirement) = semver::VersionReq::parse(&from) else {
        return Change::Left("its requirement does not parse");
    };
    // `*` has no bound and already allows the series.
    let Some(first) = requirement.comparators.first() else {
        return Change::Current;
    };
    let line = (first.major, first.minor.unwrap_or(0));
    match line.cmp(&cli) {
        std::cmp::Ordering::Less => {
            let decor = value.decor().clone();
            *value = series.into();
            *value.decor_mut() = decor;
            Change::Raised { from, line }
        }
        std::cmp::Ordering::Equal => Change::Current,
        std::cmp::Ordering::Greater => {
            Change::Left("newer than this cargo parallax: cargo install cargo-parallax")
        }
    }
}

/// `cargo update` for the raised crates the lock takes from a registry; without a lock the next build makes one.
fn update_lock(manifest: &Path, names: &BTreeSet<String>) -> Result<(), CliError> {
    let lock = manifest.with_file_name("Cargo.lock");
    if !lock.exists() {
        return Ok(());
    }
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let stale = registry_packages(&String::from_utf8_lossy(&read(&lock)?), &names);
    if stale.is_empty() {
        return Ok(());
    }
    let mut cmd = Command::new(cargo());
    cmd.arg("update").arg("--manifest-path").arg(manifest);
    for spec in &stale {
        cmd.args(["-p", spec]);
    }
    step(
        &mut cmd,
        "cargo update",
        CARGO_FIX,
        "The manifests are already raised: fix what cargo names above, then run cargo update"
            .into(),
    )
}

/// The packages named in `names` that `lock` takes from a registry, as
/// `name@version` (what `cargo update -p` takes).
fn registry_packages(lock: &str, names: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for entry in lock.split("[[package]]") {
        let value = |key: &str| {
            entry.lines().find_map(|line| {
                line.strip_prefix(key)?
                    .trim_start()
                    .strip_prefix('=')?
                    .trim()
                    .strip_prefix('"')?
                    .strip_suffix('"')
            })
        };
        let (Some(name), Some(version), Some(source)) =
            (value("name"), value("version"), value("source"))
        else {
            continue;
        };
        let registry = source.starts_with("registry+") || source.starts_with("sparse+");
        if registry && names.contains(&name) {
            found.push(format!("{name}@{version}"));
        }
    }
    found
}

/// `0.7` of `0.7.1`: the requirement any patch release of the series meets.
fn minor(version: &str) -> String {
    version.splitn(3, '.').take(2).collect::<Vec<_>>().join(".")
}
