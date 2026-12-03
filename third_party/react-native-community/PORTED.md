# Code ported from React Native community libraries

Three MIT libraries the Phase 9 native UI plugin (`plugins/native-ui`, ROADMAP Phase 9) ports from, each with its
own licence file here: `LICENSE-DATETIMEPICKER`, `LICENSE-MENU`, `LICENSE-IMAGE-PICKER`. Every file that ports one
gets a row with what it left out (AGENTS.md porting rules 3, 4, 10 and 11); its Kotlin becomes Java with structure,
names and comments kept, and its test cases become named rows. Pins (lane 0, 2026-12-03):

| Library | Repository | Tag | Commit |
|---|---|---|---|
| `@react-native-community/datetimepicker` | react-native-datetimepicker/datetimepicker | `v9.3.0` | `1b015af0b88364fdab494060df249659ebfc4e5e` |
| `@react-native-menu/menu` | react-native-menu/menu | `v2.4.0` | `818dd7bdce68ad1c2c4bb09accd0b190dc26efae` |
| `react-native-image-picker` | react-native-image-picker/react-native-image-picker | `v8.3.1` | `61c0cd41f6f18e24743fc117b6191f7e455d2e61` |

Sync rule: when a library releases, diff each row's source path between its pin and the release and port the fixes.

| Source path | Tag | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| react-native-menu `ios/Shared/RCTMenuItem.swift` (`RCTMenuAction`: `init(details:)`, `createUIMenuElement`) | `v2.4.0` | `plugins/native-ui/ios/RCTMenuItem.swift` | port (Swift, as it is) | `imageColor` (RCTConvert); a non-dictionary subaction is skipped instead of trapping. Rust writes its action dictionaries (`src/menu.rs` `rn_menu_actions`, rows `rn_menu_action_rows` built from its `MenuAction` type) |
| react-native-menu `ios/Shared/MenuViewImplementation.swift` | `v2.4.0` | `plugins/native-ui/ios/ParallaxMenu.swift` | oracle | all of it: its `UIContextMenuInteraction` on a UIButton has no place in GPUI's one view (Wave 21 spike: the interaction on GPUI's view is cancelled about 250 ms into the press, Wave 22). The popup and context menus are `UIEditMenuInteraction` at the press, Parallax's glue |
| datetimepicker `ios/RNDateTimePicker.m`, the mode and style converters of `ios/RNDateTimePickerManager.m` | `v9.3.0` | `plugins/native-ui/ios/RNDateTimePicker.m` | port (Objective-C, as it is) | the React event blocks (`onChange`, `onPickerDismiss`; Cancel / Done buttons answer), the shadow view and view manager, locale, time zone, text and accent colours, theme variant, `countdown` mode, the `compact` style. Added: the sheet (medium detent) or iPad popover around it, answers to Rust |
| datetimepicker `test/utils.test.js` (`sharedPropsValidation`: "minimumDate and maximumDate validation") | `v9.3.0` | `plugins/native-ui/src/date.rs` (`shared_props_validation_rows`) | oracle | `toMilliseconds` (no JavaScript timestamps); each row keeps its `it(...)` name |
| datetimepicker `example/e2e/detoxTest.spec.js` ("nothing should happen if date picker is dismissed / cancelled", ":ios: picker should offer only options divisible by 5") | `v9.3.0` | `plugins/native-ui/example/checks/expected.json` (idb rows) | oracle | the Android, time zone and DST cases (no time zones in `DatePick`); the minute interval was checked by eye on the wheels (gate-9.md) |
| react-native-image-picker `ios/ImagePickerManager.mm` (PHPicker path: `launchImagePicker`, `picker:didFinishPicking:`, `mapVideoToAsset`'s copy, `presentationControllerDidDismiss`), `ios/ImagePickerUtils.mm` (`makeConfigurationFromOptions`, `getFileTypeFromUrl`) | `v8.3.1` | `plugins/native-ui/ios/ImagePickerManager.mm` | port (Objective-C++, structure kept) | UIImagePickerController and the camera, permissions and `includeExtra`, image re-encoding (resize, quality, `mapImageToAsset`), base64, mp4 conversion, sizes, dimensions, durations, the TurboModule. Changed: every pick is copied as it is under `tmp/parallax-picked/<uuid>/`; UTType for the MIME type. No iOS unit tests exist at the tag (`example/ios/exampleTests` is the template's) |
## Patterns and ports by library

