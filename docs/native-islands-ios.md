# Native islands on iOS

Part of [native-islands.md](native-islands.md).

## Using the library

`cargo parallax build ios [--release] --library` in the app crate writes a Swift package,
`target/parallax/ios-library/<crate>/`: `ParallaxCore.xcframework` (the crate's `cdylib` with the plugins' Swift linked
in, for devices and for simulators on this Mac's CPU) and the Swift views in source, which the host's own compiler
builds. In Xcode: File > Add Package Dependencies > Add Local, then `import ParallaxIslands`. The host app signs it.
Plugins' Info.plist keys are printed, since they go into the host's own file. Source:
[apple_library.rs](../crates/cli/src/apple_library.rs), after Flutter's `build ios-framework`.

## What assumed GPUI owns the app

| Upstream | Embedded ([patch 0189](../patches/0189-ios-embedded-app.patch)) |
|---|---|
| `Platform::run` calls `UIApplicationMain` and never returns | `IosPlatform::embed` first: `run` launches and returns, as `Application::run_embedded` asks |
| The app and scene delegates are GPUI's and tell it the app's phases | `UIApplication`'s notifications do (Flutter's `setUpApplicationLifecycleNotifications:`); the host's delegates are untouched |
| Each window makes a `UIWindow` | The window handle gives a `UIViewController`, which the host adds as a child of the nearest one above the island. UIKit then sizes it and gives it safe area, traits, keyboard and first responder |
| The display link runs while the app is active | It pauses while no hosted window is in sight (`set_hosted_window_sight`) |

An app of GPUI's own takes the same path as before.

## How an island runs

- [ParallaxIsland.swift](../crates/parallax/apple/ParallaxIsland.swift): `ParallaxIsland` is a SwiftUI wrapper over
  `ParallaxIslandView`. One run loop observer looks where the islands are after each turn's layout, so every scroll
  and animation is seen, whichever framework made it, and an idle app does nothing.
- [parallax_islands.h](../crates/parallax/apple/parallax_islands.h) is all that crosses: one function gives four others
  (open, moved, send, close). `islands!` defines it in the app's library; the other side is
  [apple.rs](../crates/parallax/src/island/apple.rs). Main thread only.
- What Rust tells the view (`ParallaxIslandTold`) is acted on in a later turn: some of it comes from inside a GPUI
  update, which UIKit's answer would enter again.
- `touch: .island`: a recognizer that fails only when the touch ends, which the scroll views around it wait for.

## Limits

- The simulator half is for this Mac's CPU only; a host that builds for both needs `ARCHS` set.
- One Parallax library per host app: two would each carry a GPUI and the same Swift names.
- GPUI's window calls that mean a whole window (title, fullscreen, activation) do nothing useful in an island.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
