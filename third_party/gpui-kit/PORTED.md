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
| `crates/base/src/tooltip.rs`, `crates/component/src/tooltip.rs` (`ManagedTooltipExt`), `crates/component/src/root.rs` (tooltip overlay, pressed trigger) | `57db94a` | `crates/widgets/src/tooltip.rs` | port | the app-supplied renderer and `TooltipTransition`, the native-tooltip placeholder, the `TooltipDefaults` global (delays are theme tokens), `is_mobile` (the pointer decides), rich content; the overlay's flags and epoch became one `Phase` enum; its tests as rows, `disabled_provider_…` replaced by the touch row. Added: keyboard focus, Escape, long press, `aria_description`, theme look, fade in |
| `crates/base/src/dialog.rs`, `alert_dialog.rs`, `sheet.rs`, `crates/component/src/root.rs` (dialog and sheet stack, initial focus, removal after exit) | `57db94a` | `crates/widgets/src/dialog.rs` | port | the trigger, backdrop, popup, title, description and close part elements and their macros, `DialogHandle` and `open`, `dismiss_below_y`/`dismiss_before_y`, `DialogClose`'s focus anchor, text selection scopes, component's styled dialog; `AlertDialog` became `DialogKind::Alert`, a sheet a `Presentation`; tests as rows (`host_style_positions_the_popup`, `pointer_above_the_dismiss_cutoff_is_ignored`, `close_trigger_supplies_accessible_button` dropped with their features). Added: theme look, open/close motion, sheet slide and bottom-sheet drag (Flutter ledger), focus return |
| `crates/component/src/menu/popup_menu.rs`, `dropdown_menu.rs`, `context_menu.rs`, `menu_item.rs` | `57db94a` | `crates/widgets/src/menu.rs` | port (behaviour; gpui-base has no menu) | actions as items and the action context, links, icons, custom element items, scrolling long menus, `app_menu_bar.rs`, native menus, Escape closing the whole chain (WAI-ARIA: one level), the component theme and `Kbd`; a `PopupMenu` entity per submenu became one `MenuState` with a level list. Added: Home/End, type-ahead, radio items, Up opens on the last row, RTL-mirrored Right/Left, roles with checked and expanded state, fade |
