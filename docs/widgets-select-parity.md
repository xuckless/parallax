# Select and combobox: parity

Features of [`Select` and `Combobox`](widgets-select.md) against gpui-kit (component crate @ 57db94a), Flutter
3.50.1 (`DropdownMenu`), React Aria (`useSelect`, `useComboBox`, `useListBox`) and Radix (`Select`). "Here" says
whether Parallax has it; a deferred row says why. Source for each gap: the Wave 19 audit.

| Feature | gpui-kit | Flutter | React Aria | Radix | Here |
|---|---|---|---|---|---|
| APG keys, type-ahead, Space extends a search | partial | — | yes | yes | yes |
| Flip, max height from the room, window insets | yes | yes | yes | yes | yes (overlay layer) |
| Hover does not scroll the list | yes | yes | yes | yes | yes |
| Empty list | "No results" row | empty menu | does not open | does not open | does not open (React Aria) |
| Groups, headers, dividers | `SelectGroup` | — | `Section` | `Group`, `Separator` | yes (group title per option) |
| Virtualized long lists | `virtual_list` | lazy `ListView` | `Virtualizer` | — | yes (`uniform_list`) |
| Icon, description, custom row, ellipsis | yes | yes | yes | `ItemText` | yes |
| Check on the chosen option | yes | — | yes | `ItemIndicator` | yes |
| Loading state | yes | — | `loadingState` | — | yes (row, busy) |
| Per-instance width and max height | yes | yes | `maxHeight` | — | yes |
| Selection by value; `set_items` keeps it | yes | `value: T` | keys | `value` | yes |
| Clear button, `Change(None)` | `cleanable` | — | — | — | yes |
| Description, error, invalid, required | — | `helperText`, `errorText` | yes | — | Select yes; Combobox: its `TextField`'s |
| Combobox: revert or commit on blur, custom values | yes | yes | yes | n/a | yes (React Aria rules) |
| Combobox: setters, custom filter, query event | yes | `filterCallback` | `onInputChange` | n/a | yes |
| Combobox: open on tap, touch-sized ▾ | — | `requestFocusOnTap` | `menuTrigger` | n/a | yes (touch only) |
| `has_popup`, `controls`, `autocomplete`, active descendant | yes | — | yes | yes | yes (patches 0108, 0109) |
| RTL | yes | yes | yes | `dir` | yes |
| Parts, states, motion, slots | partial | theme | render props | `asChild` | yes ([styling](widgets-styling.md)) |
| Combobox multi-select with tags | yes | — | `TagGroup` | n/a | deferred: owner, later |
| Infinite scroll (`load_more`) | yes | — | `onLoadMore` | — | deferred: rare in a dropdown |
| Page Up/Down by a visible page | — | — | yes | — | deferred: APG allows ten |
| Scrollbar or scroll buttons | yes | — | — | buttons | deferred: no scrollbar widget yet |
| Close when the trigger scrolls away | — | — | `useCloseOnScroll` | locks scroll | deferred: no ancestor-scroll signal |
| Item-aligned position (macOS look) | — | — | — | `item-aligned` | deferred: OS style presets (v0.3) |
| Search inside a select | `searchable` | — | — | — | not applicable: `Combobox` |
| Highlight matched text, borderless trigger | yes | — | — | — | deferred: cosmetic, theme presets |
| Native mobile picker (wheel, tray) | — | `CupertinoPicker` | `Tray` | — | deferred: Phase 9 real OS UI |
| Programmatic open/close, open-change event | — | `MenuController` | yes | yes | deferred: niche, `is_open` is public |
| Inline autocomplete | — | — | no | n/a | deferred: list autocomplete suffices |

---
*Last updated: 2026-12-04 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
