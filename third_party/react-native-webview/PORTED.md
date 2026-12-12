# Code ported from react-native-webview

[react-native-webview](https://github.com/react-native-webview/react-native-webview) is MIT (`LICENSE` here). The web inlay
takes from it what wry lacks. Pinned commit: `7b70587c0cacb285f840a2eda9d74f9621a7f142` (`master`, 2026-12-11). Every file
that ports it gets one row with what it left out (AGENTS.md porting rules 3, 4, 10 and 11).

Sync rule: when react-native-webview releases a minor version, read its diff of the source paths below.

| react-native-webview path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `packages/react-native-webview/apple/RNCWebViewImpl.m` (`didFailProvisionalNavigation`, `reload`, `visitSource`'s file branch) | `7b70587` | `plugins/inlay-web-view/apple/WebSession.swift` | port (Objective-C → Swift) | error pages, HTTP status events, request headers and bodies, app-bound domains, the shared process pool, cookie sync |
| the same (`runJavaScriptAlertPanelWithMessage`, `…ConfirmPanel…`, `…TextInputPanel…`, `runOpenPanelWithParameters`) | `7b70587` | `plugins/inlay-web-view/apple/WebDialogs.swift` | port (Objective-C → Swift) | opening windows, media capture permission, context menu previews |
| the same (`setBackgroundColor`, `setContentInset`) | `7b70587` | `plugins/inlay-web-view/apple/WebView.swift` (`done`) | port (Objective-C → Swift) | keyboard and menu handling, refresh control, scroll settings |
| `packages/react-native-webview/android/src/main/java/com/reactnativecommunity/webview/RNCWebViewModule.java`, `RNCFileChooser.java`, `RNCWebViewFileProvider.java`, `packages/react-native-webview/android/src/main/res/xml/file_provider_paths.xml` | `7b70587` | `plugins/inlay-web-view/android/kotlin/io/github/xuckless/parallax/web/FileChooser.kt`, `plugins/inlay-web-view/android/res/xml/parallax_web_files.xml` | port (Java → Kotlin) | Android before 9, the module's promises, the download permission before Android 10 |
| `packages/react-native-webview/android/src/main/java/com/reactnativecommunity/webview/RNCWebViewManager.kt` (the download listener), `RNCWebChromeClient.java` (`onCreateWindow`), `RNCWebViewClient.java` (`onReceivedSslError`) | `7b70587` | `plugins/inlay-web-view/android/kotlin/io/github/xuckless/parallax/web/WebSessionInlay.kt` | port | the view manager's props and events, basic auth, HTTP status events, the lock that lets JavaScript decide on a link |
| `packages/react-native-webview/android/src/main/java/com/reactnativecommunity/webview/RNCGeolocationPermissions.java` | `7b70587` | `plugins/inlay-web-view/android/kotlin/io/github/xuckless/parallax/web/WebChrome.kt` | port (Java → Kotlin) | React Native's permission listener |
