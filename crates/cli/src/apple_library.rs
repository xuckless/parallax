//! `cargo parallax build ios --library` (and macos): the app crate's islands for someone else's app, as a Swift
//! package (docs/native-islands.md). The app's `cdylib`, plugins' native code linked in, becomes a framework per SDK;
//! `xcodebuild` joins them in an XCFramework, beside parallax's Swift views in source, which the host's own Swift
//! compiles.
//!
//! The XCFramework step is ported from flutter/flutter packages/flutter_tools/lib/src/commands/build_ios_framework.dart
//! (`produceXCFramework`) @ 3.50.1. Copyright 2014 The Flutter Authors. BSD-3-Clause, see
//! third_party/flutter/LICENSE.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cargo::{App, Profile, step};
use crate::config::Config;
use crate::error::CliError;
use crate::template::{self, read, render, write};
use crate::{plugin, version};

/// What an OS's library is built as. A row per OS: ios.rs, macos.rs.
pub struct Library<'a> {
    /// The generated directory's name under `target/parallax/`.
    pub directory: &'static str,
    pub os: &'static plugin::AppleOs,
    /// Package.swift's `platforms` entry.
    pub platforms: String,
    /// The Info.plist key that holds `minimum`.
    pub minimum_key: &'static str,
    pub minimum: &'a str,
    /// The variable cargo and build scripts read `minimum` from.
    pub deployment_env: &'static str,
    pub sdks: Vec<Sdk>,
}

/// One SDK's framework.
pub struct Sdk {
    /// `xcrun --sdk`.
    pub name: &'static str,
    /// Its name in `CFBundleSupportedPlatforms`.
    pub platform: &'static str,
    /// (Rust target, clang and swiftc target), one per CPU.
    pub archs: Vec<(&'static str, String)>,
}

/// The framework's name, its binary's and its module's: what ParallaxIsland.swift imports.
const CORE: &str = "ParallaxCore";

/// Files of the framework, beside its binary and Info.plist. `{{key}}` is filled from `command`'s variables.
const MODULE_MAP: &str = include_str!("../templates/library/apple/module.modulemap");
const INFO_PLIST: &str = include_str!("../templates/library/apple/Info.plist");
const PACKAGE_SWIFT: &str = include_str!("../templates/library/apple/Package.swift");

/// The facade's Swift views and the C header they and the framework share, relative to the `parallax` crate.
const SWIFT: &str = "apple/ParallaxIsland.swift";
const HEADER: &str = "apple/parallax_islands.h";

const XCODE_FIX: &str = "Install Xcode from the App Store, open it once, then: sudo xcode-select -s /Applications/Xcode.app";

/// Builds the package and says where it is.
pub fn command(
    app_dir: &Path,
    config: &Config,
    profile: Profile,
    library: &Library,
) -> Result<(), CliError> {
    let app = App::find(app_dir)?;
    let binary = format!("lib{}.dylib", app.package.cdylib()?);
    let facade = app
        .metadata
        .packages
        .iter()
        .find(|package| package.name == "parallax")
        .and_then(|package| package.manifest_path.parent())
        .filter(|dir| dir.join(SWIFT).exists())
        .ok_or_else(|| CliError::NoIslands(app.package.name.clone()))?;

    let plugins = plugin::plugins(&app.metadata, &app.package)?;
    let native = plugin::apple(&plugins, library.os, &plugin::plist_keys(INFO_PLIST))?;
    let package = app.generated(library.directory);
    template::clear(&package)?;
    let (version_name, version_number) = version::apple(config.version(&app.package.version));

    let mut frameworks = Vec::new();
    for sdk in &library.sdks {
        let framework = package
            .join("build")
            .join(sdk.name)
            .join(format!("{CORE}.framework"));
        let mut binaries = Vec::new();
        // One cargo build per CPU: each links its own objects.
        for (triple, clang_target) in &sdk.archs {
            let mut link_args = plugin::link_apple(
                &native,
                library.os,
                sdk.name,
                clang_target,
                &app.artifact(triple, profile, "parallax-plugins"),
            )?;
            // Where the host app embeds it.
            link_args.push(format!("-Wl,-install_name,@rpath/{CORE}.framework/{CORE}"));
            app.build(
                &["--lib", "--crate-type", "cdylib"],
                profile,
                &[triple],
                &[(library.deployment_env, OsStr::new(library.minimum))],
                &link_args,
            )?;
            binaries.push(app.artifact(triple, profile, &binary));
        }
        let vars = [
            ("bundle_id", template::xml_escape(&config.id)),
            ("version_name", version_name.clone()),
            ("version_number", version_number.clone()),
            ("platform", sdk.platform.to_string()),
            ("minimum_key", library.minimum_key.to_string()),
            ("minimum", library.minimum.to_string()),
        ];
        let files = [
            ("Info.plist", render(INFO_PLIST, &vars).into_bytes()),
            ("Modules/module.modulemap", MODULE_MAP.into()),
            ("Headers/parallax_islands.h", read(&facade.join(HEADER))?),
        ];
        for (path, bytes) in &files {
            write(&framework.join(path), bytes)?;
        }
        step(
            Command::new("xcrun")
                .args(["lipo", "-create"])
                .args(&binaries)
                .arg("-output")
                .arg(framework.join(CORE)),
            "lipo -create",
            XCODE_FIX,
            String::new(),
        )?;
        frameworks.push(framework);
    }
    xcframework(&frameworks, &package.join(format!("{CORE}.xcframework")))?;
    template::clear(&package.join("build"))?;

    write(
        &package.join("Sources/ParallaxIslands/ParallaxIsland.swift"),
        &read(&facade.join(SWIFT))?,
    )?;
    write(
        &package.join("Package.swift"),
        render(PACKAGE_SWIFT, &[("platforms", library.platforms.clone())]).as_bytes(),
    )?;
    println!("cargo parallax: Swift package in {}", package.display());
    println!(
        "  In the host app: add it as a local package, then `import ParallaxIslands` (docs/native-islands.md)"
    );
    // The host app's own bundle is where these are looked up.
    if config.assets.is_some() {
        let assets = package.join("assets");
        template::copy_assets(app_dir, config, &assets)?;
        println!(
            "  Add {} to the host app's target as a folder: app.assets are read from its bundle",
            assets.display()
        );
    }
    let entries = plugin::plist_entries(&native);
    if !entries.is_empty() {
        println!("  The plugins need these in the host app's Info.plist:\n{entries}");
    }
    Ok(())
}

/// Flutter's `produceXCFramework`, without its debug symbols and signing (the host signs what it embeds).
fn xcframework(frameworks: &[PathBuf], output: &Path) -> Result<(), CliError> {
    let mut command = Command::new("xcrun");
    command.args(["xcodebuild", "-create-xcframework"]);
    for framework in frameworks {
        command.arg("-framework").arg(framework);
    }
    step(
        command.arg("-output").arg(output),
        "xcodebuild -create-xcframework",
        XCODE_FIX,
        String::new(),
    )
}
