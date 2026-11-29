# Code ported from AccessKit

AccessKit (https://github.com/AccessKit/accesskit) is `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE` here); its
iOS and Android adapters also carry code derived from Chromium and Flutter under the Chromium BSD licence
(`LICENSE.chromium` here). Every file that ports AccessKit code gets one row, with what it left out (AGENTS.md porting
rules 3, 4, 10 and 11 apply as for Flutter).

Pinned line: AccessKit 0.24 (`accesskit` 0.24.1, `accesskit_consumer` 0.38.0), the line upstream GPUI pins. Fixes that
only shipped on the 0.25 line are ported from AccessKit's `main` @ `0977e030`, each as its own named commit
("Port AccessKit #NNN: …") and listed in its row. Per adapter crate: `accesskit_android` 0.7.5 (tag
`accesskit_android-v0.7.5`, `c88605b96d04431f9c3c792464a0f2f253480e94`), `accesskit_ios` 0.1.2 (tag
`accesskit_ios-v0.1.2`), `accesskit_macos` 0.26.3 and `accesskit_windows` 0.34.0 (forked pristine, both at
`c88605b`, docs/accesskit-fork-crates.md); `main` is `0977e030f2c162d52ec844335a5ea454b2cb4326`.

Shipped licence files: each crate links to these copies (one copy each): parallax-android ships `LICENSE-MIT` as
`LICENSE-ACCESSKIT` (it takes AccessKit as MIT) and `LICENSE.chromium` as `LICENSE-ACCESSKIT-CHROMIUM`; parallax-ios
keeps the `MIT OR Apache-2.0` term.

Sync rule: when upstream GPUI moves to a newer AccessKit, or AccessKit's `main` gains fixes to a ported file, diff each
source path from its row's tag or commit and port the fixes.

| AccessKit path | Tag / commit | Parallax path | Kind (port / oracle) | Fixes from `main` | Dropped parts |
|---|---|---|---|---|---|
| `platforms/winit/src/platform_impl/unix.rs` (`Adapter::process_event`) | `accesskit_winit-v0.34.2` | `parallax-gpui-linux` `src/linux/{wayland,x11}/window.rs`, `parallax-gpui` `src/window.rs` (patch 0079) | port | — | everything but the root window bounds on move and resize (winit events → `Window::bounds_changed`); focus already reached the adapter upstream. Changed: X11 passes the X window as the inner rect too (GPUI lays nodes out from it, client decorations included) |
| `consumer/src/node.rs` (`PASSWORD_MASKING_CHARACTER`, `write_password_value`, `has_distinct_items`; tests `masked_password_value_is_exposed_as_is`, `unmasked_password_value_is_masked`, `text_input_value_is_not_masked`), `consumer/src/text.rs` (`text_runs_need_masking`; test `unmasked_password_text_is_masked`) | `accesskit_consumer-v0.39.2` | `parallax-gpui` `src/window/a11y/password.rs` (patch 0081) | port | #841 (password text masked) | everything but the masking rule, applied to nodes as GPUI adds them instead of when the consumer reads them: a text run is judged on its own characters (AccessKit: all the field's runs), a masked run's character lengths are rewritten and its word starts dropped (AccessKit maps offsets and ignores word starts) |
| `platforms/android/src/adapter.rs` | `accesskit_android-v0.7.5` | `crates/android/src/a11y/adapter.rs` | port | #795 (live regions); #806 (integer range type); #807 (sliders); #798 (no empty events) | `InjectingAdapter` docs link. Changed: JNI failures return `Error`; a node that vanished between lookups returns `None` (the same change as #799); crate-private; Added: the `native_view` argument (`NativeViewOf`), Parallax's seam for native views (docs/android-a11y.md) |
| `platforms/android/src/node.rs` | `accesskit_android-v0.7.5` | `crates/android/src/a11y/node.rs` | port | #841 (password masking, ported from `accesskit_consumer` node.rs/text.rs onto `text`: chars counted, not text-run characters; a masked text-range password exposes no selection); #795 (live regions); #806 (integer range type); #807 (sliders) | Changed: JNI failures return `Error`; `is_checked` matches `toggled()` without unwrapping; Added: the `native_view` argument (`NativeViewOf`), Parallax's seam for native views (docs/android-a11y.md) |
| `platforms/android/src/event.rs` | `accesskit_android-v0.7.5` | `crates/android/src/a11y/event.rs` | port | #813 (empty field); #806 (integer range type); #807 (sliders); #800 (detached host); #803 (accessibility off) | Changed: JNI failures return `Error`; `send_text_changed`'s index arithmetic is the pure `text_change` (host-tested); `QueuedEvent` derives `Debug`, `PartialEq` |
| `platforms/android/src/action.rs` | `accesskit_android-v0.7.5` | `crates/android/src/a11y/action.rs` | port | #807 (sliders) | Changed: `from_java` returns `Result` (JNI failures) |
| `platforms/android/src/util.rs` | `accesskit_android-v0.7.5` | `crates/android/src/a11y/util.rs` | port | #806 (integer range type); #807 (sliders); #803 (accessibility off; the manager is looked up per raise, not kept in a `OnceLock` global) | Changed: the bundle and package helpers return `Result` |
| `platforms/android/src/filters.rs` | `accesskit_android-v0.7.5` | `crates/android/src/a11y/mod.rs` | port | | the file (one re-export, now a line in `mod.rs`) |
| `platforms/android/src/lib.rs` | `accesskit_android-v0.7.5` | `crates/android/src/a11y/mod.rs` | port | | the `jni` re-export, `InjectingAdapter` |
| `platforms/android/src/inject.rs`, `java/dev/accesskit/android/Delegate.java` | `accesskit_android-v0.7.5` | — | not ported | | all: `InjectingAdapter` posts to the UI thread from any thread through a dex-loaded `Delegate`; GPUI already runs on the main thread, and `ParallaxSurfaceView` answers the provider itself (docs/android-a11y.md) |
| `platforms/ios/src/lib.rs` | `accesskit_ios-v0.1.2` | `crates/ios/src/lib.rs` | port | — | nothing. Added: the crate's `Error` enum (AccessKit panics where Parallax returns it) |
| `platforms/ios/src/adapter.rs` | `accesskit_ios-v0.1.2` | `crates/ios/src/adapter.rs` | port | #862 `432d066` (hit test returns accessibility elements only) | nothing. Changed: `Adapter::new` returns `Result` (null view, off the main thread) |
| `platforms/ios/src/context.rs` | `accesskit_ios-v0.1.2` | `crates/ios/src/context.rs` | port | — | nothing |
| `platforms/ios/src/event.rs` | `accesskit_ios-v0.1.2` | `crates/ios/src/event.rs` | port | #782 `e6ae72f` (live-region text follows the label rule) | the dlsym lookups of the announcement priority constants (#729, iOS 15 and 16): Parallax's minimum is iOS 17, so the attributed announcement is always sent |
| `platforms/ios/src/filters.rs` | `accesskit_ios-v0.1.2` | `crates/ios/src/filters.rs` | port | #862 `432d066` (`element_at_point`, its 3 tests); #873 `15e7bbc` (a focusable container exposes its actionable children; its 5 tests) | nothing |
| `platforms/ios/src/node.rs` | `accesskit_ios-v0.1.2` | `crates/ios/src/node.rs` | port | #782 `e6ae72f` (label from value, no value then; its tests); #815 `466e24e` (VoiceOver cursor moves do not send `Focus`; lose-focus clears it); #873 `15e7bbc` (`NON_SCROLL_ACTIONS` table, focus checked apart) | the toggle-button trait's dlsym lookup (#729; iOS 17 has it); #776's `html_id` as `accessibilityIdentifier` and its 4 `identifier_*` tests (0.25-only API: `author_id` stays the identifier, as in 0.1.2). Changed: class name `ParallaxAccessKitNode` (coexists with AccessKit's own) |
| `platforms/ios/src/subclass.rs` | `accesskit_ios-v0.1.2` | `crates/ios/src/subclass.rs` | port | #839 `9671c2d` (a view left subclassed under key-value observing keeps working; an observed view is refused) | nothing. Changed: `new` / `for_window` return `Result` (AccessKit panics); the associated object's class is named `ParallaxAccessKitSubclassAssociatedObject` and the dynamic subclass `ParallaxAccessKitSubclassOf<class>` (both coexist with AccessKit's own) |
| `platforms/ios/src/util.rs` | `accesskit_ios-v0.1.2` | `crates/ios/src/util.rs` | port | — | `UIAccessibilityExpandedStatus` (objc2-ui-kit 0.3 has it, as its TODO said); the dlsym helpers (#729) |
| `adapters/ios/tests/integration/harness.rs`, `main.rs`, `util.rs` | `0977e030` (#839) | `crates/ios/tests/integration/` | oracle (test port) | #839 | nothing. `main.rs` is empty off iOS |
| `adapters/ios/tests/integration/subclassing_adapter.rs` | `0977e030` (#839) | `crates/ios/tests/integration/subclassing_adapter.rs` | oracle (test port) | #839 | nothing (9 of 9 cases). Changed: `a_view_observed_before_the_adapter_is_rejected` checks for `Error::ObservedView`, not a panic; class names carry the `Parallax` prefix |

Every iOS row is moved from objc2 0.5 to 0.6 (what `gpui_ios` uses): `declare_class!` → `define_class!`,
`#[method(..)]` → `#[unsafe(method(..))]`, `msg_send_id!` → `msg_send!`, `WeakId` → `Weak` (aliased `WeakId`),
`mtm.alloc()` → `Self::alloc(mtm)`, `NSArray::from_vec` → `from_retained_slice`, CoreGraphics types from
`objc2-core-foundation`, `ClassBuilder` from `objc2::runtime` with a `CStr` name.
| `platforms/macos/` (the whole crate, crates.io `accesskit_macos` 0.26.3) | `accesskit_macos-v0.26.3` (`c88605b96d04431f9c3c792464a0f2f253480e94`) | `parallax-accesskit-macos`: `third_party/accesskit/upstream/accesskit_macos/` + `third_party/accesskit/patches/` 0001, 0008, 0009 (docs/accesskit-fork-crates.md) | fork (pristine + patches) | #782 `e6ae72f` (live updates for non-label nodes, patch 0009; its iOS half is parallax-ios's) | nothing. Added: OS gating (0001), native views at their placeholders (0008, new file `native_views.rs`) |
| `platforms/windows/` (the whole crate, crates.io `accesskit_windows` 0.34.0) | `accesskit_windows-v0.34.0` (`c88605b96d04431f9c3c792464a0f2f253480e94`) | `parallax-accesskit-windows`: `third_party/accesskit/upstream/accesskit_windows/` + `third_party/accesskit/patches/` 0001-0007 | fork (pristine + patches) | — (main has none of the fixes) | nothing. Added: OS gating (0001), native views' UIA providers (0002, new file `native_views.rs`), HeadingLevel (0003, Chromium's mapping), set size for sets and items only (0004), spin button Invoke (0005), ARIA range defaults (0006), their test (0007, new file `tests/parallax.rs`) |
