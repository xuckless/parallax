//! `cargo parallax pgo`: profile-guided optimisation of a desktop app. `record` builds the app instrumented, runs it, and
//! merges what it saw into one profile; `pgo build|run|package …` is that command with the profile given to rustc.
//! Each step is this same program run again with rustc's flags in its environment, so a target's own build (macOS's
//! bundle, an installer) needs no code for it. docs/release-size.md.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::cargo::{App, CARGO_FIX, capture, step};
use crate::config::Config;
use crate::doctor;
use crate::error::CliError;
use crate::template;

const USAGE: &str = "pgo: record [-- <app args>], or build|run --release … or package <target> … for this machine's desktop";

const LLVM_TOOLS_FIX: &str = "Install it: rustup component add llvm-tools";

#[derive(Debug, PartialEq)]
pub enum Request {
    /// `record [-- <app args>]`: the app's own arguments.
    Record(Vec<String>),
    /// `build|run|package …`: that command's arguments, run with the recorded profile.
    Use(Vec<String>),
}

/// `[parallax] pgo …`; `None` for any other command.
pub fn parse(args: &[String]) -> Option<Result<Request, CliError>> {
    let args = args.strip_prefix(&["parallax".to_owned()]).unwrap_or(args);
    let (command, rest) = args.split_first()?;
    if command != "pgo" {
        return None;
    }
    let words: Vec<&str> = rest.iter().map(String::as_str).collect();
    // The flags of the command itself, without the app's own arguments.
    let own = words.split(|word| *word == "--").next().unwrap_or_default();
    let here = |target: &str| target.starts_with("--") || target == std::env::consts::OS;
    let usable = match own {
        ["record"] => {
            let app_args = rest.iter().skip(2).cloned().collect();
            return Some(Ok(Request::Record(app_args)));
        }
        ["package", target, ..] => here(target),
        ["build" | "run", target, ..] => here(target) && own.contains(&"--release"),
        _ => false,
    };
    Some(match usable {
        true => Ok(Request::Use(rest.to_vec())),
        false => Err(CliError::Usage(USAGE.into())),
    })
}

pub fn command(app_dir: &Path, config: &Config, request: Request) -> Result<(), CliError> {
    let dir = App::find(app_dir)?.generated("pgo");
    if dir.to_string_lossy().contains(char::is_whitespace) {
        return Err(CliError::SpacedProfilePath(dir));
    }
    let host = rustc(app_dir, "host-tuple")?;
    let triples = match doctor::triples(std::env::consts::OS, config, std::env::consts::ARCH) {
        named if named.is_empty() => vec![host.clone()],
        named => named,
    };
    match request {
        Request::Record(app_args) => record(app_dir, &dir, &host, &triples, &app_args),
        Request::Use(args) => {
            let profile = profiles(&dir)?.pop().ok_or(CliError::NoProfile)?;
            println!("cargo parallax: profile {}", profile.display());
            let flag = format!("-Cprofile-use={}", profile.display());
            again(app_dir, &args, &rustflags(&flag, &triples))
        }
    }
}

