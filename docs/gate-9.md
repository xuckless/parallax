# Gate 9 check

Gate 9 ([ROADMAP.md](../ROADMAP.md), Phase 9): every item of Phase 9's parity table (ROADMAP) shows the OS's own UI where the OS has one, or the Phase 8 widget where it
has none, and both answer by every input on every target. One row per parity row and target: the check that proves
it, the date, the result. Checks: [native-ui-checks.md](native-ui-checks.md); routes:
[native-ui-routes.md](native-ui-routes.md). Released in 0.4.x (additive).

**Status: passed** (2026-12-03), on the 0.4.1 release commit: CI run 47163413285 (manual, every tier) green on
every target, after the per-lane local runs below. The owner checks were not run (see below).

## Host (GPUI test platform, CI `plugin native-ui`)

| Parity row | Check | Date | Result |
|---|---|---|---|
| host tables and checks on the release commit | CI `plugin native-ui` | 2026-12-03 (run 47163413285) | pass |
| route and pending tables | `cargo test -p parallax-native-ui` (`route_rows`, `every_item_has_one_always_row_per_target`, `the_check_table_has_these_routes`, `slot_rows`, `guard_rows`, `outcome_rows`, `sheet_rows_rows`, `desktop_sheet_rows`, `plan_rows`, `rn_menu_action_rows`, `merge_rows`) | 2026-12-03 | pass |
| Android mapping tables; Android Java (Robolectric) | `utc_millis_rows`, `table_rows`; `plugins/native-ui/ci.sh`: 48 rows (React Native `ShareModuleTest` 2 + 3, AndroidX `FileProviderTest` 21, datetimepicker e2e cases 9 + 1, `NativeUiTest` 12) | 2026-12-03 | pass |
| 1.3 alert, `window.prompt`, 1.4 action sheet, 1.2 popup menu, 1.5 date, 1.6 share, 1.1 menu bar: fallbacks by 4 inputs | `cargo test -p native-ui-example` (`every_check_row_passes`: 30 rows) | 2026-12-03 | pass |
| every presentation ends (an app closing a fallback, a window closing, an empty menu or sheet) | `every_presentation_ends` (10 rows) | 2026-12-03 | pass |
| 1.7 save with filters (patch 0128) | `save_file_writes_where_the_dialog_says` (the test platform records the filter) | 2026-12-03 | pass |

## Per target

