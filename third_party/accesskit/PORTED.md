# Code ported from AccessKit

AccessKit (https://github.com/AccessKit/accesskit) is MIT OR Apache-2.0 (Parallax takes it as MIT: `LICENSE-MIT` here,
shipped as `LICENSE-ACCESSKIT`). Its adapters derive parts from Chromium and the Flutter engine under
`LICENSE.chromium` (here, shipped as `LICENSE-ACCESSKIT-CHROMIUM`). Every file that ports or adapts AccessKit code gets
one row, with what it left out (AGENTS.md porting rules 3, 4 and 10 apply as for Flutter).

Pinned line: the 0.24 line GPUI pins (`accesskit` 0.24, `accesskit_consumer` 0.38); per crate, `accesskit_android`
0.7.5 (tag `accesskit_android-v0.7.5`, `c88605b96d04431f9c3c792464a0f2f253480e94`). Fixes from the 0.25 line are ported
from `main` @ `0977e030f2c162d52ec844335a5ea454b2cb4326` as one commit each, named after their AccessKit PR; the
"Fixes" column lists them.

Sync rule: at each upstream sync, diff each source path between its row's commit and AccessKit's newest release and
port the fixes that apply. When GPUI moves to a newer AccessKit line, re-port from that line's tag.

| AccessKit path | Commit | Parallax path | Kind (port / oracle) | Fixes from `main` | Dropped parts |
|---|---|---|---|---|---|
| `platforms/android/src/adapter.rs` | `accesskit_android-v0.7.5` | `crates/android/src/a11y/adapter.rs` | port | #795 (live regions); #806 (integer range type); #807 (sliders); #798 (no empty events) | `InjectingAdapter` docs link. Changed: JNI failures return `Error`; a node that vanished between lookups returns `None` (the same change as #799); crate-private; Added: the `native_view` argument (`NativeViewOf`), Parallax's seam for native views (docs/android-a11y.md) |
| `platforms/android/src/node.rs` | `accesskit_android-v0.7.5` | `crates/android/src/a11y/node.rs` | port | #841 (password masking, ported from `accesskit_consumer` node.rs/text.rs onto `text`: chars counted, not text-run characters; a masked text-range password exposes no selection); #795 (live regions); #806 (integer range type); #807 (sliders) | Changed: JNI failures return `Error`; `is_checked` matches `toggled()` without unwrapping; Added: the `native_view` argument (`NativeViewOf`), Parallax's seam for native views (docs/android-a11y.md) |
| `platforms/android/src/event.rs` | `accesskit_android-v0.7.5` | `crates/android/src/a11y/event.rs` | port | #813 (empty field); #806 (integer range type); #807 (sliders); #800 (detached host); #803 (accessibility off) | Changed: JNI failures return `Error`; `send_text_changed`'s index arithmetic is the pure `text_change` (host-tested); `QueuedEvent` derives `Debug`, `PartialEq` |
| `platforms/android/src/action.rs` | `accesskit_android-v0.7.5` | `crates/android/src/a11y/action.rs` | port | #807 (sliders) | Changed: `from_java` returns `Result` (JNI failures) |
| `platforms/android/src/util.rs` | `accesskit_android-v0.7.5` | `crates/android/src/a11y/util.rs` | port | #806 (integer range type); #807 (sliders); #803 (accessibility off; the manager is looked up per raise, not kept in a `OnceLock` global) | Changed: the bundle and package helpers return `Result` |
| `platforms/android/src/filters.rs` | `accesskit_android-v0.7.5` | `crates/android/src/a11y/mod.rs` | port | | the file (one re-export, now a line in `mod.rs`) |
| `platforms/android/src/lib.rs` | `accesskit_android-v0.7.5` | `crates/android/src/a11y/mod.rs` | port | | the `jni` re-export, `InjectingAdapter` |
| `platforms/android/src/inject.rs`, `java/dev/accesskit/android/Delegate.java` | `accesskit_android-v0.7.5` | — | not ported | | all: `InjectingAdapter` posts to the UI thread from any thread through a dex-loaded `Delegate`; GPUI already runs on the main thread, and `ParallaxSurfaceView` answers the provider itself (docs/android-a11y.md) |
