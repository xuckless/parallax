# Patterns taken from Expo

Expo ([expo/expo](https://github.com/expo/expo)) is MIT (see `LICENSE` here). Parallax takes the shape of its module
autolinking (pattern rows: no code copied) and ports some of its native modules: a crate carrying a port declares
`MIT` and ships `LICENSE-EXPO` (fork crates through [fork-crates.sh](../../scripts/fork-crates.sh)'s `ported` table). Rows
follow AGENTS.md porting rules 4 and 10 so later Expo changes can be compared. Pinned commit:
`d2df2f3537e8a45192fae2bf7a807238e4c3a02c` (`main`, 2026-12-02).

Sync rule: when an Expo SDK release changes a source path below, read its diff for new config keys or linking rules
worth adopting.

| Expo path | Commit | Parallax path | Kind (port / oracle / pattern) | Dropped parts |
|---|---|---|---|---|
| `packages/expo-modules-autolinking/src/ExpoModuleConfig.ts` | `d2df2f3` | `crates/cli/src/plugin.rs` (`Declared`, `AndroidDeclared`, `IosDeclared`) | pattern | a separate `expo-module.config.json` (→ the crate's own `[package.metadata.parallax]`); the `platforms` list (→ one table per platform, present or not); module class names and app delegate subscribers (Parallax plugins expose Rust functions, no registry); podspec paths, Gradle plugins and AAR projects (no Gradle or CocoaPods dependencies yet: sources are compiled straight into the app); `debugOnly`; core features. Added: permissions, `<application>` fragments, keep rules, frameworks and Info.plist keys, which Expo puts in config plugins |
| `packages/expo-modules-autolinking/src/dependencies/resolution.ts` | `d2df2f3` | `crates/cli/src/plugin.rs` (`plugins`) | pattern | node_modules scanning (→ `cargo metadata`'s resolve graph from the app package, normal dependencies only); duplicate-version handling (cargo resolves one package per version itself); the search-path and exclude options |
| `packages/expo-document-picker/ios/DocumentPickerModule.swift` (`toUTType`) | `2868d36` (expo-document-picker@58.0.5) | `patches/0128-path-prompt-filters.patch` (`gpui-pre-apple/src/path_filter_types.rs`) | port (Swift → Rust) | everything but `toUTType`'s wildcard MIME table and its fallback to `UTType(mimeType:)`: the module, picking context, delegate, file details and copying (patch 0130 ports those for iOS), the pre-iOS 14 `toUTI` path. Added: extensions (`UTType(filenameExtension:)`) beside MIME types |

Wave 21 pins (Phase 9, lane 0, 2026-12-03), for ports (not only patterns): `expo-sharing@58.0.24` (`e9871f12a66edbf77a7ea798d81903483fc40069`), `expo-document-picker@58.0.5` (`2868d361d10c188315e2b587ce93d57cf9d1f3c8`), `expo-image-picker@58.0.9` (`f5f64f984edbd49d013d244448c2a1a724ba371e`).
| `packages/expo-document-picker/android/src/main/java/expo/modules/documentpicker/DocumentPickerModule.kt` | `2868d36` (expo-document-picker@58.0.5) | `crates/android/java/io/github/xuckless/parallax/FilePicker.java` (`OPEN_DOCUMENT_CODE`, the `ACTION_OPEN_DOCUMENT` intent, `copyDocumentToCacheDirectory`, one pick at a time) | port (Kotlin → Java) | `DocumentDetailsReader` and the result types, `copyToCacheDirectory: false` (GPUI wants paths, so picks are always copied), the UUID file name (each copy keeps its display name in a directory of its own) |
