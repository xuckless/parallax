# Code ported from muda

muda ([tauri-apps/muda](https://github.com/tauri-apps/muda)) is `Apache-2.0 OR MIT` (`LICENSE-APACHE`,
`LICENSE-MIT` here); Parallax takes it under Apache-2.0. The Phase 9 native UI plugin ports its Windows menu bar
(`src/platform_impl/windows/`: HMENU on the window, `WM_COMMAND` through `SetWindowSubclass`, accelerator text).
Pinned tag: `muda-v0.22.0` (`0566c1e100f446f51434de0cbe129c935d2da317`, lane 0, 2026-12-03). Every file that ports
it gets one row with what it left out (AGENTS.md porting rules 3, 4, 10 and 11).

Sync rule: when muda releases, diff each row's source path between the pin and the release and port the fixes.

| muda path | Tag | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `src/platform_impl/windows/mod.rs` (`init_for_hwnd`, `attach_item`, `menu_subclass_proc`, `COMMAND_IDS` from 1000, `MENU_SUBCLASS_ID`) | `muda-v0.22.0` | `plugins/native-ui/src/win32.rs` (`menu_bar`, `plan_bar`, `build_menu`, `menu_bar_proc`; menu rows are menu.rs's `Row`) | port | accelerator tables and `TranslateAccelerator` (GPUI's keymap runs shortcuts; the bar shows their text), the dark menu bar (`dark_menu_bar.rs`), icons, predefined items (About, Quit…), `MenuEvent` (rows dispatch GPUI actions to the window), in-place item updates (the bar is rebuilt per `set_app_menus`), the context menu (GPUI Kit's popup instead), the global id counter (ids per bar), several windows per menu (one bar per window). Added: the `AppMenus` generation, the window's dispatch task |
| `src/accelerator/windows.rs` (`write_modifiers`, `named_key_display`, `character_display`) | `muda-v0.22.0` | `plugins/native-ui/src/win32.rs` (`accelerator`, `KEY_LABELS`) | port | the `Code` (physical key) display, VK conversion, parsing; muda has no display tests: `accelerator_rows` are Parallax's |
