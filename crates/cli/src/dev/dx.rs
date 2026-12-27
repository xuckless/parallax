//! Dioxus's `dx`, which builds a patch of what changed and sends it to the running app (docs/hot-reload.md).

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cargo::{App, Profile, capture, step};
use crate::error::CliError;

/// The version whose patches GPUI's subsecond applies (upstream/gpui/Cargo.toml pins `dioxus-devtools` at it). It moves
/// with a GPUI sync.
pub const VERSION: &str = "0.7.10";

pub const FIX: &str = "Install dx (docs/hot-reload.md)";

/// The command that installs exactly [`VERSION`]: cargo-binstall's, which downloads it built, where there is one.
fn install_command() -> (&'static str, Vec<String>) {
    let binstall = Command::new("cargo-binstall")
        .arg("-V")
        .output()
        .is_ok_and(|out| out.status.success());
    let package = format!("dioxus-cli@{VERSION}");
    match binstall {
        true => ("cargo", vec!["binstall".into(), package]),
        false => ("cargo", vec!["install".into(), package, "--locked".into()]),
    }
}

/// The dx on PATH, when it is the right one; else what is there and what to do.
pub fn find() -> Result<PathBuf, String> {
    let (program, args) = install_command();
    let install = format!(
        "install it with: {program} {}, or run this again with --install-dx",
        args.join(" ")
    );
    let out = Command::new("dx")
        .arg("--version")
        .output()
        .map_err(|_| format!("dx {VERSION} is not installed; {install}"))?;
    // `dioxus 0.7.10 (commit)`.
    let said = String::from_utf8_lossy(&out.stdout);
    match said.split_whitespace().nth(1) {
        Some(VERSION) => Ok("dx".into()),
        found => Err(format!(
            "dx is {}, and GPUI takes patches of {VERSION} only; {install}",
            found.unwrap_or("of an unknown version")
        )),
    }
}

/// Installs the right dx: what `--install-dx` asks for.
pub fn install() -> Result<(), CliError> {
    let (program, args) = install_command();
    step(
        Command::new(program).args(args),
        "installing dx",
        crate::cargo::CARGO_FIX,
        String::new(),
    )
}

/// `dx serve` of the app for `platform` (dx's own flag), open to `cargo parallax inspect` as well.
pub fn serve(app: &App, platform: &str, app_args: &[String]) -> Result<Command, CliError> {
    forget_last_build(&app.metadata.target_directory, &app.package.name);
    let mut cmd = Command::new("dx");
    cmd.args(["serve", "--hot-patch", platform, "--package"])
        .arg(&app.package.name)
        .args(["--bin", &app.package.bin()?])
        .args(["--features", "parallax/hot-reload"])
        .args(Profile::Inspect.row().cargo_args)
        .args(["--interactive", "false"])
        .args(["--open", "false"])
        .args(["--always-on-top", "false"])
        .env("DX_TELEMETRY_ENABLED", "false")
        .env("NO_COLOR", "1");
    if let Some(folder) = app.manifest.parent() {
        cmd.current_dir(folder);
    }
    if !app_args.is_empty() {
        cmd.arg("--args").arg(app_args.join(" "));
    }
    Ok(cmd)
}

/// Deletes what dx 0.7.10 fails over when it finds it again, all of it cargo's output or dx's, made anew by the next build:
///
/// - its archive of every dependency: empty when the target folder is outside the workspace, broken when dx was stopped while
///   writing it; and each change of a dependency leaves another behind, as large as the app;
/// - cargo's fingerprint of the app's package: dx reads the linker's arguments off a link, so it needs one each time, and it
///   looks for the fingerprint where cargo kept it before 1.100.
fn forget_last_build(target_dir: &Path, package: &str) {
    let inside = |path: &Path| {
        let entries = std::fs::read_dir(path).into_iter().flatten().flatten();
        entries.map(|entry| entry.path()).collect::<Vec<_>>()
    };
    // <target>/<triple>/<dx's profile>; what can't be deleted is dx's to complain about.
    for profile in inside(target_dir)
        .iter()
        .flat_map(|triple| inside(triple))
        .filter(|profile| profile.to_string_lossy().ends_with("-dev"))
    {
        for file in inside(&profile) {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            if name.starts_with("libdeps-") && name.ends_with(".a") {
                let _ = std::fs::remove_file(&file);
            }
        }
        for build in inside(&profile.join("build").join(package)) {
            let _ = std::fs::remove_dir_all(build.join("fingerprint"));
        }
    }
}

/// What a line dx prints says about the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    /// The patch is in the app.
    Patched,
    /// It could not build or apply one and builds the whole app again.
    Rebuilding,
    /// The code does not compile.
    Failed,
    /// Nothing a person needs.
    Chatter,
}

/// A part of dx's own lines → what it says. The first row that matches counts; to read another line: a row.
const LINES: [(&str, Said); 10] = [
    ("Hot-patching:", Said::Patched),
    ("Failed to hot-patch", Said::Rebuilding),
    ("Starting full rebuild", Said::Rebuilding),
    ("Build failed", Said::Failed),
    ("• Press", Said::Chatter),
    ("----------------", Said::Chatter),
    ("Hotreloading:", Said::Chatter),
    ("Serving your app", Said::Chatter),
    ("Build completed successfully", Said::Chatter),
    ("Launching app", Said::Chatter),
];

/// What dx says with `line`; `None`: it is the compiler's line or the app's.
pub fn said(line: &str) -> Option<Said> {
    LINES
        .iter()
        .find(|(part, _)| line.contains(part))
        .map(|(_, said)| said.clone())
}

/// `line` without what dx puts before each: its clock and a level (`12.34s ERROR `), where every line the app writes to its
/// standard error is an ERROR.
pub fn plain(line: &str) -> &str {
    let Some((clock, rest)) = line.trim_start().split_once(' ') else {
        return line;
    };
    if !clock
        .strip_suffix('s')
        .is_some_and(|clock| clock.parse::<f32>().is_ok())
    {
        return line;
    }
    ["ERROR ", "WARN ", "INFO ", "DEBUG "]
        .iter()
        .find_map(|level| rest.trim_start().strip_prefix(level))
        .unwrap_or(rest)
}

/// dx takes the booted iOS simulator, whichever that is; checked first, for an error that says what to do.
pub fn booted_simulator() -> Result<(), CliError> {
    let list = capture(
        Command::new("xcrun").args(["simctl", "list", "devices", "booted"]),
        "xcrun simctl list",
        "The iOS simulator needs a Mac with Xcode",
    )?;
    let say = |what: &str| Err(CliError::Dev(what.to_owned()));
    match String::from_utf8_lossy(&list).matches("(Booted)").count() {
        0 => say("no simulator is booted; boot one: xcrun simctl boot <name|udid>"),
        1 => Ok(()),
        _ => say(
            "several simulators are booted and dx takes any of them; shut down the others, or name one with \
             --simulator <udid> (then each change of code is a new build)",
        ),
    }
}
