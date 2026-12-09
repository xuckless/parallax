# Platforms

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

One tool, `cargo parallax <verb> <target>`, builds the app crate in the current directory from its `parallax.toml`.

| Target | Run | Build | Needs | Minimum |
|---|---|---|---|---|
| This desktop | `cargo parallax run` | `cargo parallax build` | Rust | |
| Android | `cargo parallax run android` | `cargo parallax build android [--apk\|--aab]` | NDK, Android SDK, `adb` | API 28 (Android 9) |
| iOS | `cargo parallax run ios` | `cargo parallax build ios` | macOS with Xcode | iOS 17 |
| Web | `cargo parallax run web --open` | `cargo parallax build web` | wasm32 target | WebGPU or WebGL2 browser |
| macOS | `cargo parallax run macos` | `cargo parallax build macos` | macOS | macOS 12 |
| Windows | `cargo parallax run windows` | `cargo parallax build windows` | Windows | Windows 10 |
| Linux | `cargo parallax run linux` | `cargo parallax build linux` | Linux | Wayland or X11 |

Add `--release` to any of them. App arguments go after `--`.

| Command | Does |
|---|---|
| `cargo parallax new --plugin <name>` | a plugin crate with Java, Swift, an example app and CI |
| `cargo parallax run ios --simulator <name>` | a simulator; `--device` runs on a phone |
| `cargo parallax build macos --notarize <profile>` | notarize and staple a Developer ID app |

## Same app, platform feel

Every entry point applies the platform's touch and scroll feel (Flutter's per-platform values) before your code.
`parallax::platform::behaviour::current_behaviour()` is this target's row. Override gesture values with
`parallax::set_gesture_tuning(cx, …)`. Touch acts as a mouse by default; `.on_touch` on an element opts out.

## The web needs fonts

A browser gives GPUI no system fonts: embed every font you draw with and add it with `cx.text_system().add_fonts`.

Setup per target: [Android](../docs/getting-started-android.md), [iOS](../docs/getting-started-ios.md),
[Web](../docs/getting-started-web.md), [macOS](../docs/getting-started-macos.md),
[Windows](../docs/getting-started-windows.md), [Linux](../docs/getting-started-linux.md).
Tool: [docs.rs/cargo-parallax](https://docs.rs/cargo-parallax). Platform tables: [docs.rs/parallax-platform](https://docs.rs/parallax-platform). All flags: [docs/cli.md](../docs/cli.md). Lines and OS floors: [docs/compatibility.md](../docs/compatibility.md).

Next: [Accessibility](accessibility.md). Up: [Install](install.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.7.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