| Target | Evidence | Date | Result |
|---|---|---|---|
| Linux Wayland (Weston, AT-SPI; local, `wave-21-a`) | every fallback row by 4 inputs; the portal mock saw `OpenFile` with the `Text` and `Images` filters and `SaveFile` with `Text` (patch 0128), returned the file; `ComposeEmail` from the share sheet | 2026-12-03 | 38/38 pass |
| Linux X11 (Xwayland in Weston) | the same rows | 2026-12-03 | local container run: screen-reader rows pass, pointer and key rows reach nothing (the widgets demo's X11 row failed in the same container too) |
| Linux X11 (Xwayland in Weston, local container, `wave-22-i-linux`) | the same rows, after the cause of the earlier run: a Weston in the container's own pid and network namespaces took the desktop's display `:0` (its lock looked stale, `@/tmp/.X11-unix/X0` free), so the app opened on the desktop and Weston's input reached nothing; the container now shares both (`--pid=host --network=host`) and `x11_setup` refuses otherwise ([traces-desktop.md](traces-desktop.md)) | 2026-12-03 | 38/38 pass (Wayland control 38/38) |
| Linux Wayland and X11 (local container, Linux parity lane) | every row on both backends: Weston 14.0.2 headless in a `--pid=host --network=host` container with its own `/tmp` (Xwayland skipped the desktop's `:0` and `:1`, whose abstract sockets were taken, and served `:2`); the portal mock saw `OpenFile` (`Text`, `Images`), `SaveFile` and `ComposeEmail` | 2026-12-04 | Wayland 38/38, X11 38/38 pass |
| Linux Wayland and X11 (CI `native-ui linux`) | both backends, every row | 2026-12-03 (run 47163413285) | 76 pass, 0 fail |
| Android API 35 (emulator, local, `wave-21-d`) | 19 native rows ([native-ui-android.md](native-ui-android.md)): AlertDialog and `window.prompt` by AlertHelpers' title and buttons, the action sheet's list rows, Cancel and back, PopupMenu rows and back, a long press opening the context menu and its submenu, the date dialog (the 24th), time, DateTime chained, the chooser (`com.android.intentresolver`) then back, the photo picker's pick of the pushed photo (a cache copy), DocumentsUI's pick of `picked.txt` and its save; plus the colour fallback by touch | 2026-12-03 | 20 pass, 0 fail, 4 skip (rows needing a mouse or screen reader) |
| Android API 28 (emulator, local, `wave-21-d`) | the same rows; the photo pick through DocumentsUI (`ACTION_OPEN_DOCUMENT`, no photo picker below API 30) | 2026-12-03 | 20 pass, 0 fail, 4 skip |
| Android API 35 (CI `native-ui android`) | the native rows above | 2026-12-03 (run 47163413285) | 20 pass, 0 fail, 4 skip (rows needing a mouse or screen reader) |
| Android API 35 (emulator, local, Matter parity pass, compileSdk 37) | the native rows above | 2026-12-04 | 20 pass, 0 fail, 4 skip |
| iOS simulator, iPhone 17 Pro and iPad Pro 11 (iOS 26.5, pixl-mac, `wave-21-e`) | `widgets-checks.sh --app native-ui ios`: alert, action sheet, popup menu, date pick and cancel by the ported FBAlert rules ([native-ui-ios.md](native-ui-ios.md)) | 2026-12-03 | iPhone 5/5 pass, iPad 5/5 pass |
| iOS, by hand (idb taps, log lines; remote views idb cannot read) | both: action sheet outside tap → `action-sheet 2` (iPad: popover at the press); context menu by long press → `rename`, submenu → `mail`; date 24th → `2026-12-24T09:30:00`, Time wheels in 5-minute steps → `09:35`, Cancel and swipe-down → `dismissed` (iPad: popover); share Copy → `shared com.apple.UIKit.activity.CopyToPasteboard`, closed → `dismissed` (iPad: popover at the press); colour red swatch → `#ff3a30ff`, iPad tap outside → the initial colour; PHPicker real pick after `simctl addmedia` → `pick-images 1 w21e-pick.png` (copy in `tmp/parallax-picked/`), closed → `dismissed`; document picker opens, closed → `pick-files dismissed` | 2026-12-03 | pass |
| iOS simulator, iPad Pro 13-inch (CI `native-ui ios`) | the OS rows: UIAlertController alert and action sheet, UIEditMenuInteraction, UIDatePicker pick and cancel | 2026-12-03 (run 47163413285) | 5 pass, 0 fail, 1 skip (no click on idb); the alert row's idb read timed out in 47124571529 ([known-flaky.md](known-flaky.md)) |
| iOS menu bar on iPad (patch 0131; `wave-22-i`, own iPad Pro 11 simulator, iOS 26.5) | `describe-all` after a swipe down from the top edge: Native UI, File, Edit, Format, View, Window, Help; GPUI's first menu (`File`: New) joins the app menu (macOS's rule), so New is under Native UI; choosing it → `app-menus new`; check row `menubar:Native UI` | 2026-12-03 | pass |
| iOS menus, colour, back (`wave-22-i`, own iPhone 17 Pro and iPad Pro 11 simulators, iOS 26.5) | `widgets-checks.sh --app native-ui ios`: the popup as UIKit's menu (Copy, the check mark by the Selected trait, a tap outside), the context menu by UIKit's long press with the lifted preview (patch 0135: Rename; Share → Mail); by hand: colour closed without a choice → `pick-colour dismissed` (iPhone close button, iPad tap outside), a swatch then close → the colour; the identity rule logged true for the back recognizer and false for the scroll recognizer, and UIKit's context-menu recognizers answered by UIView | 2026-12-03 | iPhone 10 pass, 2 skip; iPad 11 pass (the menu bar row too), 2 skip (no click on idb; no edge swipe on idb: the back swipe is an owner check) |
| iOS simulator, iPad Pro 13-inch (CI `native-ui ios`, `wave-22-i` @ 2ef315ea) | the OS rows with lane I's: UIKit's menu at the point with check marks, the context menu by long press (patch 0135) with its Share submenu, UIDatePicker, the iPad menu bar (patch 0131) | 2026-12-03 (run 47222251838) | 10 pass, 1 fail, 2 skip (no click, no back on idb); the menu bar row failed on CI: `os-button: no menu bar item 'Native UI'` (it passed on lane I's own simulator: the bar is in the accessibility tree only while a menu is open) |
| macOS 27 (pixl-mac, CI) | menu bar, alert, panels with filters, popover, sharing picker, colour panel | 2026-12-03 (`wave-21-f`) | pixl-mac (macOS 27.3): plugin and example clippy-clean, 14 plugin + 4 example tests pass, the example builds; the `ax` rows and the by-hand pass are an owner run (no GUI session over ssh) |
| macOS (CI `native-ui macos`) | the example opens its window; the `ax` reader type-checks | 2026-12-03 (run 47163413285) | pass; the `ax` rows by hand stay an owner run |
| Windows (CI runner, `native-ui windows`) | menu bar, popups, TaskDialog, file dialogs with filters, share window, ChooseColor ([native-ui-windows.md](native-ui-windows.md)) | 2026-12-03 (run 47103549077, `wave-21-g`) | 20/20 pass: TaskDialog accept and Escape, `window.prompt`, File > New from the HMENU bar, popup Copy and Escape, context menu Rename by right click, action sheet Delete and Escape, ChooseColor typed `#ff0000` and Escape, the share window got the data, Open with the `Text` and `Images` filters and Escape, Save As |
| Windows (CI `native-ui windows`, release commit) | the same rows | 2026-12-03 (run 47163413285) | 20/20 pass |
| Windows menu bar by mouse (CI `native-ui windows`, `wave-22-i-linux`) | `File` clicked at its rectangle (`os-button click:File`, a real `WM_NCLBUTTONDOWN` on `HTMENU`), then New; no fork patch needed: the plugin's subclass gives `HTMENU` presses to Windows | 2026-12-03 (run 47200650842) | 21/21 pass |
| Windows (CI `native-ui windows`, `wave-22-i` @ 2ef315ea) | the rows above plus the share outcome rows | 2026-12-03 (run 47222251838) | 20 pass, 1 fail: the share window closed without a target should answer `dismissed` (ShareCanceled), the status stayed `native-ui: ready` |
| Web Chromium, Firefox (CI) | filechooser and download, `showPicker`/share spies under activation, fallbacks ([native-ui-web.md](native-ui-web.md)) | 2026-12-03 (local, `wave-21-w`) | Chromium 34 pass, 0 fail (native rows by spy; share native); Firefox 29 pass, 6 skip (no touch), share by fallback, save by `<a download>`; Firefox with touch 12 pass, 23 skip (no mouse) |
| Web Chromium and Firefox (CI `native-ui web`) | every row in both browsers | 2026-12-03 (run 47163413285) | 63 pass, 0 fail, 6 skip (Firefox without touch) |

## Release

0.4.1 on crates.io (2026-12-03): the fork crates at revision 3, the nine Parallax crates and the new plugin
`parallax-native-ui`; tag `v0.4.1`. Fresh install, headless, outside the repo: `cargo install cargo-parallax --version
0.4.1`, [new-app.md](new-app.md)'s app with `parallax-native-ui = "0.4.1"` calling `parallax_native_ui::route`, and a
`cargo parallax new --plugin` crate: each builds for the host and passes `cargo check --target wasm32-unknown-unknown`;
neither lock file has a path dependency.

## Owner checks

The by-hand runs (real shares and picks on the iPad, iPad context-menu feel, Sidecar on macOS menus, Windows' share
window with a real target, Safari's user activation, a real GNOME/KDE portal, TalkBack and VoiceOver reading the OS
dialogs) were not run; the builds prepared on pixl-mac were deleted on 2026-12-09 and would be prepared fresh.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.7.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
