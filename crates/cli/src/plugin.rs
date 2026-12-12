//! Plugins' native code (docs/plugins.md): every package the app reaches through normal dependencies, the app
//! itself included, may declare Android and iOS code in its `[package.metadata.parallax]`; `cargo parallax` reads
//! it from `cargo metadata` and merges it into the generated Gradle and Xcode projects. The pattern is Expo's
//! (expo-module.config.json, found by autolinking in every dependency), Flutter's (pubspec `flutter: plugin:
//! platforms:`) and Tauri's (a mobile plugin's `android/` and `ios/` folders), declared in Cargo's own metadata table
//! instead of a second file; ledger rows in third_party/expo, flutter and tauri PORTED.md. Decisions are pure
//! functions over plain values; `android` reads the fragment files and `link_ios` runs the compilers.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

use crate::cargo::{MetaPackage, Metadata, capture, step};
use crate::error::CliError;
use crate::template::xml_escape;

const XCODE_FIX: &str = "Install Xcode from the App Store, open it once, then: sudo xcode-select -s /Applications/Xcode.app";

/// The keys that make a `[package.metadata.parallax]` table a plugin's: the name is generic, so a table with none of
/// them belongs to another tool and declares nothing (`inlays` alone declares no native code either, so it is not
/// here). To add a platform: a row, and its field in `Declared`.
const PLATFORMS: [&str; 2] = ["android", "ios"];

/// `[package.metadata.parallax]` with a `PLATFORMS` key. Unknown keys are then errors, as in parallax.toml (a
/// misspelt platform beside a real one fails; alone, it reads as another tool's table); paths are relative to the
/// crate's Cargo.toml.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Declared {
    pub android: Option<AndroidDeclared>,
    pub ios: Option<IosDeclared>,
    /// What `cargo parallax inlays` generates (inlays.rs).
    pub inlays: Option<InlaysDeclared>,
}

/// `[package.metadata.parallax.inlays]`.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct InlaysDeclared {
    /// The Kotlin package of the plugin's kinds.
    pub android_package: Option<String>,
    /// The spec files' directory; `inlays` when left out.
    pub specs: Option<PathBuf>,
}

/// `[package.metadata.parallax.android]`.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AndroidDeclared {
    /// Java source directory, compiled with the app's.
    pub java: Option<PathBuf>,
    /// `<uses-permission>` names.
    #[serde(default)]
    permissions: Vec<String>,
    /// A file of XML placed inside `<application>`: providers, services, receivers, `<meta-data>`.
    application: Option<PathBuf>,
    /// R8 keep rules for the Java that Rust calls over JNI (release builds shrink everything else away).
    proguard: Option<PathBuf>,
    /// Maven coordinates (`group:artifact:version`) from google() or mavenCentral(), each an `implementation` line.
    #[serde(default)]
    dependencies: Vec<String>,
}

/// `[package.metadata.parallax.ios]`.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct IosDeclared {
    /// Directory of `.swift`, `.m` and `.mm` files, compiled and linked into the app's binary.
    sources: Option<PathBuf>,
    /// System frameworks the sources need.
    #[serde(default)]
    frameworks: Vec<String>,
    /// Keys added to the app's Info.plist (usage descriptions, URL schemes).
    #[serde(default)]
    info_plist: BTreeMap<String, PlistValue>,
}

/// An Info.plist value, from its TOML form. Integer before Real, so whole numbers stay integers.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum PlistValue {
    Bool(bool),
    Integer(i64),
    Real(f64),
    String(String),
    Array(Vec<PlistValue>),
    Dict(BTreeMap<String, PlistValue>),
}

/// A package that declares native code.
#[derive(Debug, PartialEq)]
pub struct Plugin {
    pub name: String,
    pub version: String,
    /// Its Cargo.toml's directory, which declared paths are relative to.
    pub dir: PathBuf,
    pub declared: Declared,
}

/// Every package `app` reaches through normal dependencies (dev and build ones are not linked into it), itself
/// included, that has a `[package.metadata.parallax]`, in cargo metadata's package order. Platform-gated
/// dependencies count on every target: a plugin's native code is declared per platform already.
pub fn plugins(metadata: &Metadata, app: &MetaPackage) -> Result<Vec<Plugin>, CliError> {
    let nodes: BTreeMap<&str, &[crate::cargo::NodeDep]> = metadata
        .resolve
        .iter()
        .flat_map(|r| &r.nodes)
        .map(|n| (n.id.as_str(), n.deps.as_slice()))
        .collect();
    let mut reached = BTreeSet::from([app.id.as_str()]);
    let mut todo = vec![app.id.as_str()];
    while let Some(id) = todo.pop() {
        for dep in nodes.get(id).copied().unwrap_or_default() {
            let normal = dep.dep_kinds.iter().any(|k| k.kind.is_none());
            if normal && reached.insert(dep.pkg.as_str()) {
                todo.push(&dep.pkg);
            }
        }
    }
    metadata
        .packages
        .iter()
        .filter(|p| reached.contains(p.id.as_str()))
        .filter_map(|p| plugin(p).transpose())
        .collect()
}

