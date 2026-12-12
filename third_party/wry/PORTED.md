# Code ported from wry

wry ([tauri-apps/wry](https://github.com/tauri-apps/wry)) is Apache-2.0 OR MIT (`LICENSE-APACHE`, `LICENSE-MIT` here; we
take it under MIT). The web inlay's Apple half ports its WKWebView backend. Pinned commit:
`eb9c719f957bb43c5d5507647ee56ebde6d76801` (`dev`, 2026-12-11). Every file that ports it gets one row with what it left out
(AGENTS.md porting rules 3, 4, 10 and 11).

Sync rule: when wry releases a minor version, read its diff of the source paths below.

| wry path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `src/wkwebview/mod.rs`, `navigation.rs`, `class/wry_web_view_delegate.rs`, `class/wry_navigation_delegate.rs` | `eb9c719` | `plugins/inlay-web/apple/WebSession.swift` (the configuration, scripts held until the first page, the bridge script, the navigation policy, messages) | port (Rust → Swift) | custom protocols, proxies, drag and drop, downloads (cancelled), cookies, printing, devtools windows, traffic light insets, clipboard and autofill attributes, data store identifiers, background throttling, new-window handlers that make a web view (→ `opened`), page load and title callbacks (→ key-value observation into one `state`). Changed: `window.ipc` is `window.parallax`; only the main frame's messages are heard |
