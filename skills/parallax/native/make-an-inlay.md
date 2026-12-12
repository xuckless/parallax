# Make your own inlay

Up: [SKILL.md](../SKILL.md) · See also: [inlays](inlays.md), [guide page](../../../guide/make-an-inlay.md), [spec format](../../../docs/inlay-specs.md), [what it generates](../../../docs/inlay-generated.md)

An app crate can hold it; no plugin crate needed. Keep this structure ([worked example](../../../examples/inlay-wheel/),
[page](../../../guide/make-an-inlay.md)):

| # | File | What |
|---|---|---|
| 1 | `inlays/<kind>.toml` | you write: `kind`, `constructor_props`, `[props]` in, `[events]` out, `drags_kept_by_view` (axes), `sized_by_native_view`, `parallax_fallback = true`, `apple = "swiftui"` or `true`, `android = true` |
| 2 | `src/generated.rs`, `apple/Generated.swift`, `android/kotlin/<pkg>/Generated.kt` | `cargo parallax inlays` writes them; commit, never edit |
| 3 | `apple/<Kind>.swift` | you write: `final class WheelInlay: WheelInlayBase`, SwiftUI `body` or `view` plus `set<Prop>`; call `send<Event>Event` |
| 3 | `android/kotlin/<pkg>/<Kind>Inlay.kt` | you write: `class WheelInlay(context: Context) : WheelInlayBase(context)`, `override val view`, `set<Prop>`, `send<Event>Event` |
| 4 | `src/fallback.rs` | you write: `pub(crate) fn wheel(props, accessibility_label, send_event, window, cx) -> Option<AnyElement>`, a Parallax widget for everywhere else |
| 5 | `src/lib.rs` | `mod fallback; mod generated;`, then `Inlay::new("id", Wheel::new(..)).on_selected_index_changed(..)` |

Cargo.toml: `[package.metadata.parallax.apple] sources = "apple"`, `[package.metadata.parallax.android] kotlin =
"android/kotlin"`, `[package.metadata.parallax.inlays] android_package = "com.example.wheel"`. Run with `cargo parallax
run ios`: plain `cargo run` builds no Swift and shows the fallback. Never block or call GPUI from an OS callback; send an event.
