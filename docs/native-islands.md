# Native islands: Parallax inside an app someone else wrote

A SwiftUI, UIKit, Compose or Views app shows parts of a Parallax app as ordinary views in its own pages. Each part is
an *island*: a GPUI window of its own, all of them in one GPUI app. [Web islands](web-islands.md) are the same idea on
an HTML page. iOS and Android; [macOS not yet](native-islands-macos.md).

| | iOS 17 | Android 9 (API 28) |
|---|---|---|
| For a page | `ParallaxIsland("feed")` in SwiftUI, `ParallaxIslandView` in UIKit | `ParallaxIsland(name = "feed")` in Compose, `ParallaxView` in Views |
| Built by | `cargo parallax build ios --library`: a Swift package | `cargo parallax build android --library`: a Maven repository with an AAR |
| How it works | [native-islands-ios.md](native-islands-ios.md) | [native-islands-android.md](native-islands-android.md) |

## In the Parallax app

One table, in the app crate's `lib.rs` ([island.rs](../crates/parallax/src/island.rs)); the crate is a `cdylib`:

```rust
parallax::islands!({ "feed" => Feed::new, "counter" => Counter::new });

impl Counter {
    fn new(island: Island, window: &mut Window, cx: &mut Context<Self>) -> Self { … }
}
```

`islands!(launch, { … })` runs `launch` first, once, as any app's does; a theme it sets stays, else the islands wear
the neutral one and follow the OS's light and dark. The same crate can keep its `main` or `android_main!`.

| `Island` | |
|---|---|
| `name()`, `args()` | What the host asked for. `args` is text, JSON by convention, empty for none |
| `emit(name, json)` | Tells the host's `onMessage`, on a later turn of the main thread |
| `on_message(cx, \|this, message, cx\| …)` | Hears the host, from its first message on. One listener per island |

Plugins work inside an island, inlays included: their Swift, Java and Kotlin are in the library.

## In the host app

```swift
ParallaxIsland("counter", args: #"{"from": 3}"#, link: link, onMessage: { name, json in … }) { ProgressView() }
  .frame(height: 160)
```

The trailing view is the poster, shown until the island draws. `link` (a `ParallaxIslandLink` the page keeps) sends:
`link.send("reset")`. `touch`: who a finger on the island moves first, the page (the default) or the island (a map, a
list). Compose takes the same names. Give an island a size, as it has none of its own; new `args` are a new island.

## Life

[life.rs](../crates/parallax/src/life.rs) is the one table, shared with the [inlays](inlay.md); its rows are the
web islands' `STEPS`. The host view reports where it is and what the page shows; Rust decides:

| The island is | It has |
|---|---|
| within 120 px of the visible page | a window: it opens, behind its poster, and the poster goes with its first frame |
| out of sight | its window, at rest: no frames |
| out of sight the longest, with more than 8 windows open | no window, its poster. The Rust view stays, so the window that opens on the way back shows what it showed |
| gone from the page (SwiftUI or Compose dropped it, `close()`) | nothing: the Rust view is dropped too |

A lazy list drops what scrolls far off. Keep what must survive in the page (pass it back in `args`), or use a
plain `VStack` or `Column`.

## Example

[examples/island](../examples/island/): `counter` (arguments, messages both ways) and `settings` (a real OS switch, an
inlay, inside), shown among native rows by two small apps. Build the library there first, then open
[hosts/ios](../examples/island/hosts/ios/) in Xcode or [hosts/android](../examples/island/hosts/android/) in Android
Studio.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
