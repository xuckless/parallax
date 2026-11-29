# Code ported from AccessKit

AccessKit (https://github.com/AccessKit/accesskit) is `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE` here); its
iOS and Android adapters also carry code derived from Chromium and Flutter under the Chromium BSD licence
(`LICENSE.chromium` here). Every file that ports AccessKit code gets one row, with what it left out (AGENTS.md porting
rules 3, 4, 10 and 11 apply as for Flutter).

Pinned line: AccessKit 0.24 (`accesskit` 0.24.1, `accesskit_consumer` 0.38.0), the line upstream GPUI pins. Fixes that
only shipped on the 0.25 line are ported from AccessKit's `main` @ `0977e030`, each as its own named commit
("Port AccessKit #NNN: …") and listed in its row.

Sync rule: when upstream GPUI moves to a newer AccessKit, or AccessKit's `main` gains fixes to a ported file, diff each
source path from its row's tag or commit and port the fixes.

| AccessKit path | Tag / commit | Parallax path | Kind (port / oracle) | Fixes from `main` | Dropped parts |
|---|---|---|---|---|---|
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
