# Examples: widgets

Part of [examples.md](examples.md). [examples/widgets](../examples/widgets/) is the demo of
[parallax-widgets](widgets.md) ([ROADMAP.md](../ROADMAP.md), Phase 8) and the app of Gate 8's per-widget checks
([widgets-checks.md](widgets-checks.md)). One crate, every target, entry points as hello's
([examples.md](examples.md#hello)): `main.rs` on desktop and iOS, `android_main!` on Android, `start` on the web
(hello's Noto Sans, since a browser gives GPUI no fonts).

## Layout

The window's content sits in parallax-widgets' `Root` (overlays draw above it) and inside the safe area on every
side (`window.insets().safe_area`: status bar, home indicator, cutouts). On top: the tab list, one tab per row of
`SCREENS` in [screens.rs](../examples/widgets/src/screens.rs), then the **Dark theme** switch, which sets
`Theme::neutral(Light | Dark, behaviour row)` ([widgets-theme.md](widgets-theme.md)), then the shown screen. Opening
a tab focuses the screen's first control, so a keyboard user lands on it; Tab and Shift-Tab move focus.

| Tab | Screen | Widgets |
|---|---|---|
| Buttons | `screen-buttons` | "Save" (`button-save`) counts presses into a polite live status (`button-status`); "Details" (`popover-trigger`) opens a popover whose content (`popover-body`) has "Close" (`popover-close`); Escape closes it too |
| Text field | `screen-text-field` | the "Name" field (`field-name`) |
| Select | `screen-select` | batch 2: select and combobox |
| Overlays | `screen-overlays` | "Bold" (`button-bold`) has a tooltip (`tooltip-bold`); "Edit" (`menu-edit-button`) opens a menu (`menu-edit`: `menu-cut`, the `menu-wrap` check row, the `menu-share` submenu with `menu-mail`); "Delete" (`dialog-open`) opens an alert dialog (`dialog-delete`: `dialog-cancel`, `dialog-confirm`); "Filters" (`sheet-open`) a bottom sheet (`sheet-filters`: `sheet-done`). What each did shows in the live status `overlay-status` |
| Dates | `screen-dates` | batch 2: calendar and date picker |
| Controls | `screen-controls` | batch 2: slider, switch, checkbox, radio |

Every node has a stable id, given as its GPUI id and its `accessibility_id` (`node(id)` in
[stand_in.rs](../examples/widgets/src/stand_in.rs), `.accessibility_id(id)` on a widget), which the check table
and every platform dump find it by. Batch 2 screens are `// batch 2:` rows drawing a placeholder group until their
lane fills them.

**Stand-ins** ([stand_in.rs](../examples/widgets/src/stand_in.rs)): the theme switch (until the toggles lane's
switch) and the text field (until the text-field lane's `TextField`): the smallest node with the role, value and
input the table needs, its look from the theme.

## Adding a screen or widget

1. Draw it in its screen function in screens.rs (a new screen: a `SCREENS` row, its function, its state in
   `Screens`); give every node an id.
2. Add its rows to [a11y/expected.json](../examples/widgets/a11y/expected.json): node rows with `"screen": "<tab
   id>"` and one check row per input kind ([widgets-checks.md](widgets-checks.md#the-table)).
3. `cargo test -p widgets`.

## Running it

As hello ([examples-run.md](examples-run.md)), from `examples/widgets`: `cargo run -p widgets` or `cargo parallax
run [linux|macos|windows|web|android|ios]`. Logs (`widgets: window open`, `widgets: screen <tab>`): stderr on
desktop and iOS, logcat tag `parallax` on Android, the console on the web.
