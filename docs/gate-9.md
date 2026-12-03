# Gate 9 check

Gate 9 ([ROADMAP.md](../ROADMAP.md), Phase 9): every item of the frozen parity table
(`drafts/plans/w21-phase9-parity.md`) shows the OS's own UI where the OS has one, or the Phase 8 widget where it
has none, and both answer by every input on every target. One row per parity row and target: the check that proves
it, the date, the result. Checks: [native-ui-checks.md](native-ui-checks.md); routes:
[native-ui-routes.md](native-ui-routes.md). Released in 0.4.x (additive).

**Status: open (Wave 21 batch 1).**

## Host (GPUI test platform, CI `plugin native-ui`)

| Parity row | Check | Date | Result |
|---|---|---|---|
| route and pending tables | `cargo test -p parallax-native-ui` (`route_rows`, `every_item_has_one_always_row_per_target`, `the_check_table_has_these_routes`, `slot_rows`, `outcome_rows`) | 2026-12-03 | pass |
| 1.3 alert, `window.prompt`, 1.4 action sheet, 1.2 popup menu, 1.5 date, 1.6 share, 1.1 menu bar: fallbacks by 4 inputs | `cargo test -p native-ui-example` (`every_check_row_passes`: 30 rows) | 2026-12-03 | pass |
| 1.7 save with filters (patch 0128) | `save_file_writes_where_the_dialog_says` (the test platform records the filter) | 2026-12-03 | pass |

## Per target

| Target | Evidence owed | Date | Result |
|---|---|---|---|
| Linux Wayland (Weston, AT-SPI; local, `wave-21-a`) | every fallback row by 4 inputs; the portal mock saw `OpenFile` with the `Text` and `Images` filters and `SaveFile` with `Text` (patch 0128), returned the file; `ComposeEmail` from the share sheet | 2026-12-03 | 38/38 pass |
| Linux X11 (Xwayland in Weston) | the same rows | 2026-12-03 | local container run: screen-reader rows pass, pointer and key rows reach nothing (the widgets demo's X11 row failed in the same container too); owed: the `native-ui linux` CI job |
| Android API 35 + 28 (emulator) | each item's OS node via ported AlertHelpers; real file and photo pick; chooser | | lanes C, D |
| iOS simulator, iPhone and iPad | each controller via ported FBAlert; PHPicker pick; iPad menu bar and popovers | | lanes B, E |
| macOS 27 (pixl-mac, CI) | menu bar, alert, panels with filters, popover, sharing picker, colour panel | | lane F |
| Windows (CI runner, `native-ui windows`) | menu bar, popups, TaskDialog, file dialogs with filters, share window, ChooseColor ([native-ui-windows.md](native-ui-windows.md)) | 2026-12-03 (run 47103549077, `wave-21-g`) | 20/20 pass: TaskDialog accept and Escape, `window.prompt`, File > New from the HMENU bar, popup Copy and Escape, context menu Rename by right click, action sheet Delete and Escape, ChooseColor typed `#ff0000` and Escape, the share window got the data, Open with the `Text` and `Images` filters and Escape, Save As; owed by hand: the share window with a real target |
| Web Chromium, Firefox (CI) | filechooser and download, `showPicker`/share spies under activation, fallbacks ([native-ui-web.md](native-ui-web.md)) | 2026-12-03 (local, `wave-21-w`) | Chromium 34 pass, 0 fail (native rows by spy; share native); Firefox 29 pass, 6 skip (no touch), share by fallback, save by `<a download>`; Firefox with touch 12 pass, 23 skip (no mouse) |

## Owner checks

Listed in `drafts/owner-checks.md`: real shares, real photo and file picks on the iPad, iPad context-menu feel,
Sidecar on macOS menus, Windows' share window by eye, Safari's user activation, a real GNOME/KDE portal, TalkBack and
VoiceOver reading the OS dialogs.
