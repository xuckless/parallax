# Inlay specs: one file per kind, generated code

A kind is one TOML file in its plugin's `inlays/` directory. `cargo parallax inlays` ([cli-inlays.md](cli-inlays.md))
writes the generated ends, which are checked in. The engine: [inlay.md](inlay.md).

```toml
kind = "switch"                  # unique in an app; names everything below
doc = "An on/off switch."
new = ["on"]                     # props the Rust constructor takes, in order
input = "os"                     # "os": touches inside the shape are the view's; "app": all pointer input is the app's, everywhere
claims = ["horizontal"]          # drag axes the view keeps from scroll views around it, at its edge too (a map both); without
                                 # them it has what its content can still follow (a web page, a PDF)
layer = "under"                  # or "over"
intrinsic = true                 # the OS view sizes it
pool = 12                        # views made ahead; or `asleep = 8`: kept with their state, at most 8
first_frame = false              # the view emits `drawn` before its poster goes
apple = true                     # a Swift class SwitchInlay exists; "swiftui": it extends SwiftUIInlay
android = true                   # a Kotlin class SwitchInlay exists
rust = []                        # "windows", "linux", "web": crate::<target>::switch is its factory
[props]
on = { bool = false }            # type = default
tint = { option = "color" }      # default None
size = { enum = "Size", default = "regular" }
items = { array = "Item" }       # default empty
player = { object = "player" }   # a handle; no default, so it must be in `new`
camera = { record = "MapCamera" }                # default: every field's zero value
insets = { insets = [0.0, 0.0, 0.0, 0.0] }       # top, right, bottom, left; a point is [x, y]
[enums]
Size = ["regular", "small"]
[records.Item]
title = "str"
icon = { option = "Icon" }
[events]
changed = { value = "bool", echoes = "on" }   # `value` is optional
[commands]
flash = {}
seek = { value = "f64" }
```

`object = true` in place of the view keys (`input`, `layer`, `intrinsic`, `pool`, …) makes the kind an object: no view.
A file `_shared.toml` holds `[enums]` and `[records]` several kinds use. Scalars: `bool`, `i32`, `f64`, `str`, `color`
(`"#rrggbb"` or `"#rrggbbaa"`), `point`, `insets`; an enum's or record's name; `option` and `array` of any of them (not an
option of an option). At most 64 props.

Comment lines right above a key or a `[records.Item]` header become its docs in all three languages. Kinds, props,
fields, variants, events and commands are `snake_case` words a letter starts (`ean13`, not `3d`); enums and records are
`CamelCase`, one namespace per plugin. A name the generated code or a runtime class already uses is refused.

## What is generated

| File | Holds |
|---|---|
| `src/generated.rs` | per kind: props struct `Switch` (public fields, `new`, one builder method per prop), `SwitchEvent::Changed(bool)`, `SwitchCommand`, `impl Kind`, and the trait `SwitchInlayExt` on `Inlay<Switch>` with `on_changed(…)`, whose handler takes a `Copy` value itself and any other by reference. `impl Kind::fallback` calls `crate::fallback::switch(&props, emit, window, cx)`. An object's is empty, and it has no such trait: `Object::on_event` |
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
[plugins/inlay](../plugins/inlay)):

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
| `point`, `insets` | `Point<f64>`, `Edges<f64>` | `CGPoint`, `PlatformInsets` | `Point`, `Insets` (the runtime's) |
| `option`, `array` | `Option`, `Vec` | `T?`, `[T]` | `T?`, `List<T>` |
| `object` | `Object<Player>` | `PlayerInlay?` | `PlayerInlay?` |

The table itself, with each type's reader, writer and literal: [types.rs](../crates/inlay-gen/src/types.rs).

The Android package is `[package.metadata.parallax.inlays] android_package` in the plugin's Cargo.toml.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
