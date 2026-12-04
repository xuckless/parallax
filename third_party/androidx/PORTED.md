# Code ported from AndroidX

AndroidX ([androidx/androidx](https://github.com/androidx/androidx), AOSP) is Apache-2.0 (`LICENSE` here). The Phase
9 native UI plugin ports `core/core/src/main/java/androidx/core/content/FileProvider.java` (`getUriForFile`,
`openFile`, `query` only) so shared files get content URIs without an androidx dependency. Pin: the `core` release
tag at port time (lane D records it in its row; androidx tags its releases per library). Every file that ports it
gets one row with what it left out (AGENTS.md porting rules 3, 4, 10 and 11).

Sync rule: when `androidx.core` releases, diff each row's source path between its tag and the release and port the
fixes.

| AndroidX path | Tag | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `core/core/src/main/java/androidx/core/content/FileProvider.java` | androidx-main `404184e8aafcc3d2535e7c82ab3724d585b7ff79` (androidx.core 1.21.0-alpha01) | `plugins/native-ui/android/java/io/github/xuckless/parallax/nativeui/FileProvider.java` | port | the `FILE_PROVIDER_PATHS` meta-data XML and its parsing (`parsePathStrategy`, `getFileProviderPathsMetaData`, tags, attributes, the resource-id constructor): the one root `cache/parallax-share` is built in code, so the static strategy cache goes too; `getTypeAnonymous`; androidx annotations and `ObjectsCompat`. Added: `authority(context)`, `shareRoot(context)` |
| `core/core/src/androidTest/java/androidx/core/content/FileProviderTest.java` | as above | `plugins/native-ui/android/java-tests/src/test/java/io/github/xuckless/parallax/nativeui/FileProviderTest.java` | oracle (instrumentation → Robolectric) | `testMetaDataTargets`, `testAdditionalAuthority`, `testNonExistentAuthority`, `testExplicitResourceId` (no XML). 21 of 25 cases; staged files sit in the provider's one root |
| `activity/activity/src/main/java/androidx/activity/result/contract/ActivityResultContracts.kt` (`PickVisualMedia`, `PickMultipleVisualMedia`: `createIntent`, `isSystemPickerAvailable`, `getSystemFallbackPicker`, `getVisualMimeType`, `getMaxItems`) | androidx-main `404184e8aafcc3d2535e7c82ab3724d585b7ff79` (androidx.activity 1.14.0-alpha03) | `plugins/native-ui/android/java/io/github/xuckless/parallax/nativeui/ImagePickerModule.java` (`PickVisualMedia`) | port (Kotlin → Java) | the contract classes and `parseResult` (image-picker's `collectUrisFromData` reads both), the launch tab, accent colour, ordered selection and transcoding extras, `PickVisualMediaRequest`, the deprecated `isPhotoPickerAvailable()` |
| `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/{SwitchTokens,SliderTokens,ShapeTokens,MenuTokens,DialogTokens,TypeScaleTokens,TypefaceTokens,StandardMotionTokens,ExpressiveMotionTokens,MotionTokens}.kt` and `.../material3/MotionScheme.kt` | androidx-main `76990c62ac531d3642e624e35eeadfe2298505b7` (latest commit of SwitchTokens.kt, 2026-11-24) | `plugins/presets/src/matter.rs`, `plugins/presets/src/matter/sheets.rs` (values only) | port (Kotlin constants → Rust rows) | the token objects, `ColorSchemeKeyTokens` (colours come from `material-colors`), per-state colour and opacity tokens other than hover .08 / press .10, elevation tokens, the Kotlin composables |
