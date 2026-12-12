# Code ported from wry

[tauri-apps/wry](https://github.com/tauri-apps/wry) is `Apache-2.0 OR MIT`; Parallax takes it under MIT (`LICENSE`
here, shipped as `LICENSE-WRY` in each crate with ported code). Every file that ports wry code gets one row, with what
it left out (AGENTS.md porting rules 3, 4 and 10). To take a fix: diff the row's file between its commit and the new one.

| wry path | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `src/webview2/mod.rs` | `eb9c719` | `plugins/inlay-web/src/windows/session.rs` | port | the container window, parent subclass and main-thread dispatcher (visual hosting has no window); waiting with a message pump (handlers chain instead); custom protocols, downloads, permissions, themes, proxies, extensions, drag and drop, cookies, printing; `msSmartScreenProtection` stays on. Added: the composition controller, the data folder, focus leaving by Tab, the cursor, insets, process failures |