fn plugin(package: &MetaPackage) -> Result<Option<Plugin>, CliError> {
    let Some(table) = package
        .metadata
        .get("parallax")
        .filter(|table| PLATFORMS.iter().any(|key| table.get(key).is_some()))
    else {
        return Ok(None);
    };
    let declared = Declared::deserialize(table).map_err(|e| CliError::PluginMetadata {
        plugin: package.name.clone(),
        reason: e.to_string(),
    })?;
    Ok(Some(Plugin {
        name: package.name.clone(),
        version: package.version.clone(),
        dir: package
            .manifest_path
            .parent()
            .unwrap_or(Path::new(""))
            .to_path_buf(),
        declared,
    }))
}

impl Plugin {
    /// `relative` under the plugin's directory, which must exist: a typo fails here, not deep in Gradle or Xcode.
    fn path(&self, key: &'static str, relative: &Path) -> Result<PathBuf, CliError> {
        let path = self.dir.join(relative);
        match path.exists() {
            true => Ok(path),
            false => Err(CliError::PluginPathMissing {
                plugin: self.name.clone(),
                key,
                path,
            }),
        }
    }
}

/// Every plugin's Android part, merged for the Gradle project.
#[derive(Debug, Default, PartialEq)]
pub struct Android {
    pub java: Vec<PathBuf>,
    /// Sorted, each once.
    pub permissions: BTreeSet<String>,
    /// The `<application>` fragments, each after a comment naming its plugin.
    pub application: String,
    pub proguard: Vec<PathBuf>,
    /// Maven coordinates, sorted, each once.
    pub dependencies: BTreeSet<String>,
}

pub fn android(plugins: &[Plugin]) -> Result<Android, CliError> {
    let mut merged = Android::default();
    for plugin in plugins {
        let Some(part) = &plugin.declared.android else {
            continue;
        };
        if let Some(java) = &part.java {
            merged.java.push(plugin.path("android.java", java)?);
        }
        merged.permissions.extend(part.permissions.iter().cloned());
        for coordinate in &part.dependencies {
            // group:artifact:version[:classifier][@type], nothing that could break out of the Groovy string.
            let parts = coordinate.split(':').count();
            let safe = coordinate
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-:@+".contains(c));
            if !(3..=4).contains(&parts) || !safe {
                return Err(CliError::PluginMetadata {
                    plugin: plugin.name.clone(),
                    reason: format!(
                        "android.dependencies: `{coordinate}` is not group:artifact:version"
                    ),
                });
            }
            merged.dependencies.insert(coordinate.clone());
        }
        if let Some(file) = &part.application {
            let path = plugin.path("android.application", file)?;
            let text = String::from_utf8_lossy(&crate::template::read(&path)?).into_owned();
            merged.application += &format!(
                "        <!-- {} -->\n{}\n",
                xml_comment(&format!("{}: {}", plugin.name, file.to_string_lossy())),
                text.trim_end()
            );
        }
        if let Some(rules) = &part.proguard {
            merged
                .proguard
                .push(plugin.path("android.proguard", rules)?);
        }
    }
    Ok(merged)
}

/// `text` made safe inside an XML comment, which may not hold `--`: a space goes between two hyphens.
fn xml_comment(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '-' && safe.ends_with('-') {
            safe.push(' ');
        }
        safe.push(c);
    }
    safe
}

/// A source language of iOS plugin code: what compiles it into one object file.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Language {
    /// All of a plugin's Swift files are one module, one object (`-wmo`).
    Swift,
    /// A clang language: one object per file.
    Clang(&'static ClangLanguage),
}

/// How clang compiles one C-family language, and what the app's link then needs.
#[derive(Debug, PartialEq)]
struct ClangLanguage {
    /// `clang` or `clang++`.
    driver: &'static str,
    /// Flags after the shared ones (`-c -fobjc-arc -fmodules -O2`).
    flags: &'static [&'static str],
    /// The object's suffix before `.o`, so a `.m` and a `.mm` of one name get two objects.
    suffix: &'static str,
    /// Libraries the app's link needs once a file of this language is in it.
    libraries: &'static [&'static str],
}

