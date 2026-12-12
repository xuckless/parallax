//! `cargo parallax inlays [--check]`: a plugin crate's `inlays/*.toml` written out as Rust, Swift and Kotlin, which
//! are checked in. The code comes from parallax-inlay-code-generator; this finds the crate, formats and writes.
//! docs/cli-inlays.md.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;

use crate::error::CliError;
use crate::plugin::Declared;

/// Where a plugin's specs are.
const SPECS: &str = "inlays";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Write,
    /// Writes nothing; fails when a file is not what the specs generate (CI).
    Check,
}

/// The parts of Cargo.toml read here, without `cargo metadata`: generating needs no dependencies resolved.
#[derive(Deserialize)]
struct Manifest {
    package: Package,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    #[serde(default)]
    metadata: Metadata,
}

#[derive(Default, Deserialize)]
struct Metadata {
    #[serde(default)]
    parallax: Declared,
}

/// `[parallax] inlays [--check]`; `None` for any other command.
pub fn parse(args: &[String]) -> Option<Result<Mode, CliError>> {
    let args = args.strip_prefix(&["parallax".to_owned()]).unwrap_or(args);
    let (command, flags) = args.split_first()?;
    if command != "inlays" {
        return None;
    }
    Some(match flags {
        [] => Ok(Mode::Write),
        [flag] if flag == "--check" => Ok(Mode::Check),
        other => Err(CliError::Usage(format!("unknown arguments {other:?}"))),
    })
}

pub fn command(crate_dir: &Path, mode: Mode) -> Result<(), CliError> {
    let path = crate_dir.join("Cargo.toml");
    let io = |path: &Path| {
        let path = path.to_owned();
        move |source| CliError::Io { path, source }
    };
    let text = std::fs::read_to_string(&path).map_err(io(&path))?;
    let Manifest { package } = toml::from_str(&text).map_err(|e| CliError::PluginMetadata {
        plugin: path.display().to_string(),
        reason: e.to_string(),
    })?;
    let declared = package.metadata.parallax.inlays.unwrap_or_default();
    let files = parallax_inlay_code_generator::generate_inlay_code(
        &crate_dir.join(SPECS),
        &package.name,
        declared.android_package.as_deref(),
    )?;

    let mut stale: Vec<PathBuf> = Vec::new();
    for file in files {
        let path = crate_dir.join(&file.path);
        let text = match path.extension().is_some_and(|e| e == "rs") {
            true => rustfmt(crate_dir, &file.text).unwrap_or(file.text),
            false => file.text,
        };
        // A missing file is stale too. Git on Windows may check files out with CRLF.
        let current = std::fs::read_to_string(&path).unwrap_or_default();
        if current.replace("\r\n", "\n") == text {
            continue;
        }
        if mode == Mode::Write {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(io(dir))?;
            }
            std::fs::write(&path, text).map_err(io(&path))?;
            println!("wrote {}", file.path.display());
        }
        stale.push(file.path);
    }
    match mode {
        Mode::Check if !stale.is_empty() => Err(CliError::InlaysStale(stale)),
        Mode::Write | Mode::Check => Ok(()),
    }
}

/// `text` through `rustfmt` on PATH; `None`, with a warning, when it is missing or fails.
fn rustfmt(crate_dir: &Path, text: &str) -> Option<String> {
    let format = || -> std::io::Result<String> {
        let mut child = Command::new("rustfmt")
            .args(["--edition", "2024"])
            .current_dir(crate_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        // rustfmt reads all of it before it writes, so neither side waits on the other's full pipe.
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(text.as_bytes())?;
        }
        let out = child.wait_with_output()?;
        match out.status.success() {
            true => String::from_utf8(out.stdout).map_err(std::io::Error::other),
            false => Err(std::io::Error::other(out.status.to_string())),
        }
    };
    format()
        .inspect_err(|e| eprintln!("warning: src/generated.rs is not formatted: rustfmt: {e}"))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_fails_on_a_file_the_specs_do_not_generate() {
        let name = format!("parallax-inlays-check-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        std::fs::create_dir_all(dir.join(SPECS)).expect("temp dir");
        let manifest = "[package]\nname = \"kinds\"\n\
                        [package.metadata.parallax.inlays]\nandroid_package = \"com.example.kinds\"\n";
        // No Rust implementation and no events: the least a kind is.
        let spec = "kind = \"thing\"\ndoc = \"A thing.\"\nconstructor_props = []\npointer_input = \"page_only\"\n\
                    pooled_views_made_ahead = 0\napple = true\nandroid = true\n[props]\nsize = { i32 = 1 }\n";
        let write = |path: &str, text: &str| std::fs::write(dir.join(path), text).expect("write");
        write("Cargo.toml", manifest);
        write("inlays/thing.toml", spec);
        let stale = || match command(&dir, Mode::Check) {
            Ok(()) => Vec::new(),
            Err(CliError::InlaysStale(files)) => files,
            Err(other) => vec![other.to_string().into()],
        };
        let (rust, swift, kotlin) = (
            Path::new("src/generated.rs"),
            Path::new("apple/Generated.swift"),
            Path::new("android/kotlin/com/example/kinds/Generated.kt"),
        );
        assert_eq!(stale(), [rust, swift, kotlin], "never generated");
        command(&dir, Mode::Write).expect("writes");
        assert_eq!(stale(), [] as [&Path; 0], "just written");
        let text = std::fs::read_to_string(dir.join(swift)).expect("written");
        std::fs::write(dir.join(swift), text.replace('\n', "\r\n")).expect("write");
        assert_eq!(stale(), [] as [&Path; 0], "checked out with CRLF");
        std::fs::write(dir.join(swift), text + "// by hand\n").expect("write");
        assert_eq!(stale(), [swift], "edited by hand");
        write("inlays/thing.toml", &spec.replace("size", "width"));
        assert_eq!(stale(), [rust, swift, kotlin], "the spec changed");
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }
}
