# Code ported from wry

wry ([tauri-apps/wry](https://github.com/tauri-apps/wry)) is Apache-2.0 OR MIT (`LICENSE-APACHE`, `LICENSE` (MIT) here; we
take it under MIT). The web inlay ports its WKWebView backend on Apple, its WebView2 backend on
Windows and its WebView backend on Android. Pinned commit:
`eb9c719f957bb43c5d5507647ee56ebde6d76801` (`dev`, 2026-12-11). Every file that ports it gets one row with what it left out
(AGENTS.md porting rules 3, 4, 10 and 11).

Sync rule: when wry releases a minor version, read its diff of the source paths below.

| wry path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `src/wkwebview/mod.rs`, `navigation.rs`, `class/wry_web_view_delegate.rs`, `class/wry_navigation_delegate.rs` | `eb9c719` | `plugins/inlay-web-view/apple/WebSession.swift` (the configuration, scripts held until the first page, the bridge script, the navigation policy, messages) | port (Rust → Swift) | custom protocols, proxies, drag and drop, downloads (cancelled), cookies, printing, devtools windows, traffic light insets, clipboard and autofill attributes, data store identifiers, background throttling, new-window handlers that make a web view (→ `opened`), page load and title callbacks (→ key-value observation into one `state`). Changed: `window.ipc` is `window.parallax`; only the main frame's messages are heard |
| `src/webview2/mod.rs` | `eb9c719` | `plugins/inlay-web-view/src/windows/session.rs` | port | the container window, parent subclass and main-thread dispatcher (visual hosting has no window); waiting with a message pump (handlers chain instead); custom protocols, downloads, permissions, themes, proxies, extensions, drag and drop, cookies, printing; `msSmartScreenProtection` stays on. Added: the composition controller, the data folder, focus leaving by Tab, the cursor, insets, process failures |
| `src/webkitgtk/mod.rs` | `eb9c719` | `plugins/inlay-web-view/src/linux/engine.rs` (what a page's events mean) | oracle | everything else: it hosts a GTK widget, this hosts WPE (Expo Exact's port, `third_party/exact/PORTED.md`) |
| `src/android/kotlin/RustWebView.kt`, `RustWebViewClient.kt`, `RustWebChromeClient.kt` | `eb9c719` | `plugins/inlay-web-view/android/kotlin/io/github/xuckless/parallax/web/WebSessionInlay.kt` (the settings, the clear video poster, the client), `WebChrome.kt` (permission prompts, full screen) | port | the JNI calls into Rust, custom protocols, the asset loader, cookies, autoplay attributes, the file chooser (react-native-webview's), the AndroidX Activity's result launchers (a headless fragment stands in). Added: private profiles, the bridge through a message listener, a page's process that ended |
