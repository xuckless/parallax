# Native UI on iOS

How [parallax-native-ui](native-ui.md) shows the OS's own UI on iPhone and iPad. Its iOS code is Swift, Objective-C
and Objective-C++ in [plugins/native-ui/ios](../plugins/native-ui/ios/), declared in the crate's
`[package.metadata.parallax.ios]` ([plugins.md](plugins.md)) and linked by `cargo parallax`; a plain `cargo build`
for iOS does not link. Rust ([ios.rs](../plugins/native-ui/src/ios.rs)) calls each presenter with GPUI's `UIView`
and the presentation's token ([pending.rs](../plugins/native-ui/src/pending.rs)); each answers once through a
`parallax_native_ui_answer_*` function ([ParallaxNativeUI.h](../plugins/native-ui/ios/ParallaxNativeUI.h)).

| Item | UIKit | Source (ported as it is, ledgers in third_party/) |
|---|---|---|
| `alert`, `window.prompt` | `UIAlertController` alert | fork patch 0129 (React Native `RCTAlertManager.mm`) |
| `action_sheet` | `UIAlertController` action sheet | React Native `RCTActionSheetManager.mm` |
| `popup_menu`, `.native_context_menu` | `UIEditMenuInteraction` at the press | react-native-menu `RCTMenuItem.swift` (rows), glue `ParallaxMenu.swift` |
| `pick_date` | `UIDatePicker` (calendar for dates, wheels for times) in a half-height sheet | datetimepicker `RNDateTimePicker.m` |
| `share` | `UIActivityViewController` (text, link, files) | `RCTActionSheetManager.mm`, expo-sharing's file rule |
| `pick_images` | `PHPickerViewController`, picks copied to `tmp/parallax-picked/` | react-native-image-picker `ImagePickerManager.mm` |
| `pick_colour` | `UIColorPickerViewController` | glue (`ParallaxColourPicker.m`) |
| `pick_files`, `save_file`, menu bar | document picker, iPad menu bar | fork patches 0130, 0131 |

**Presenting** ([ParallaxPresent.m](../plugins/native-ui/ios/ParallaxPresent.m), React Native's
`RCTPresentedViewController`): from the GPUI window's root controller, then whatever it presents. On an iPad every
controller is a popover pointing at the call's `anchor` (centred with no arrow without one: colour and photos take
none); on a phone each keeps its own style. A dismissal the controller does not report itself (a swipe down, a tap
outside a popover) answers as a cancel. Every answer waits for its dismissal to end (`ParallaxAfterDismissal`), so the
app may present the next item at once; a presentation UIKit refuses (one is still on screen) answers `Os`. A share
that UIKit closes after a backed-out activity, with no later call, answers `Dismissed`. Dates are Gregorian in the
local time zone whatever the person's calendar. The menu bar route is `Native` only on an iPad (`MenuBar` probe).

**Differences from the other targets**, by UIKit's design:

| What | Why |
|---|---|
| Menus draw no check marks and no lifted preview | `UIEditMenuInteraction` is UIKit's only menu at a point from code; `checked` rows show as plain rows |
| The context menu opens on GPUI's long press (or a right click), not UIKit's | `UIContextMenuInteraction` on GPUI's view is cancelled about 250 ms into the press (Wave 21 spike; Wave 22) |
| `pick_colour` answers the colour shown when closed, never `None` | the colour picker has no cancel: closing it finishes |
| An iPad action sheet hides its cancel action; a tap outside chooses it | UIKit's popover rule |

## Checks

Rows with `"backends": ["idb"]` in the [check table](../plugins/native-ui/example/checks/expected.json) run with
`scripts/widgets-checks.sh --app native-ui --device <simulator> ios` ([native-ui-checks.md](native-ui-checks.md)).
The share sheet, colour picker and photo picker are remote views that idb's dump does not show; their runs are
recorded by hand in [gate-9.md](gate-9.md), the photo pick after `xcrun simctl addmedia <udid> <image>`.
