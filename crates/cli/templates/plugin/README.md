# {{name}}

A [Parallax](https://github.com/xuckless/parallax) plugin: `{{crate}}::greeting(window)` answers from Java on
Android, Swift on iOS and Rust on the desktop and the web.

## Compatibility

| {{name}} | parallax | Rust |
|---|---|---|
| 0.1.x | {{line}}.x | {{toolchain}} |

Add a row for every release. A plugin depends on the `parallax` facade only: one line pins GPUI and every Parallax
crate, so cargo refuses to mix a plugin built for one line with an app on another (Parallax's docs/compatibility.md).

## Layout

| Path | What it is |
|---|---|
| `src/` | The Rust API; `android.rs` calls the Java over JNI, `ios.rs` the Swift through a C symbol |
| `android/java/` | Java compiled into the app; `android/application.xml` goes inside its `<application>`; `android/proguard-rules.pro` keeps the Java Rust calls |
| `ios/` | Swift (and Objective-C `.m`) compiled and linked into the app's binary |
| `Cargo.toml` `[package.metadata.parallax]` | Declares all of the above, plus permissions, frameworks and Info.plist keys, to `cargo parallax` |
| `example/` | An app using the plugin: `cd example && cargo parallax run android` (or `ios`, `web`, none for this desktop) |
| `.github/workflows/ci.yml` | Tests, lints and builds on every target against the facade, checks the facade-only rule, runs semver checks |

The keys are in Parallax's docs/plugins.md. Native code is compiled only by `cargo parallax`; a plain `cargo build`
of an app that uses the plugin builds the Rust side alone.

## Licence

MIT OR Apache-2.0, at your option: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
