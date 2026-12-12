# Inlay specs: one file per kind

A kind is one TOML file in its plugin's `inlays/` directory. `cargo parallax inlays` ([cli-inlays.md](cli-inlays.md))
writes the generated ends, which are checked in: [inlay-generated.md](inlay-generated.md). The engine:
[inlay.md](inlay.md).

```toml
kind = "switch"                  # unique in an app; names everything below
doc = "An on/off switch."
constructor_props = ["is_on"]    # props the Rust constructor takes, in order
input = "os"                     # "os": touches inside the shape are the view's; "app": all pointer input is the app's, everywhere
claims = ["horizontal"]          # drag axes the view keeps from scroll views around it
layer = "under"                  # or "over"
sized_by_native_view = true
pooled_views_made_ahead = 12     # or `max_live_views = 8`: kept with their state, at most 8
reports_first_frame = false      # the view calls `firstFrameDrawn` before its placeholder goes
parallax_fallback = true         # crate::fallback::switch draws it where the target has no view
apple = true                     # a Swift class SwitchInlay exists; "swiftui": it extends SwiftUIInlayView
android = true                   # a Kotlin class SwitchInlay exists
rust_targets = []                # "windows", "linux", "web": crate::<target>::switch is its constructor
[props]
is_on = { bool = false }         # type = default
tint_color = { option = "color" } # default None
size = { enum = "Size", default = "regular" }
items = { array = "Item" }       # default empty
player = { native_object = "video_player" }      # a handle; no default, so it must be in `constructor_props`
camera = { record = "MapCamera" }                # default: every field's zero value
insets = { insets = [0.0, 0.0, 0.0, 0.0] }       # top, right, bottom, left
[enums]
Size = ["regular", "small"]
[records.Item]
title = "str"                    # no default: `Item::new(title)` takes it
enabled = { bool = true }        # a default, as a prop's: a method sets it
icon = { option = "InlayIcon" }
tags = { array = "str", default = [] }
[events]
toggled = { value = "bool", updates_prop = "is_on" }   # `value` is optional
[commands]
flash = {}
seek_to_seconds = { value = "f64" }
```

`native_object = true` in place of the view keys (`input`, `layer`, `sized_by_native_view`, …) makes the kind an object:
no view. A file `_shared.toml` holds `[enums]` and `[records]` several kinds use. Scalars: `bool`, `i32`, `f64`, `str`,
`color` (`"#rrggbb"` or `"#rrggbbaa"`), `insets`, `InlayIcon` (parallax-inlay's own); an enum's or record's name;
`option` and `array` of any of them (not an option of an option). At most 64 props.

Give a record's field a default unless every app has to say it, and the one an app would expect: an item starts
enabled. A field added later needs one, or `new` changes ([api-stability.md](api-stability.md)).

A name says exactly what it is or does, even if it gets long: an app reads it as a method (`.max_value(10.)`,
`.on_page_index_changed(…)`), far from the spec.

Comment lines right above a key or a `[records.Item]` header become its docs in all three languages. Kinds, props,
fields, variants, events and commands are `snake_case` words a letter starts (`ean13`, not `3d`); enums and records are
`CamelCase`, one namespace per plugin. A name the generated code or a runtime class already uses is refused.

The Android package is `[package.metadata.parallax.inlays] android_package` in the plugin's Cargo.toml.

--- *Last updated: 2026-12-11 · Audited for Parallax 0.8.x* *If you notice any outdated details or inconsistencies,
please [raise an issue](https://github.com/xuckless/parallax/issues).*
