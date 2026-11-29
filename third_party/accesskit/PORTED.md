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
| `consumer/src/node.rs` (`PASSWORD_MASKING_CHARACTER`, `write_password_value`'s one mask per character; tests `masked_password_value_is_exposed_as_is`, `unmasked_password_value_is_masked`, `text_input_value_is_not_masked`) | `accesskit_consumer-v0.39.2` | `crates/ext/src/text_field_a11y.rs` | port | #841 (password text masked) | everything but the masking rule: the field masks before the tree goes out, since the 0.38 consumer does not; the already-masked check (`has_distinct_items`) is dropped, the field's real text being at hand |
