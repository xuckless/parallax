# Inlay specs: one file per kind

A kind is one TOML file in its plugin's `inlays/` directory. `cargo parallax inlays` ([cli-inlays.md](cli-inlays.md))
writes the generated ends, which are checked in: [inlay-generated.md](inlay-generated.md). The engine: [inlay.md](inlay.md).

```toml
kind = "switch"                  # unique in an app; names everything below
doc = "An on/off switch."
new = ["on"]                     # props the Rust constructor takes, in order
input = "os"                     # "os": touches inside the shape are the view's; "app": all pointer input is the app's, everywhere
claims = ["horizontal"]          # drag axes the view keeps from scroll views around it
layer = "under"                  # or "over"
intrinsic = true                 # the OS view sizes it
pool = 12                        # views made ahead; or `asleep = 8`: kept with their state, at most 8
first_frame = false              # the view emits `drawn` before its poster goes
fallback = true                  # crate::fallback::switch draws it where the target has no view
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
insets = { insets = [0.0, 0.0, 0.0, 0.0] }       # top, right, bottom, left
[enums]
Size = ["regular", "small"]
[records.Item]
title = "str"                    # no default: `Item::new(title)` takes it
enabled = { bool = true }        # a default, as a prop's: a method sets it
icon = { option = "Icon" }
tags = { array = "str", default = [] }
[events]
changed = { value = "bool", echoes = "on" }   # `value` is optional
[commands]
flash = {}
seek = { value = "f64" }
```

`object = true` in place of the view keys (`input`, `layer`, `intrinsic`, `pool`, …) makes the kind an object: no view.
A file `_shared.toml` holds `[enums]` and `[records]` several kinds use. Scalars: `bool`, `i32`, `f64`, `str`, `color`
(`"#rrggbb"` or `"#rrggbbaa"`), `insets`, `Icon` (parallax-inlay's own); an enum's or record's name; `option` and `array`
of any of them (not an option of an option). At most 64 props.

Give a record's field a default unless every app has to say it, and the one an app would expect: an item starts
enabled. A field added later needs one, or `new` changes ([api-stability.md](api-stability.md)).

Comment lines right above a key or a `[records.Item]` header become its docs in all three languages. Kinds, props,
fields, variants, events and commands are `snake_case` words a letter starts (`ean13`, not `3d`); enums and records are
`CamelCase`, one namespace per plugin. A name the generated code or a runtime class already uses is refused.

The Android package is `[package.metadata.parallax.inlays] android_package` in the plugin's Cargo.toml.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
