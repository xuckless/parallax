# Code ported from rfd

rfd ([PolyMeilex/rfd](https://github.com/PolyMeilex/rfd)) is MIT (`LICENSE` here). The Phase 9 native UI plugin
ports its web backend (`src/backend/wasm*`: the hidden `<input type=file>` and the `<a download>` blob save). Pinned
tag: `0.18.0` (`2d35d7d07ab4d021ca92e5378ae0e6ed5fbf8d01`, lane 0, 2026-12-03). rfd is not a dependency (on Linux it
would bring a second portal stack beside gpui_linux's ashpd). Every file that ports it gets one row with what it left
out (AGENTS.md porting rules 3, 4, 10 and 11).

Sync rule: when rfd releases, diff each row's source path between the pin and the release and port the fixes.

| rfd path | Tag | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `src/backend/wasm.rs` (`set_download_link`: the bytes as a Blob, its object URL, an `<a download>`) | `0.18.0` | `plugins/native-ui/src/web.rs` (`download`) | port (rule) | the overlay card, its title and its OK and Cancel buttons (Parallax calls from the app's own input handler, so the download starts at once), the file input (file_selector_web's is ported), the message dialogs (`alert`/`confirm`: the widgets' alert is the web's fallback) |