const OBJC: ClangLanguage = ClangLanguage {
    driver: "clang",
    flags: &[],
    suffix: "m",
    libraries: &[],
};

/// Objective-C++ (React Native's `.mm` modules): C++ modules on, C++20 as React Native builds, libc++ linked.
const OBJCXX: ClangLanguage = ClangLanguage {
    driver: "clang++",
    flags: &["-fcxx-modules", "-std=c++20"],
    suffix: "mm",
    libraries: &["-lc++"],
};

/// File extension → language. To add a language: a row (a clang one is a `ClangLanguage` const; another compiler
/// needs a `Language` variant and its arm in `compile_steps`, whose `match` has no wildcard).
const LANGUAGES: [(&str, Language); 3] = [
    ("swift", Language::Swift),
    ("m", Language::Clang(&OBJC)),
    ("mm", Language::Clang(&OBJCXX)),
];

/// One plugin's iOS sources.
#[derive(Debug, PartialEq)]
pub struct Sources {
    /// Swift module name: the package name, `-` as `_`.
    module: String,
    /// Sorted by path.
    files: Vec<(Language, PathBuf)>,
}

/// Every plugin's iOS part, merged.
#[derive(Debug, Default, PartialEq)]
pub struct Ios {
    sources: Vec<Sources>,
    frameworks: BTreeSet<String>,
    /// Key → (plugin that set it, value).
    info_plist: BTreeMap<String, (String, PlistValue)>,
}

/// Merges every plugin's iOS part. `taken`: keys cargo parallax's own Info.plist sets, which no plugin may set; a
/// key two plugins set must have one value.
pub fn ios(plugins: &[Plugin], taken: &BTreeSet<String>) -> Result<Ios, CliError> {
    let mut merged = Ios::default();
    for plugin in plugins {
        let Some(part) = &plugin.declared.ios else {
            continue;
        };
        if let Some(dir) = &part.sources {
            let dir = plugin.path("ios.sources", dir)?;
            let entries = std::fs::read_dir(&dir).map_err(|source| CliError::Io {
                path: dir.clone(),
                source,
            })?;
            let mut files: Vec<(Language, PathBuf)> = entries
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter_map(|path| {
                    let extension = path.extension()?.to_str()?;
                    let (_, language) = LANGUAGES.iter().find(|(e, _)| *e == extension)?;
                    Some((*language, path))
                })
                .collect();
            files.sort_by(|a, b| a.1.cmp(&b.1));
            merged.sources.push(Sources {
                module: plugin.name.replace('-', "_"),
                files,
            });
        }
        merged.frameworks.extend(part.frameworks.iter().cloned());
        for (key, value) in &part.info_plist {
            if taken.contains(key) {
                return Err(CliError::PluginPlistKeyTaken {
                    plugin: plugin.name.clone(),
                    key: key.clone(),
                });
            }
            match merged.info_plist.get(key) {
                Some((first, existing)) if existing != value => {
                    return Err(CliError::PluginPlistConflict {
                        key: key.clone(),
                        first: first.clone(),
                        second: plugin.name.clone(),
                    });
                }
                Some(_) => {}
                None => {
                    merged
                        .info_plist
                        .insert(key.clone(), (plugin.name.clone(), value.clone()));
                }
            }
        }
    }
    Ok(merged)
}

/// Every `<key>` in an Info.plist's text, nested ones included (a plugin naming one of those is refused too, which
/// is harmless).
pub fn plist_keys(plist: &str) -> BTreeSet<String> {
    plist
        .split("<key>")
        .skip(1)
        .filter_map(|rest| rest.split_once("</key>").map(|(key, _)| key.to_string()))
        .collect()
}

/// The plugins' Info.plist entries, as lines of the top-level `<dict>`.
pub fn plist_entries(ios: &Ios) -> String {
    ios.info_plist
        .iter()
        .map(|(key, (_, value))| {
            format!(
                "\t<key>{}</key>\n\t{}\n",
                xml_escape(key),
                plist_value(value)
            )
        })
        .collect()
}

fn plist_value(value: &PlistValue) -> String {
    match value {
        PlistValue::Bool(true) => "<true/>".into(),
        PlistValue::Bool(false) => "<false/>".into(),
        PlistValue::Integer(n) => format!("<integer>{n}</integer>"),
        PlistValue::Real(x) => format!("<real>{x}</real>"),
        PlistValue::String(s) => format!("<string>{}</string>", xml_escape(s)),
        PlistValue::Array(items) => format!(
            "<array>{}</array>",
            items.iter().map(plist_value).collect::<String>()
        ),
        PlistValue::Dict(entries) => format!(
            "<dict>{}</dict>",
            entries
                .iter()
                .map(|(k, v)| format!("<key>{}</key>{}", xml_escape(k), plist_value(v)))
                .collect::<String>()
        ),
    }
}

