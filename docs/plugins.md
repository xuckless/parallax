# Plugins

A plugin is a crate that adds to Parallax apps: Rust API, and Java or Swift where the OS has the feature. This is
the contract every plugin keeps, ours (`parallax-native-ui`) and third parties' alike. Versioning rules:
[api-stability.md](api-stability.md).

## The contract

1. **Depend on `parallax = "0.N"` only**, never on `parallax-gpui*`, `gpui*` or the inner `parallax-*` crates. One
   facade version pins a tested set ([compatibility.md](compatibility.md)), and its exact `=` fork pins make cargo
   refuse a plugin built for another line, with a version error rather than type errors. The template's CI checks it.
2. **Use Tier A extension points** (`RootPlugin`, theme presets, behaviour rows) where they exist; code against
   `parallax::gpui` (Tier B) is the plugin's own risk in each new line.
3. **Name it neutrally**: no `parallax-` prefix (that is the project's own namespace, AGENTS.md naming), no Apple,
   Google or Microsoft marks. `cargo parallax new --plugin` refuses `parallax*` names, and Java or Swift keywords
   (the name becomes the Java package segment and the Swift module).
4. **Declare native code** in `[package.metadata.parallax]` (below), nowhere else: no build script copying files.
5. **Keep a compatibility table** in the README: one row per plugin release with its `parallax` line and Rust.
6. **CI on every target** against the facade, plus `cargo-semver-checks` once published (the template's workflow).

## `cargo parallax new --plugin <name>`

Writes `./<name>/` from [templates/plugin/](../crates/cli/templates/plugin/) ([new.rs](../crates/cli/src/new.rs)): a
lib whose `greeting(window)` calls Java on Android (`parallax::android::jni` inside
`parallax::android::with_activity`, both Tier A; `parallax::android::jni_helpers` has the local frame, string and
`String[]` helpers parallax-android's own services use) and Swift on iOS (a `@_cdecl` C symbol), Rust elsewhere; `example/`
(an app: `cd example && cargo parallax run android`); README with the compatibility row; `LICENSE-MIT` and
`LICENSE-APACHE` (`MIT OR Apache-2.0`); `rust-toolchain.toml` at the line's toolchain; `.github/workflows/ci.yml`
(facade-only check, fmt/clippy/test on three desktops, clippy plus `cargo parallax build` for Android, iOS and the
web, semver checks on pull requests). The template's manifests are stored as `Cargo.toml.tmpl` (`cargo package` drops
a directory holding a `Cargo.toml`; a test refuses one under `templates/`) and written as `Cargo.toml`.

## `[package.metadata.parallax]`

Read by [plugin.rs](../crates/cli/src/plugin.rs) from every package the app reaches through normal dependencies
(dev and build dependencies are skipped; the app itself counts), in `cargo metadata` order. A table with an
`android` or `ios` key is a plugin's, and then unknown keys are errors; one with neither belongs to another tool
(the name is generic) and is ignored, so a misspelt platform alone declares nothing. Paths are relative to the
crate's `Cargo.toml` and must exist.

| Key | What cargo parallax does with it |
|---|---|
| `android.java` | A directory added to the Gradle project's `java.srcDirs` |
| `android.permissions` | `<uses-permission>` lines, merged and sorted, each once |
| `android.application` | A file of XML placed inside `<application>` as written (providers, services, receivers, `<meta-data>`) |
| `android.proguard` | Keep rules added to release builds' R8 files: keep every class Rust calls over JNI |
| `android.dependencies` | Maven coordinates (`group:artifact:version`, from `google()` or `mavenCentral()`), merged and sorted, each an `implementation` line in the Gradle project |
| `ios.sources` | Its `.swift` files compiled as one module (`swiftc -wmo -emit-object`, module = crate name) each `.m` by `clang -fobjc-arc` and each `.mm` (Objective-C++, as React Native's modules) by `clang++ -fobjc-arc -fcxx-modules -std=c++20`, with `-lc++` on the link once there is one, for the build's target and `ios.min_ios`; the objects, the Swift runtime's paths (`swiftc -print-target-info`) and the frameworks go to the app's link through `cargo rustc`. Object names carry a hash of the sources, so an edited file relinks the app |
| `ios.frameworks` | `-framework <name>` for the link, merged |
| `ios.info_plist` | Keys added to the app's Info.plist (TOML strings, booleans, numbers, arrays, tables). Keys cargo parallax sets are refused; two plugins setting one key must agree |

`parallax-android` declares its own Java this way ([Cargo.toml](../crates/android/Cargo.toml)). Native code is built
only by `cargo parallax`: a plain `cargo build` builds the Rust side, and an iOS binary that calls a plugin's Swift
then fails to link. Not yet supported: CocoaPods/SwiftPM dependencies, Kotlin, resources and assets, macOS
and desktop native code (desktop plugins use Rust crates).

Patterns ported (ledgers): Expo's module config and autolinking ([third_party/expo](../third_party/expo/PORTED.md)),
Flutter's pubspec `flutter: plugin: platforms:`
([third_party/flutter](../third_party/flutter/PORTED.md)), Tauri's mobile plugin folders
([third_party/tauri](../third_party/tauri/PORTED.md)).

## In this repository

[parallax-native-ui](native-ui.md) (`plugins/native-ui`) was the first real plugin: made by `cargo parallax new --plugin
native-ui`, renamed (the CLI refuses `parallax*` names; ours is the project's own), a workspace member with path
dependencies, a `PLUGINS` row in [ci-tiers.py](../scripts/ci-tiers.py) and device jobs; so are [presets](presets.md) and [3d](plugin-3d.md).

## Activity results

Android plugin Java that needs an Activity result or the Activity's end: [plugins-android.md](plugins-android.md).

## Pilot

[examples/plugin-hello](../examples/plugin-hello/) is the template's output moved into the workspace (path deps).
Its greeting echoes a manifest `<meta-data>` and an Info.plist key, so one run proves each key. Results:

| Target | Check | Result |
|---|---|---|
| Android (emulator API 35, 2026-12-02) | `cargo parallax run android`, logcat `plugin-hello:` | "Hello from Java on Android 15, from the manifest"; `VIBRATE` granted (`dumpsys package`) |
| Android, release | `run android --release` (throwaway key): R8 keeps the class | the same line |
| iOS simulator (iOS 26.5, pixl-mac) | `link_ios`'s exact commands on the template's Swift, linked into a bare Rust binary with `cargo rustc`, run with `simctl spawn` | "Hello from Swift on iOS 26.5" (no bundle, so no Info.plist key). Owed: a full `run ios` of the example |

---
*Last updated: 2026-12-09 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