/// Builds the instrumented app in its own target directory (the app's release build stays as it is), runs it, and
/// leaves one `.profdata` in `dir`.
fn record(
    app_dir: &Path,
    dir: &Path,
    host: &str,
    triples: &[String],
    app_args: &[String],
) -> Result<(), CliError> {
    // Checked before the long build.
    let merge = Path::new(&rustc(app_dir, "sysroot")?)
        .join("lib/rustlib")
        .join(host)
        .join("bin")
        .join(format!("llvm-profdata{}", std::env::consts::EXE_SUFFIX));
    if !merge.exists() {
        return Err(CliError::ToolMissing {
            tool: merge.display().to_string(),
            fix: LLVM_TOOLS_FIX,
            source: std::io::ErrorKind::NotFound.into(),
        });
    }
    let raw = dir.join("raw");
    let mut env = rustflags(&format!("-Cprofile-generate={}", raw.display()), triples);
    env.push((
        "CARGO_TARGET_DIR".into(),
        dir.join("build").display().to_string(),
    ));
    again(app_dir, &["build".into(), "--release".into()], &env)?;
    // Build scripts and proc macros are instrumented too when they share the app's target: not the app's behaviour.
    template::clear(&raw)?;
    println!("cargo parallax: recording. Use the app as people do, then quit it (not with Ctrl-C)");
    let mut run = vec!["run".to_owned(), "--release".into(), "--".into()];
    run.extend_from_slice(app_args);
    again(app_dir, &run, &env)?;
    if !raw.exists() {
        return Err(CliError::NothingRecorded);
    }
    let old = profiles(dir)?;
    // Cargo does not see a profile's content change, only the flag that names it, so each recording has its own name.
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let profile = dir.join(format!("{millis}.profdata"));
    step(
        Command::new(&merge)
            .args(["merge", "-o"])
            .arg(&profile)
            .arg(&raw),
        "llvm-profdata merge",
        LLVM_TOOLS_FIX,
        String::new(),
    )?;
    template::clear(&raw)?;
    for path in old {
        std::fs::remove_file(&path).map_err(|source| CliError::Io { path, source })?;
    }
    println!(
        "cargo parallax: profile at {}. Next: cargo parallax pgo build --release",
        profile.display()
    );
    Ok(())
}

/// The recorded profiles in `dir`, oldest first; none when nothing was recorded.
fn profiles(dir: &Path) -> Result<Vec<PathBuf>, CliError> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let io = |source| CliError::Io {
        path: dir.to_path_buf(),
        source,
    };
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(io)? {
        let path = entry.map_err(io)?.path();
        if path.extension().is_some_and(|e| e == "profdata") {
            found.push(path);
        }
    }
    found.sort();
    Ok(found)
}

/// This program again, in `app_dir`, with `env`.
fn again(app_dir: &Path, args: &[String], env: &[(String, String)]) -> Result<(), CliError> {
    let program = std::env::current_exe().map_err(|source| CliError::Io {
        path: "cargo-parallax".into(),
        source,
    })?;
    step(
        Command::new(program)
            .args(args)
            .envs(env.iter().map(|(key, value)| (key, value)))
            .current_dir(app_dir),
        "cargo parallax",
        CARGO_FIX,
        String::new(),
    )
}

/// The environment that adds `flag` to rustc's flags. Cargo reads one source only, the first set of these, so `flag`
/// joins that one: `CARGO_ENCODED_RUSTFLAGS`, `RUSTFLAGS`, else each triple's own, which Cargo adds to the config's.
fn rustflags(flag: &str, triples: &[String]) -> Vec<(String, String)> {
    let joined = |key: String, separator: &str| {
        let value = match std::env::var(&key) {
            Ok(set) if !set.is_empty() => format!("{set}{separator}{flag}"),
            _ => flag.to_owned(),
        };
        (key, value)
    };
    for (key, separator) in [("CARGO_ENCODED_RUSTFLAGS", "\x1f"), ("RUSTFLAGS", " ")] {
        if std::env::var_os(key).is_some() {
            return vec![joined(key.into(), separator)];
        }
    }
    triples
        .iter()
        .map(|triple| {
            let triple = triple.replace('-', "_").to_uppercase();
            joined(format!("CARGO_TARGET_{triple}_RUSTFLAGS"), " ")
        })
        .collect()
}

/// `rustc --print <what>`, by the toolchain the app builds with.
fn rustc(app_dir: &Path, what: &str) -> Result<String, CliError> {
    let out = capture(
        Command::new("rustc")
            .args(["--print", what])
            .current_dir(app_dir),
        "rustc --print",
        CARGO_FIX,
    )?;
    Ok(String::from_utf8_lossy(&out).trim().to_owned())
}
