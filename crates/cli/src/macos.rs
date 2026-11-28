//! `cargo parallax run|build macos [--release]`: the app crate's bin built per `macos.archs`, wrapped in a real
//! `.app` (Info.plist, AppIcon.icns, ad-hoc signature), then run from inside the bundle so AppKit reads its Info.plist.
//! docs/cli-desktop.md. Decisions are pure functions over plain values; `bundle` is the thin shell.
//!
//! `info_plist`'s settings are ported from flutter/flutter
//! packages/flutter_tools/templates/app/macos.tmpl/Runner/Configs/AppInfo.xcconfig.tmpl @ 3.50.1 (the Info.plist
//! template is templates/macos/Info.plist). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
//! third_party/flutter/LICENSE.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cargo::{App, Profile, step};
use crate::config::Config;
use crate::error::CliError;
use crate::template::{self, render, write, xml_escape};
use crate::{Verb, icon, version};

/// One macOS CPU architecture.
#[derive(Debug, PartialEq)]
pub struct Arch {
    /// Name in `parallax.toml`, as `lipo` and Apple name it.
    pub name: &'static str,
    pub rust_target: &'static str,
}

/// Arch → Rust target. To add one: add a row (and `rustup target add` its Rust target).
pub const ARCHS: [Arch; 2] = [
    Arch {
        name: "arm64",
        rust_target: "aarch64-apple-darwin",
    },
    Arch {
        name: "x86_64",
        rust_target: "x86_64-apple-darwin",
    },
];

/// GPUI's minimum macOS: gpui_apple's build.rs compiles its Metal shaders with `-mmacosx-version-min=12.0`.
const MIN_MACOS: &str = "12.0";

const INFO_PLIST: &str = include_str!("../templates/macos/Info.plist");

/// `build macos [--release]` makes the bundle; `run macos [--release] [-- <app args>]` also runs it, the app's
/// arguments going to the bundle's executable.
pub fn command(
    verb: Verb,
    app_dir: &Path,
    config: &Config,
    flags: &[String],
    app: &[String],
) -> Result<(), CliError> {
    let executable = bundle(app_dir, config, Profile::from_flags(flags)?)?;
    if verb == Verb::Build {
        return Ok(());
    }
    // Run from inside the bundle (not `open`), so the logs stream here and Ctrl-C stops the app.
    println!("cargo parallax: running {}", executable.display());
    step(
        Command::new(&executable).args(app),
        "the app",
        "Run cargo parallax build macos and check the bundle",
        String::new(),
    )
}

/// Builds and assembles the bundle; returns the executable inside it.
fn bundle(app_dir: &Path, config: &Config, profile: Profile) -> Result<PathBuf, CliError> {
    // Checked before the long build, like the icon.
    bundle_name(&config.name)?;
    // Rendered before the long build so a bad SVG fails fast.
    let icon = match &config.icon {
        Some(svg) => Some(icon::Svg::read(&app_dir.join(svg))?.icns()?),
        None => None,
    };
    let cargo_app = App::find(app_dir)?;
    let bin = cargo_app.package.bin()?;
    let bin = bin.as_str();

    let archs = &config.macos.archs;
    let triples: Vec<&str> = archs.iter().map(|a| a.rust_target).collect();
    cargo_app.build(&["--bin", bin], profile, &triples, &[])?;

    let app = cargo_app
        .generated("macos")
        .join(bundle_name(&config.name)?);
    template::clear(&app)?;
    let contents = app.join("Contents");
    let plist = info_plist(
        config,
        bin,
        config.version(&cargo_app.package.version),
        icon.is_some(),
    );
    write(&contents.join("Info.plist"), plist.as_bytes())?;
    if let Some(icns) = &icon {
        write(&contents.join("Resources/AppIcon.icns"), icns)?;
    }
    let macos_dir = contents.join("MacOS");
    std::fs::create_dir_all(&macos_dir).map_err(|source| CliError::Io {
        path: macos_dir.clone(),
        source,
    })?;
    let executable = macos_dir.join(bin);
    let built: Vec<PathBuf> = triples
        .iter()
        .map(|triple| cargo_app.artifact(triple, profile, bin))
        .collect();
    match built.as_slice() {
        [one] => std::fs::copy(one, &executable)
            .map(|_| ())
            .map_err(|source| CliError::Io {
                path: one.clone(),
                source,
            })?,
        several => step(
            Command::new("lipo")
                .arg("-create")
                .args(several)
                .arg("-output")
                .arg(&executable),
            "lipo -create",
            XCODE_FIX,
            String::new(),
        )?,
    }
    if config.macos.codesign {
        step(
            Command::new("codesign")
                .args(["--force", "--sign", "-"])
                .arg(&app),
            "codesign --sign -",
            XCODE_FIX,
            "Or set macos.codesign = false in parallax.toml".into(),
        )?;
    }
    println!("cargo parallax: bundle at {}", app.display());
    Ok(executable)
}