/// `xcrun` arguments compiling one plugin's sources into objects under `out`, and each object. `stamp` (a hash of
/// the sources' contents, `link_ios`) is in every object's name: cargo relinks the app only when its link arguments
/// change, so new sources must mean new names. Each language has its own suffix, so no two objects share a name.
fn compile_steps(
    sources: &Sources,
    sdk: &str,
    target: &str,
    out: &Path,
    stamp: u64,
) -> Vec<(Vec<String>, PathBuf)> {
    let xcrun = |tool: &str| -> Vec<String> { vec!["--sdk".into(), sdk.into(), tool.into()] };
    let path = |p: &Path| p.to_string_lossy().into_owned();
    let module = &sources.module;
    let mut steps = Vec::new();
    for (_, language) in LANGUAGES {
        let files: Vec<&PathBuf> = sources
            .files
            .iter()
            .filter(|(l, _)| *l == language)
            .map(|(_, file)| file)
            .collect();
        if files.is_empty() {
            continue;
        }
        match language {
            Language::Swift => {
                let object = out.join(format!("{module}.{stamp:016x}.swift.o"));
                let mut args = xcrun("swiftc");
                args.extend(
                    [
                        "-parse-as-library",
                        "-wmo",
                        "-O",
                        "-emit-object",
                        "-module-name",
                        module,
                        "-target",
                        target,
                        "-o",
                    ]
                    .map(String::from),
                );
                args.push(path(&object));
                args.extend(files.iter().map(|f| path(f)));
                steps.push((args, object));
            }
            Language::Clang(clang) => {
                for file in files {
                    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
                    let suffix = clang.suffix;
                    let object = out.join(format!("{module}.{stamp:016x}.{stem}.{suffix}.o"));
                    let mut args = xcrun(clang.driver);
                    args.extend(["-c", "-fobjc-arc", "-fmodules", "-O2"].map(String::from));
                    args.extend(clang.flags.iter().map(|flag| flag.to_string()));
                    args.extend(["-target", target, "-o"].map(String::from));
                    args.extend([path(&object), path(file)]);
                    steps.push((args, object));
                }
            }
        }
    }
    steps
}

