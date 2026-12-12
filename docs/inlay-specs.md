# Inlay specs: one file per kind, generated code

A kind is one TOML file in its plugin's `inlays/` directory. `cargo parallax inlays` (library:
[crates/inlay-gen](../crates/inlay-gen/src/lib.rs)) writes the generated ends, which are checked in. The engine:
[inlay.md](inlay.md).

```toml
kind = "switch"                  # unique in an app; names everything below
doc = "An on/off switch."
new = ["on"]                     # props the Rust constructor takes, in order
input = "os"                     # "os": touches inside the shape are the view's; "app": they are the app's
claims = ["horizontal"]          # drag axes the view keeps from scroll views around it
layer = "under"                  # or "over"
intrinsic = true                 # the OS view sizes it
pool = 12                        # views made ahead; or `asleep = 8`: kept with their state, at most 8
first_frame = false              # the view emits `drawn` before its poster goes
apple = true                     # a Swift class SwitchInlay exists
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
A file `_shared.toml` holds `[enums]` and `[records]` several kinds use. Scalars: `bool`, `i32`, `f64`, `str`, `color`,
`point`, `insets`; an enum's or record's name; `option` and `array` of any of them. At most 64 props.

## What is generated

| File | Holds |
|---|---|
| `src/generated.rs` | per kind: props struct `Switch` (`new`, one builder method per prop), `SwitchEvent`, `SwitchCommand`, `impl Kind`, and the trait `SwitchInlayExt` on `Inlay<Switch>` with `on_changed(…)`. `impl Kind::fallback` calls `crate::fallback::switch(&props, emit, window, cx)`. An object's is empty |
| `apple/Generated.swift` | props structs, enums, records, `open class SwitchInlayBase: InlayView`, and `@objc(PLXMake_switch) final class` whose `make()` returns your `SwitchInlay()` |
| `android/kotlin/<package>/Generated.kt` | the same: `abstract class SwitchInlayBase(context: Context) : InlayView(context)`; your `class SwitchInlay(context: Context)` |

The base class decodes a props op, stores `props`, calls `setOn(…)` for each set bit in spec order, then `done()`. The
first op after creation has every bit set. Commands call `flash()`, `seek(value)`. Events are `emitChanged(value)`.
You override what you need; setters default to nothing.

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
| `SwiftUIInlay` / `ComposeInlay` | `InlayView` hosts whose subclass gives a SwiftUI `body` / a `@Composable Content()`, re-run when props change |
| `Reader`, `Writer` | [value.rs](../plugins/inlay/src/value.rs)'s wire types |

The Android package is `[package.metadata.parallax.inlays] android_package` in the plugin's Cargo.toml.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