const XCODE_FIX: &str = "Install the Xcode command line tools: xcode-select --install";

/// `<app.name>.app`, the bundle's directory and the name Finder shows. A `/` would put it outside the build directory,
/// a `:` is Finder's `/`, a leading `.` hides it (and `..` climbs): each is refused.
fn bundle_name(name: &str) -> Result<String, CliError> {
    match name.is_empty() || name.starts_with('.') || name.contains(['/', ':']) {
        true => Err(CliError::BadBundleName(name.to_string())),
        false => Ok(format!("{name}.app")),
    }
}

/// Info.plist from the template; every value XML-escaped.
fn info_plist(config: &Config, executable: &str, version: &str, has_icon: bool) -> String {
    let (build_name, build_number) = version::apple(version);
    let vars = [
        ("executable", xml_escape(executable)),
        ("icon_file", if has_icon { "AppIcon" } else { "" }.into()),
        ("id", xml_escape(&config.id)),
        ("name", xml_escape(&config.name)),
        ("build_name", build_name),
        ("build_number", build_number),
        ("min_macos", MIN_MACOS.into()),
        (
            "touch_native",
            if config.macos.touch_native {
                "<true/>"
            } else {
                "<false/>"
            }
            .into(),
        ),
    ];
    render(INFO_PLIST, &vars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arch_table() {
        // (parallax.toml name, Rust target): `lipo -archs` names.
        let cases = [
            ("arm64", "aarch64-apple-darwin"),
            ("x86_64", "x86_64-apple-darwin"),
        ];
        assert_eq!(ARCHS.len(), cases.len(), "every arch row has a case");
        for (arch, (name, target)) in ARCHS.iter().zip(cases) {
            assert_eq!((arch.name, arch.rust_target), (name, target));
        }
    }

    fn config(name: &str, touch_native: bool) -> Config {
        let mut config =
            Config::parse("[app]\nname = \"x\"\nid = \"io.github.xuckless.parallax.hello\"\n")
                .expect("test parallax.toml");
        config.name = name.into();
        config.macos.touch_native = touch_native;
        config
    }

    #[test]
    fn bundle_name_table() {
        // (row name, app.name, expected bundle directory or the error variant)
        let cases = [
            ("plain", "Hello", Ok("Hello.app")),
            ("spaces and &", "Tom & Jerry", Ok("Tom & Jerry.app")),
            ("dots inside", "Hello 2.0", Ok("Hello 2.0.app")),
            ("slash", "AC/DC", Err("BadBundleName")),
            ("parent path", "../../evil", Err("BadBundleName")),
            ("colon", "Hello: World", Err("BadBundleName")),
            ("hidden", ".Hello", Err("BadBundleName")),
            ("dot dot", "..", Err("BadBundleName")),
            ("empty", "", Err("BadBundleName")),
        ];
        for (row, name, want) in cases {
            let got = bundle_name(name).map_err(|e| e.variant());
            assert_eq!(got, want.map(String::from).map_err(String::from), "{row}");
        }
    }

    #[test]
    fn info_plist_table() {
        // (row name, app.name, touch_native, has icon, strings the plist must hold)
        type Case<'a> = (&'a str, &'a str, bool, bool, &'a [&'a str]);
        let cases: [Case; 4] = [
            (
                "defaults: emulation, no icon",
                "Hello",
                false,
                false,
                &[
                    "<key>CFBundleExecutable</key>\n\t<string>hello</string>",
                    "<key>CFBundleIdentifier</key>\n\t<string>io.github.xuckless.parallax.hello</string>",
                    "<key>CFBundleName</key>\n\t<string>Hello</string>",
                    "<key>CFBundleIconFile</key>\n\t<string></string>",
                    "<key>CFBundleShortVersionString</key>\n\t<string>0.1.10</string>",
                    "<key>LSMinimumSystemVersion</key>\n\t<string>12.0</string>",
                    "<key>NSHighResolutionCapable</key>\n\t<true/>",
                    "<key>NSIsTouchNative</key>\n\t<false/>",
                ],
            ),
            (
                "touch_native = true",
                "Hello",
                true,
                false,
                &["<key>NSIsTouchNative</key>\n\t<true/>"],
            ),
            (
                "icon set",
                "Hello",
                false,
                true,
                &["<key>CFBundleIconFile</key>\n\t<string>AppIcon</string>"],
            ),
            (
                "name escaped",
                "Tom & Jerry",
                false,
                false,
                &["<string>Tom &amp; Jerry</string>"],
            ),
        ];
        for (name, app_name, touch_native, has_icon, wants) in cases {
            let plist = info_plist(&config(app_name, touch_native), "hello", "0.1.10", has_icon);
            template::assert_filled(name, [("Info.plist", plist.clone())], "Tom & Jerry");
            for want in wants {
                assert!(plist.contains(want), "{name}: no {want:?} in\n{plist}");
            }
        }
    }
}
