# Code ported from muda

muda ([tauri-apps/muda](https://github.com/tauri-apps/muda)) is `Apache-2.0 OR MIT` (`LICENSE-APACHE`,
`LICENSE-MIT` here); Parallax takes it under Apache-2.0. The Phase 9 native UI plugin ports its Windows menu bar
(`src/platform_impl/windows/`: HMENU on the window, `WM_COMMAND` through `SetWindowSubclass`, accelerator text).
Pinned tag: `muda-v0.22.0` (`0566c1e100f446f51434de0cbe129c935d2da317`, lane 0, 2026-12-03). Every file that ports
it gets one row with what it left out (AGENTS.md porting rules 3, 4, 10 and 11).

Sync rule: when muda releases, diff each row's source path between the pin and the release and port the fixes.

| muda path | Tag | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
