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
# Code and patterns from React Native community libraries

Libraries under the [react-native-community](https://github.com/react-native-community) umbrella and close to it,
each MIT with its own licence file here (`LICENSE-<library>`). A port ships that file in the crate carrying it and
adds `MIT` to its licence expression; a pattern row (no code copied) changes neither. Rows follow AGENTS.md porting
rules 4 and 10, one table per library with its pinned tag.

Sync rule: when a library's release changes a source path below, read its diff for fixes worth porting.

## react-native-menu/menu (`LICENSE-menu`)

Pinned tag: `v2.4.0` (`818dd7bdce68ad1c2c4bb09accd0b190dc26efae`).

| Path | Tag | Parallax path | Kind (port / oracle / pattern) | Dropped parts |
| `ios/Shared/RCTMenuItem.swift` (`createUIMenuElement`) | `v2.4.0` | `patches/0131-ios-menu-builder.patch` (`gpui-pre-ios/src/ios/app_menu.rs`) | pattern | everything but the element shape (a menu with subactions, `displayInline` groups, `disabled` attribute, `on` state): images and tint, subtitles, `destructive` / `hidden` / `keepsMenuPresented`, mixed state, `preferredElementSize`, `UIAction` handlers (GPUI's items are `UICommand`s sent to the app delegate). Added: separators as inline groups, key commands from GPUI's keymap |
