# Command palette

Up: [widgets](widgets.md) · See also: [data table](data-table.md), [GPUI Kit ledger](../third_party/gpui-kit/PORTED.md)

`parallax-command-palette` (`plugins/command-palette`, on the facade and `parallax-kit-base`): a search field over a filtered
list of commands, with groups, separators, match highlighting, a key binding hint for each `Action` and keyboard navigation.
Ported from GPUI Kit (`e226cb2`): `Command`, `CommandState`, `CommandItem`, `CommandGroup`. Call
`parallax_command_palette::init(cx)` at start-up.

- The search field is our [`TextField`](widgets.md) (its `Field` part drawn bare, the search icon its `leading` slot); the list is
  `parallax-kit-base`'s `VirtualList` with the theme's scrollbar; the key hint is the text menus show (`menu::shortcut_text`).
- Up, Down and Enter move and confirm while the search field has the focus: they are bound at the field's depth, over its
  own keys. So call `init` after the widgets', as `parallax::app` does before your code runs.
- An item's `Action` is dispatched, and its key hint looked up, from the palette's own focus. For actions of a view that does
  not hold the palette (a dialog is outside it), give `Command::action_context(view_focus_handle)`; confirming then moves the
  focus there.
- Strings: `Text::CommandPlaceholder` and `Text::CommandEmpty`.
- Left out: the spinner while `set_loading` (the flag stays), the field's `aria_label` option, `Size`, and the overscroll bounce
  (the fork's own, patch 0017).

Touch: no touch code of its own; rows react to hover and click, so a tap confirms. To check on phones: the search field with the
soft keyboard. Rows are as tall as a list's, and at least the touch target.

---
*Last updated: 2026-12-23 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