Libraries under the [react-native-community](https://github.com/react-native-community) umbrella and close to it,
each MIT with its own licence file here (`LICENSE-<library>`). A port ships that file in the crate carrying it and
adds `MIT` to its licence expression; a pattern row (no code copied) changes neither. Rows follow AGENTS.md porting
rules 4 and 10, one table per library with its pinned tag.

Sync rule: when a library's release changes a source path below, read its diff for fixes worth porting.

## react-native-menu/menu (`LICENSE-MENU`)

Pinned tag: `v2.4.0` (`818dd7bdce68ad1c2c4bb09accd0b190dc26efae`).

| Path | Tag | Parallax path | Kind (port / oracle / pattern) | Dropped parts |
|---|---|---|---|---|
| `ios/Shared/RCTMenuItem.swift` (`createUIMenuElement`) | `v2.4.0` | `patches/0131-ios-menu-builder.patch` (`gpui-pre-ios/src/ios/app_menu.rs`) | pattern | everything but the element shape (a menu with subactions, `displayInline` groups, `disabled` attribute, `on` state): images and tint, subtitles, `destructive` / `hidden` / `keepsMenuPresented`, mixed state, `preferredElementSize`, `UIAction` handlers (GPUI's items are `UICommand`s sent to the app delegate). Added: separators as inline groups, key commands from GPUI's keymap |
| `android/src/main/java/com/reactnativemenu/MenuView.kt` (react-native-menu) | `v2.4.0` | `plugins/native-ui/android/java/io/github/xuckless/parallax/nativeui/MenuView.java` | port (Kotlin → Java) | the gesture detector and touch/click/TalkBack forwarding of wrapped children, hit slop, `isAnchoredToRight`, long-press opening (GPUI's long press opens it), `titleColor`, images and tints, inline subactions and their header style, the React events (a `Listener` gets the press and the close). Changed: a plain 1×1 anchor `View`; actions are an `org.json` array. Added: `{"separator": true}` starts a new group |
| `android/src/main/java/com/reactcommunity/rndatetimepicker/MinuteIntervalSnappableTimePickerDialog.java`, `RNConstants.java`, `RNDate.java`, `RNDatePickerDisplay.java`, `RNTimePickerDisplay.java` (datetimepicker) | `v9.3.0` | `plugins/native-ui/android/java/io/github/xuckless/parallax/nativeui/` (same names) | port (verbatim, package only) | nothing |
| `android/src/main/java/com/reactcommunity/rndatetimepicker/Common.java` (datetimepicker) | `v9.3.0` | `plugins/native-ui/android/java/io/github/xuckless/parallax/nativeui/Common.java` | port | `dismissDialog`, button labels and colours (`setButtonTitles`, `setButtonTextColor`, helpers), `openYearDialog`, `combine`, the `ReadableMap` → `Bundle` builders (NativeUi builds the Bundle); `RNLog` → `android.util.Log` |
| `android/src/main/java/com/reactcommunity/rndatetimepicker/DatePickerModule.java`, `RNDatePickerDialogFragment.java` (datetimepicker) | `v9.3.0` | `plugins/native-ui/android/java/io/github/xuckless/parallax/nativeui/DatePickerModule.java` | port | the androidx `DialogFragment` (a platform `DatePickerDialog` shown directly), the spinner display (needs the library's `R.style`), `RNDismissableDatePickerDialog` (KitKat/Nougat fixes below API 28), the neutral button, button labels and colours, `startOnYearSelection`, `update` and `dismiss`, the React module plumbing. Changed: the picker's min and max are the bounds' days in the device's zone (`inDeviceZone`) |
| `android/src/main/java/com/reactcommunity/rndatetimepicker/TimePickerModule.java`, `RNTimePickerDialogFragment.java` (datetimepicker) | `v9.3.0` | `plugins/native-ui/android/java/io/github/xuckless/parallax/nativeui/TimePickerModule.java` | port | as `DatePickerModule`: the fragment, spinner, `RNDismissableTimePickerDialog`, neutral button, labels and colours, `update`, `dismiss`, React plumbing |
| `example/e2e/detoxTest.spec.js` (datetimepicker, Android cases) | `v9.3.0` | `plugins/native-ui/android/java-tests/src/test/java/io/github/xuckless/parallax/nativeui/DateTimePickerTest.java` | oracle (e2e → Robolectric rows) | the IANA and offset time zone cases (Parallax passes GMT), the neutral button, the spinner swipe, `firstDayOfWeek`, the iOS cases. 9 cases kept, one row each, named after the case |
| `android/src/main/java/com/imagepicker/ImagePickerModuleImpl.java` (`launchImageLibrary`, `onActivityResult`, `onAssetsObtained`, `REQUEST_LAUNCH_LIBRARY`), `Utils.java` (`createFile`, `copyUri`, `getAppSpecificStorageUri`, `getFileTypeFromMime`, `isImageType`, `isVideoType`, `isContentType`, `getMimeType`, `getMimeTypeForContent`, `getFileName`, `getFileNameForContent`, `collectUrisFromData`, the response's assets) (image-picker) | `v8.3.1` | `plugins/native-ui/android/java/io/github/xuckless/parallax/nativeui/ImagePickerModule.java` | port | the camera (`launchCamera`, capture codes, its FileProvider, `saveToPhotos`, permissions), `restrictMimeTypes`, resizing and JPEG conversion, dimensions, file size, base64, EXIF and video metadata, the original path, the `ReadableMap` response (an `Asset` list). Changed: `copyUri` throws (a short copy failed silently), a null display name falls back to the last segment, `getAppSpecificStorageUri` reads the name through `getFileNameForContent` (its cursor was never closed) |
