# Code ported from GPUI Kit

GPUI Kit ([longbridge/gpui-kit](https://github.com/longbridge/gpui-kit)) is Apache-2.0 (see `LICENSE` here, its
`LICENSE-APACHE`). `scripts/vendor-zed.py` is tooling (no crate ships it); `parallax-widgets` ships the licence as
`LICENSE-GPUI-KIT`. Every file that ports or adapts GPUI Kit code gets one row, with what it left out (AGENTS.md
porting rules 3, 4 and 10 apply as for Flutter). Pinned commit: `85c05bf6d977d38383e5b2a919a0abb1429f39d0`, the one that cut gpui-pre 0.3.14.

Widgets (`parallax-widgets`, ROADMAP Phase 8) port `crates/base` (`gpui-base` 0.12.0) at pinned commit
`57db94a3eaa74709237dfb37c61e764759b1906e`, built on gpui-pre 0.3.15 like our fork. Their rows name that commit. When
gpui-kit moves, diff each row's file between the pinned commit and the new one and port the fixes.

Sync rule: when a new gpui-pre snapshot ships, diff `script/bump-gpui.ts` between the pinned commit and the one that
cut it, and port the changes to staging, manifests and source adaptations.

| GPUI Kit path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `script/bump-gpui.ts` | `85c05bf` | `scripts/vendor-zed.py` | port (TypeScript → Python) | everything but its staging step (crate renames, workspace dependencies inlined, dev-dependencies dropped, pruning, gpui-pre's source adaptations, `cargo package`): the version bump and changelog, git tagging, publishing to crates.io, the bun/node runtime. Added: unpacking the `.crate` files into `cargo vendor`'s layout for `sync-upstream.sh --zed` |
| `crates/base/src/theme_tokens.rs` | `57db94a` | `crates/widgets/src/theme_tokens.rs` | port | serde/JsonSchema, spacing and typography scales, font families (a per-OS default). Added: hover/active, danger, overlay roles, control metrics, touch target (from crates/platform), motion and material rows |
| `crates/base/src/theme.rs` | `57db94a` | `crates/widgets/src/theme.rs` | port | scrollbar, resizable, plot and cursor-blink themes; `Default` and the silent fallback in `Theme::global`; serde. Added: `Theme::neutral`, `Theme::set`, `ActiveTheme` |
| `crates/base/src/actions.rs` | `57db94a` | `crates/widgets/src/actions.rs` | port | `Deserialize` on `Confirm` |
| `crates/base/src/component_traits.rs` | `57db94a` | `crates/widgets/src/component_traits.rs` | port | `FocusableExt`, `Collapsible`, `secondary_selected` |
| `crates/base/src/state_style.rs` | `57db94a` | `crates/widgets/src/state_style.rs` | port | nothing (four tests merged into one table) |
| `crates/base/src/styled.rs` | `57db94a` | `crates/widgets/src/styled.rs` | port | `h_flex`/`v_flex`, `box_shadow`, font weight, padding, margin, debug and corner helpers, inspector reflection, their test |
| `crates/base/src/geometry.rs` | `57db94a` | `crates/widgets/src/geometry.rs` | port | serde, `Display`, axis helpers, `Side`, length helpers |
| `crates/base/src/layout_direction.rs` | `57db94a` | `crates/widgets/src/layout_direction.rs` | port | `system()` and `init` (system locale via `sys_locale`), `LogicalStyledExt` |
| `crates/base/src/a11y_disabled.rs` | `57db94a` | `crates/widgets/src/a11y_disabled.rs` | port | test-support observation variants; its test becomes rows in each widget's tree test |
| `crates/base/src/global_state.rs` | `57db94a` | `crates/widgets/src/global_state.rs` | port | app menus, text-selection suppression, text view and table cell stacks, `confine_to_cell`, touch press timing; kept: the open-popup registry |
| `crates/base/src/focus_trap.rs` | `57db94a` | `crates/widgets/src/focus_trap.rs` | port | `Default` for the manager; a missing global id registers no trap instead of panicking |
| `crates/base/src/root.rs` | `57db94a` | `crates/widgets/src/root.rs` | port | text selection layer and its Copy binding, macOS hit-test forwarder, test-support frame hook; `read`/`update` return `Error::NoRoot`; `advance_focus` takes a closure (its test drops a thread-local) |
| `crates/base/src/positioner.rs` | `57db94a` | `crates/widgets/src/positioner.rs` | port | nothing |
| `crates/base/src/popup.rs` | `57db94a` | `crates/widgets/src/popup.rs` | port | the fixed window margin (now `size.overlay_margin`) |
| `crates/base/src/button.rs` | `57db94a` | `crates/widgets/src/button.rs` | port | app-owned `hover`/`active`/`group_*` styles and their test (the theme draws states; a variant-table test replaces it), test-support observation. Added: theme look, variants, sizes, touch-target hit area, hover motion, `aria_expanded` |
| `crates/base/src/popover.rs` | `57db94a` | `crates/widgets/src/popover.rs` | port | nothing. Added: themed surface, open/close on parallax-motion, dialog label |
| `crates/base/src/input/base/mask_pattern.rs` | `57db94a` | `crates/widgets/src/text_field/mask_pattern.rs` (and its `tests.rs`) | port | nothing of the file (its tests became tables, one row per assertion, named after the test; the full-width digits row now holds full-width digits). From `state.rs` (reference only, not ported): the edit rule that a mask refuses invalid text unless the old text was already invalid, the caret shift after masking, `normalize_input`'s number normalization and the mask placeholder (`crates/widgets/src/text_field.rs`). Not ported: `kind.rs`, `mode.rs` (editor modes), `a11y_text.rs` (parallax-ext's `text_field_a11y` already gives the text runs), `touch.rs` (parallax-ext's selection engine), `state.rs` and `element.rs` (the code editor) |
| `crates/base/src/slider.rs` | `57db94a` | `crates/widgets/src/slider.rs` | port | `ValueMapping` (logarithmic, custom) and deprecated `SliderScale` with their six tests; the unstyled `SliderTrack`/`SliderIndicator`/`SliderThumb` parts (one themed `Slider`); the cached percentage; test-support observation; the gpui-fast retained-views test. Changed: `dragging` + `touch_drag` → one `Drag` enum; touch drags compete past the slop instead of claiming at touch down; a range's thumbs are each a slider node with own keys (was: keys move the end thumb only). Added: themed track, fill, thumbs, thumb motion, touch-target hit area |
| `crates/base/src/switch.rs` | `57db94a` | `crates/widgets/src/switch.rs` | port | `SwitchTrack`, `SwitchThumb` and their style structs with three style tests (`ToggleStyles` table instead); test-support observation. Added: themed track and thumb, thumb motion, touch-target hit area |
| `crates/base/src/checkbox.rs` | `57db94a` | `crates/widgets/src/checkbox.rs` | port | `CheckboxIndicator`, `CheckboxStyles` (`ToggleStyles`); test-support observation. Changed: a disabled check box keeps a press from its parent (the rule of `Button` and `Switch`; was: bubbles). Added: themed box, drawn tick and dash, touch-target hit area |
| `crates/base/src/radio.rs`, `radio_group.rs` | `57db94a` | `crates/widgets/src/radio.rs` | port | `RadioStyles` (`ToggleStyles`); the thread-local registry and layout-time scope element (the group takes `Radio` values, so radios nested in wrappers and the second settling frame go); test-support observation. Added: themed circle and dot, group label, set position from the group, touch-target hit area |
| `crates/base/src/checkbox.rs`, `switch.rs`, `radio.rs` | `57db94a` | `crates/widgets/src/toggle_control.rs` | adaptation | the parts the three repeat (focus handle, tab order, label, disabled, activation, semantic styles), gathered once; `toggle.rs`/`toggle_group.rs` not needed |
