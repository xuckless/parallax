# What an inlay's spec generates

From [inlay-specs.md](inlay-specs.md)'s `switch`, by `cargo parallax inlays` ([cli-inlays.md](cli-inlays.md)). Everything
public is `#[non_exhaustive]` in Rust.

| File | Holds |
|---|---|
| `src/generated.rs`, for apps | The props struct `Switch` (`new`, one method per prop), `SwitchEvent::Changed(bool)`, `SwitchCommand`, and `SwitchInlayExt` with `on_changed(…)` on `Inlay<Switch>`. Each record an app makes: `new` with the fields without a default, a method per other field, and `From<&str>` if `new` takes one string |
| `src/generated.rs`, for the kind's Rust (`rust = […]`) | `SwitchProps::take(mask, reader)`, with a constant per prop's bit (`SwitchProps::ON`); `SwitchCommand::take(index, reader)`; `SwitchEvent::say(&emitter)`. No number of the spec's order is ever written by hand |
| `apple/Generated.swift` | `SwitchProps`, enums, records, `open class SwitchInlayBase: InlayView`, and `@objc(PLXMake_switch) final class` whose `make()` returns your `SwitchInlay()` |
| `android/kotlin/<package>/Generated.kt` | the same: `abstract class SwitchInlayBase(context: Context) : InlayView(context)`; your `class SwitchInlay(context: Context)`. Variants are `Size.Regular` |

The base class decodes a props op, stores `props`, calls `setOn(…)` for each set bit in spec order, then `done()`. The
first op after creation has every bit set. Commands call `flash()`, `seek(value)`. Events are `emitChanged(value)`, from
any thread; one that `echoes` a prop also sets it in `props`, as the engine does on its side, so it goes out on the main
thread. A handle prop arrives as the object itself, `PlayerInlay?`. You override what you need; setters default to
nothing.

```swift
final class SwitchInlay: SwitchInlayBase {                // import parallax_inlay
  let control = UISwitch()
  override var view: PlatformView { control }
  override func setOn(_ on: Bool) { control.setOn(on, animated: true) }
  override func measure(_ limit: Constraint) -> CGSize { control.intrinsicContentSize }
}
```

The runtime base classes, one shape on both sides (`apple/Runtime.swift`, `android/kotlin/…/Runtime.kt` in
[plugins/inlay](../plugins/inlay); Rust's is [`RustInlay`](../plugins/inlay/src/host.rs)):

| Member | |
|---|---|
| `InlayObject` | `apply(mask, reader)` and `command(index, reader)` (generated overrides), `emit(index, writer)`, `sight(Sight)`, `renew()` (from the pool to another inlay), `disconnect()` (release every listener), `peer(id)` (a handle's object) |
| `InlayView: InlayObject` | `view`, `measure(Constraint)` (`nil`/`null` is unbounded), `drawn()`, `resized(size)`, `broke(why)` |
| `SwiftUIInlay` | the `InlayView` that `apple = "swiftui"` kinds extend: they give a SwiftUI `body`, re-run when props change |
| `ComposeInlay` | a view, not a base class: `override val view = ComposeInlay(this) { … }`, re-run when props change |
| `Reader`, `Writer` | [value.rs](../plugins/inlay/src/value.rs)'s wire types, a method each |

| Spec | Rust | Swift | Kotlin |
|---|---|---|---|
| `bool`, `i32`, `f64` | the same | `Bool`, `Int`, `Double` | `Boolean`, `Int`, `Double` |
| `str` | `SharedString` | `String` | `String` |
| `color` | `Hsla` | `PlatformColor` | `Int`, ARGB |
| `insets` | `Edges<f64>` | `PlatformInsets` | `Insets` (the runtime's) |
| `Icon` | `parallax_inlay::Icon` | `Icon`, whose `image` is the symbol | `Icon`, whose `path` `inlayIcon` draws |
| `option`, `array` | `Option`, `Vec` | `T?`, `[T]` | `T?`, `List<T>` |
| `object` | `Object<Player>` | `PlayerInlay?` | `PlayerInlay?` |

The table itself, with each type's reader, writer and literal: [types.rs](../crates/inlay-gen/src/types.rs).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
