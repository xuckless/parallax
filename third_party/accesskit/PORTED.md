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
| `platforms/winit/src/platform_impl/unix.rs` (`Adapter::process_event`) | `accesskit_winit-v0.34.2` | `parallax-gpui-linux` `src/linux/{wayland,x11}/window.rs`, `parallax-gpui` `src/window.rs` (patch 0079) | port | — | everything but the root window bounds on move and resize (winit events → `Window::bounds_changed`); focus already reached the adapter upstream. Changed: X11 passes the X window as the inner rect too (GPUI lays nodes out from it, client decorations included) |
| `consumer/src/node.rs` (`PASSWORD_MASKING_CHARACTER`, `write_password_value`, `has_distinct_items`; tests `masked_password_value_is_exposed_as_is`, `unmasked_password_value_is_masked`, `text_input_value_is_not_masked`), `consumer/src/text.rs` (`text_runs_need_masking`; test `unmasked_password_text_is_masked`) | `accesskit_consumer-v0.39.2` | `parallax-gpui` `src/window/a11y/password.rs` (patch 0081) | port | #841 (password text masked) | everything but the masking rule, applied to nodes as GPUI adds them instead of when the consumer reads them: a text run is judged on its own characters (AccessKit: all the field's runs), a masked run's character lengths are rewritten and its word starts dropped (AccessKit maps offsets and ignores word starts) |