/// A hash of every plugin source's path and contents and of the clang target: what the objects are built from.
/// std's SipHash with its fixed keys, so the same inputs give the same stamp on every run of one cargo-parallax.
fn stamp(ios: &Ios, target: &str) -> Result<u64, CliError> {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::hash::DefaultHasher::new();
    target.hash(&mut hasher);
    for (_, file) in ios.sources.iter().flat_map(|s| &s.files) {
        file.hash(&mut hasher);
        crate::template::read(file)?.hash(&mut hasher);
    }
    Ok(hasher.finish())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TargetInfo {
    paths: TargetPaths,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TargetPaths {
    runtime_library_paths: Vec<String>,
}

/// Where the Swift runtime's libraries are for a target, from `swiftc -print-target-info` (swift-rs's build script
/// reads the same key), so Swift objects' autolinked `-lswiftCore` and friends resolve.
fn swift_library_paths(target_info: &[u8]) -> Result<Vec<String>, CliError> {
    let info: TargetInfo =
        serde_json::from_slice(target_info).map_err(|e| CliError::ToolOutput {
            tool: "swiftc -print-target-info",
            reason: e.to_string(),
        })?;
    Ok(info.paths.runtime_library_paths)
}

/// The linker arguments that put the objects, the Swift runtime's search paths, the clang languages' libraries
/// (each once) and the frameworks into the app.
fn link_args(ios: &Ios, objects: &[PathBuf], swift_paths: &[String]) -> Vec<String> {
    let objects = objects.iter().map(|o| o.to_string_lossy().into_owned());
    let search = swift_paths.iter().map(|p| format!("-L{p}"));
    let libraries: BTreeSet<String> = ios
        .sources
        .iter()
        .flat_map(|s| &s.files)
        .flat_map(|(language, _)| match language {
            Language::Swift => &[][..],
            Language::Clang(clang) => clang.libraries,
        })
        .map(|library| library.to_string())
        .collect();
    let frameworks = ios
        .frameworks
        .iter()
        .flat_map(|f| ["-framework".to_string(), f.clone()]);
    objects
        .chain(search)
        .chain(libraries)
        .chain(frameworks)
        .collect()
}

/// Compiles every plugin's iOS sources for the clang `target` (`arm64-apple-ios17.0-simulator`, ios.rs) into `out`,
/// emptied first, and returns the linker arguments for the app's binary (none without plugin iOS code, so the build
/// stays a plain `cargo build`).
pub fn link_ios(ios: &Ios, sdk: &str, target: &str, out: &Path) -> Result<Vec<String>, CliError> {
    if ios.sources.is_empty() && ios.frameworks.is_empty() {
        return Ok(Vec::new());
    }
    let stamp = stamp(ios, target)?;
    crate::template::clear(out)?;
    std::fs::create_dir_all(out).map_err(|source| CliError::Io {
        path: out.to_path_buf(),
        source,
    })?;
    let mut objects = Vec::new();
    for sources in &ios.sources {
        for (args, object) in compile_steps(sources, sdk, target, out, stamp) {
            step(
                Command::new("xcrun").args(&args),
                "plugin compile",
                XCODE_FIX,
                format!(
                    "A plugin's iOS source failed to compile: {}",
                    sources.module
                ),
            )?;
            objects.push(object);
        }
    }
    let has_swift = ios
        .sources
        .iter()
        .any(|s| s.files.iter().any(|(l, _)| *l == Language::Swift));
    let swift_paths = match has_swift {
        true => swift_library_paths(&capture(
            Command::new("xcrun").args([
                "--sdk",
                sdk,
                "swiftc",
                "-target",
                target,
                "-print-target-info",
            ]),
            "swiftc -print-target-info",
            XCODE_FIX,
        )?)?,
        false => Vec::new(),
    };
    Ok(link_args(ios, &objects, &swift_paths))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cargo::{DepKind, NodeDep, Resolve, ResolveNode};

    fn package(name: &str, metadata: serde_json::Value) -> MetaPackage {
        MetaPackage {
            name: name.into(),
            version: "0.1.0".into(),
            id: format!("{name}-id"),
            manifest_path: format!("/{name}/Cargo.toml").into(),
            targets: Vec::new(),
            metadata,
        }
    }

    fn dep(to: &str, kinds: &[Option<&str>]) -> NodeDep {
        NodeDep {
            pkg: format!("{to}-id"),
            dep_kinds: kinds
                .iter()
                .map(|k| DepKind {
                    kind: k.map(String::from),
                })
                .collect(),
        }
    }

    #[test]
    fn plugins_reached_table() {
        let native = serde_json::json!({ "parallax": { "android": { "permissions": ["P"] } } });
        let packages = ["app", "lib", "deep", "dev", "build", "other", "plain"]
            .map(|n| match n {
                "plain" => package(n, serde_json::json!({ "docs.rs": {} })),
                _ => package(n, native.clone()),
            })
            .into();
        let nodes = vec![
            ResolveNode {
                id: "app-id".into(),
                deps: vec![
                    dep("lib", &[None]),
                    dep("dev", &[Some("dev")]),
                    dep("build", &[Some("build")]),
                    dep("plain", &[None]),
                ],
            },
            ResolveNode {
                id: "lib-id".into(),
                deps: vec![dep("deep", &[Some("dev"), None])],
            },
            ResolveNode {
                id: "other-id".into(),
                deps: vec![dep("lib", &[None])],
            },
        ];
        let metadata = Metadata {
            packages,
            target_directory: "/t".into(),
            resolve: Some(Resolve { nodes }),
        };
        // (row name, app, expected plugins)
        let cases: [(&str, &str, &[&str]); 3] = [
            (
                "normal deps, transitively and the app itself; no dev, build or undeclared",
                "app",
                &["app", "lib", "deep"],
            ),
            (
                "another workspace member's deps are not the app's",
                "lib",
                &["lib", "deep"],
            ),
            ("a package nothing reaches from", "deep", &["deep"]),
        ];
        for (name, app, want) in cases {
            let app = package(app, serde_json::Value::Null);
            let got: Vec<String> = plugins(&metadata, &app)
                .expect("declared metadata parses")
                .into_iter()
                .map(|p| p.name)
                .collect();
            assert_eq!(got, want, "{name}");
        }
    }

    #[test]
    fn declared_table() {
        // (row name, [package.metadata] as JSON, expected: Ok(declares android, declares ios) or the error variant)
        type Case<'a> = (
            &'a str,
            serde_json::Value,
            Result<Option<(bool, bool)>, &'a str>,
        );
        let cases: [Case; 8] = [
            ("no metadata", serde_json::Value::Null, Ok(None)),
            (
                "other tools only",
                serde_json::json!({ "docs.rs": { "all-features": true } }),
                Ok(None),
            ),
            (
                "both platforms",
                serde_json::json!({ "parallax": {
                    "android": { "java": "android/java", "permissions": ["android.permission.VIBRATE"] },
                    "ios": { "sources": "ios", "frameworks": ["UIKit"], "info_plist": { "A": "b", "N": 1, "L": [true] } }
                } }),
                Ok(Some((true, true))),
            ),
            (
                "one platform, empty",
                serde_json::json!({ "parallax": { "ios": {} } }),
                Ok(Some((false, true))),
            ),
            (
                "empty table is no plugin",
                serde_json::json!({ "parallax": {} }),
                Ok(None),
            ),
            (
                "another tool's parallax table is no plugin",
                serde_json::json!({ "parallax": { "speed": 0.5, "layers": ["sky"] } }),
                Ok(None),
            ),
            (
                "unknown key",
                serde_json::json!({ "parallax": { "android": { "jav": "x" } } }),
                Err("PluginMetadata"),
            ),
            (
                "unknown platform beside ours",
                serde_json::json!({ "parallax": { "android": {}, "symbian": {} } }),
                Err("PluginMetadata"),
            ),
        ];
        for (name, metadata, want) in cases {
            let got = plugin(&package("p", metadata))
                .map(|p| p.map(|p| (p.declared.android.is_some(), p.declared.ios.is_some())))
                .map_err(|e| e.variant());
            assert_eq!(got, want.map_err(String::from), "{name}");
        }
    }

    /// A plugin rooted at this crate's directory, so declared paths name real files.
    fn here(name: &str, declared: serde_json::Value) -> Plugin {
        Plugin {
            name: name.into(),
            version: "0.1.0".into(),
            dir: env!("CARGO_MANIFEST_DIR").into(),
            declared: Declared::deserialize(&declared).expect("test metadata parses"),
        }
    }

    #[test]
    fn android_merge_table() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let a = here(
            "a",
            serde_json::json!({ "android": {
                "java": "src", "permissions": ["Z", "A"], "proguard": "templates/android/proguard-rules.pro",
                "dependencies": ["org.example:z:1.0", "org.example:a:2.0"]
            } }),
        );
        let b = here(
            "b",
            serde_json::json!({ "android": {
                "permissions": ["A"], "application": "templates/android/settings.gradle",
                "dependencies": ["org.example:a:2.0"]
            } }),
        );
        let ios_only = here("c", serde_json::json!({ "ios": {} }));
        let merged = android(&[a, b, ios_only]).expect("paths exist");
        assert_eq!(merged.java, [dir.join("src")]);
        assert_eq!(
            merged.permissions,
            BTreeSet::from(["A".into(), "Z".into()]),
            "sorted, each once"
        );
        assert_eq!(
            merged.dependencies,
            BTreeSet::from(["org.example:a:2.0".into(), "org.example:z:1.0".into()]),
            "sorted, each once"
        );
        // (row name, coordinate): each refused
        let bad = [
            ("two parts", "org.example:a"),
            ("quote breaks the Groovy string", "org.example:a:1.0'"),
            ("space", "org.example:a: 1.0"),
            ("five parts", "a:b:c:d:e"),
        ];
        for (name, coordinate) in bad {
            let got = android(&[here(
                "p",
                serde_json::json!({ "android": { "dependencies": [coordinate] } }),
            )])
            .map_err(|e| e.variant());
            assert_eq!(got, Err("PluginMetadata".to_string()), "{name}");
        }
        assert_eq!(
            merged.proguard,
            [dir.join("templates/android/proguard-rules.pro")]
        );
        assert!(
            merged
                .application
                .starts_with("        <!-- b: templates/android/settings.gradle -->\n"),
            "fragment after its plugin's comment: {}",
            merged.application
        );
        // (row name, text, the comment's safe form: no `--`)
        let comments = [
            ("plain", "p: android/a.xml", "p: android/a.xml"),
            ("double hyphen", "p--x: a--b.xml", "p- -x: a- -b.xml"),
            ("triple hyphen", "a---b", "a- - -b"),
            ("markup stays (a comment holds it)", "<&>", "<&>"),
        ];
        for (name, text, want) in comments {
            assert_eq!(xml_comment(text), want, "{name}");
        }
        // (row name, declared android table, expected error variant)
        let errors = [
            ("missing java dir", serde_json::json!({ "java": "nope" })),
            (
                "missing fragment",
                serde_json::json!({ "application": "nope.xml" }),
            ),
            (
                "missing rules",
                serde_json::json!({ "proguard": "nope.pro" }),
            ),
        ];
        for (name, table) in errors {
            let got = android(&[here("p", serde_json::json!({ "android": table }))])
                .map_err(|e| e.variant());
            assert_eq!(got, Err("PluginPathMissing".to_string()), "{name}");
        }
    }

    #[test]
    fn ios_merge_table() {
        let taken = plist_keys(include_str!("../templates/ios/Runner/Info.plist"));
        assert!(taken.contains("CFBundleIdentifier") && taken.contains("UISceneDelegateClassName"));
        let plist =
            |entries: serde_json::Value| serde_json::json!({ "ios": { "info_plist": entries } });
        // (row name, plugins' declared tables, expected Info.plist lines or the error variant)
        let cases: [(&str, Vec<serde_json::Value>, Result<&str, &str>); 6] = [
            ("none", vec![], Ok("")),
            (
                "string escaped, sorted by key",
                vec![plist(serde_json::json!({ "NSB": "x & y", "NSA": true }))],
                Ok("\t<key>NSA</key>\n\t<true/>\n\t<key>NSB</key>\n\t<string>x &amp; y</string>\n"),
            ),
            (
                "nested values",
                vec![plist(serde_json::json!({ "K": [1, 2.5, { "d": false }] }))],
                Ok(
                    "\t<key>K</key>\n\t<array><integer>1</integer><real>2.5</real><dict><key>d</key><false/></dict></array>\n",
                ),
            ),
            (
                "two plugins, same value",
                vec![
                    plist(serde_json::json!({ "K": "v" })),
                    plist(serde_json::json!({ "K": "v" })),
                ],
                Ok("\t<key>K</key>\n\t<string>v</string>\n"),
            ),
            (
                "two plugins, different values",
                vec![
                    plist(serde_json::json!({ "K": "v" })),
                    plist(serde_json::json!({ "K": "w" })),
                ],
                Err("PluginPlistConflict"),
            ),
            (
                "cargo parallax's own key",
                vec![plist(serde_json::json!({ "CFBundleIdentifier": "x" }))],
                Err("PluginPlistKeyTaken"),
            ),
        ];
        for (name, tables, want) in cases {
            let plugins: Vec<Plugin> = tables.into_iter().map(|t| here("p", t)).collect();
            let got = ios(&plugins, &taken)
                .map(|i| plist_entries(&i))
                .map_err(|e| e.variant());
            assert_eq!(got, want.map(String::from).map_err(String::from), "{name}");
        }
        let missing = here("p", serde_json::json!({ "ios": { "sources": "nope" } }));
        assert_eq!(
            ios(&[missing], &taken).map_err(|e| e.variant()),
            Err("PluginPathMissing".to_string()),
            "missing sources dir"
        );
    }

    #[test]
    fn compile_and_link_table() {
        let sources = Sources {
            module: "hello_plugin".into(),
            files: vec![
                (Language::Clang(&OBJC), "/p/ios/A.m".into()),
                (Language::Clang(&OBJCXX), "/p/ios/A.mm".into()),
                (Language::Swift, "/p/ios/B.swift".into()),
                (Language::Swift, "/p/ios/C.swift".into()),
            ],
        };
        let target = "arm64-apple-ios17.0-simulator";
        // Objects are joined onto the output directory, so the expected ones are too (`\` on Windows).
        let out = Path::new("/o");
        let swift = out.join("hello_plugin.00000000000000ab.swift.o");
        let objc = out.join("hello_plugin.00000000000000ab.A.m.o");
        let objcxx = out.join("hello_plugin.00000000000000ab.A.mm.o");
        let steps = compile_steps(&sources, "iphonesimulator", target, out, 0xab);
        let lines: Vec<(String, PathBuf)> =
            steps.into_iter().map(|(a, o)| (a.join(" "), o)).collect();
        assert_eq!(
            lines,
            [
                (
                    format!(
                        "--sdk iphonesimulator swiftc -parse-as-library -wmo -O -emit-object -module-name hello_plugin -target arm64-apple-ios17.0-simulator -o {} /p/ios/B.swift /p/ios/C.swift",
                        swift.display()
                    ),
                    swift,
                ),
                (
                    format!(
                        "--sdk iphonesimulator clang -c -fobjc-arc -fmodules -O2 -target arm64-apple-ios17.0-simulator -o {} /p/ios/A.m",
                        objc.display()
                    ),
                    objc,
                ),
                (
                    format!(
                        "--sdk iphonesimulator clang++ -c -fobjc-arc -fmodules -O2 -fcxx-modules -std=c++20 -target arm64-apple-ios17.0-simulator -o {} /p/ios/A.mm",
                        objcxx.display()
                    ),
                    objcxx,
                ),
            ],
            "one Swift object per plugin, one object per ObjC and ObjC++ file (A.m and A.mm apart), the stamp in each name"
        );
        // An Objective-C file named swift.m gets its own object beside the Swift one.
        let clash = Sources {
            module: "m".into(),
            files: vec![
                (Language::Clang(&OBJC), "/p/swift.m".into()),
                (Language::Swift, "/p/S.swift".into()),
            ],
        };
        let objects: Vec<PathBuf> = compile_steps(&clash, "iphoneos", target, out, 1)
            .into_iter()
            .map(|(_, o)| o)
            .collect();
        assert_eq!(
            objects,
            [
                out.join("m.0000000000000001.swift.o"),
                out.join("m.0000000000000001.swift.m.o")
            ]
        );
        let info = br#"{"target":{"triple":"arm64-apple-ios17.0-simulator"},"paths":{"runtimeLibraryPaths":["/sdk/usr/lib/swift","/xc/usr/lib/swift/iphonesimulator"],"runtimeResourcePath":"/xc/usr/lib/swift"}}"#;
        let paths = swift_library_paths(info).expect("swiftc's JSON");
        let linked = |files: Vec<(Language, PathBuf)>| Ios {
            sources: vec![Sources {
                module: "m".into(),
                files,
            }],
            frameworks: BTreeSet::from(["UIKit".to_string(), "Foundation".to_string()]),
            info_plist: BTreeMap::new(),
        };
        // (name, sources' languages, link arguments after the object and the Swift paths)
        let objcxx_file = |name: &str| (Language::Clang(&OBJCXX), PathBuf::from(name));
        type Files = Vec<(Language, PathBuf)>;
        let rows: [(&str, Files, &[&str]); 3] = [
            (
                "no C++: no libc++",
                vec![(Language::Clang(&OBJC), "/p/a.m".into())],
                &[],
            ),
            (
                "an .mm file links libc++",
                vec![objcxx_file("/p/a.mm")],
                &["-lc++"],
            ),
            (
                "two .mm files link it once",
                vec![objcxx_file("/p/a.mm"), objcxx_file("/p/b.mm")],
                &["-lc++"],
            ),
        ];
        for (name, files, libraries) in rows {
            let mut want = vec![
                "/o/a.o",
                "-L/sdk/usr/lib/swift",
                "-L/xc/usr/lib/swift/iphonesimulator",
            ];
            want.extend_from_slice(libraries);
            want.extend(["-framework", "Foundation", "-framework", "UIKit"]);
            assert_eq!(
                link_args(&linked(files), &["/o/a.o".into()], &paths),
                want,
                "{name}"
            );
        }
        assert_eq!(
            swift_library_paths(b"{}").map_err(|e| e.variant()),
            Err("ToolOutput".to_string())
        );
    }

    /// The stamp in the objects' names follows the sources' contents, so an edited Swift or Objective-C file changes
    /// the link arguments and cargo relinks the app; nothing changed, the same names, so cargo keeps it fresh.
    #[test]
    fn stamp_follows_the_sources() {
        let dir = std::env::temp_dir().join(format!("parallax-stamp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let file = dir.join("Greeting.swift");
        let ios_of = |file: &Path| Ios {
            sources: vec![Sources {
                module: "p".into(),
                files: vec![(Language::Swift, file.to_path_buf())],
            }],
            ..Ios::default()
        };
        let ios = ios_of(&file);
        let target = "arm64-apple-ios17.0-simulator";
        std::fs::write(&file, "let a = 1").expect("write");
        let first = stamp(&ios, target).expect("reads");
        // (row name, change before stamping, stamp changes)
        let rows: [(&str, &dyn Fn() -> Ios, &str, bool); 4] = [
            ("nothing changed", &|| ios_of(&file), target, false),
            (
                "another target",
                &|| ios_of(&file),
                "arm64-apple-ios17.0",
                true,
            ),
            (
                "a source edited",
                &|| {
                    std::fs::write(&file, "let a = 2").expect("write");
                    ios_of(&file)
                },
                target,
                true,
            ),
            (
                "edited back",
                &|| {
                    std::fs::write(&file, "let a = 1").expect("write");
                    ios_of(&file)
                },
                target,
                false,
            ),
        ];
        for (name, change, target, changes) in rows {
            let ios = change();
            assert_eq!(
                stamp(&ios, target).expect("reads") != first,
                changes,
                "{name}"
            );
        }
        std::fs::remove_dir_all(&dir).expect("cleanup");
        let no_code = Ios::default();
        assert_eq!(
            link_ios(
                &no_code,
                "iphonesimulator",
                target,
                Path::new("/nonexistent/out")
            )
            .map_err(|e| e.variant()),
            Ok(Vec::new()),
            "no plugin iOS code: no compiler, no directory, a plain cargo build"
        );
    }
}
