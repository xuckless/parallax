# Code and patterns from React Native community libraries

Libraries under the [react-native-community](https://github.com/react-native-community) umbrella and close to it,
each MIT with its own licence file here (`LICENSE-<library>`). A port ships that file in the crate carrying it and
adds `MIT` to its licence expression; a pattern row (no code copied) changes neither. Rows follow AGENTS.md porting
rules 4 and 10, one table per library with its pinned tag.

Sync rule: when a library's release changes a source path below, read its diff for fixes worth porting.

## react-native-menu/menu (`LICENSE-menu`)

Pinned tag: `v2.4.0` (`818dd7bdce68ad1c2c4bb09accd0b190dc26efae`).

| Path | Tag | Parallax path | Kind (port / oracle / pattern) | Dropped parts |
|---|---|---|---|---|
| `ios/Shared/RCTMenuItem.swift` (`createUIMenuElement`) | `v2.4.0` | `patches/0131-ios-menu-builder.patch` (`gpui-pre-ios/src/ios/app_menu.rs`) | pattern | everything but the element shape (a menu with subactions, `displayInline` groups, `disabled` attribute, `on` state): images and tint, subtitles, `destructive` / `hidden` / `keepsMenuPresented`, mixed state, `preferredElementSize`, `UIAction` handlers (GPUI's items are `UICommand`s sent to the app delegate). Added: separators as inline groups, key commands from GPUI's keymap |
