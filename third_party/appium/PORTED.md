# Code ported from Appium

Appium's NovaWindows driver ([AutomateThePlanet/appium-novawindows-driver](https://github.com/AutomateThePlanet/appium-novawindows-driver),
npm `appium-novawindows-driver` 1.5.0) is Apache-2.0 (`LICENSE` here). Owner rule (2026-12-03): the Windows widget
checks' input and UI Automation drivers port it instead of hand-written code. Pinned commit:
`9fa30b6164abf54f0314eb519c4bc6224c8ee279`. Every file that ports it gets one row, with what it left out (AGENTS.md
porting rules 3, 4, 10 and 11). Nothing here ships in a published crate (touch-inject and the scripts are dev-only).

Wave 21 (Phase 9, native OS UI) adds the iOS and Android drivers' alert rules for the checks of
`plugins/native-ui` (owner rule 2026-12-03): appium/WebDriverAgent (BSD-3-Clause, `LICENSE-WEBDRIVERAGENT`) at
`v16.15.3` (`02cb92f0e93c8b021443bcbb8eeb80932c113220`) and appium/appium-uiautomator2-server (Apache-2.0) at
`v10.6.6` (`4a8139161cbb3aad078e36539995eb734297d56e`); appium/appium-mac2-driver (Apache-2.0) is pinned at `v5.2.2`
(`cd3b05be232bb16e8dc121133c66248e6e9f9c3c`) for lane F (Q5).

Appium's adb client ([appium/appium-adb](https://github.com/appium/appium-adb), Apache-2.0, the same licence text):
the Android checks' reconnect when the emulator drops off adb. Pinned commit: `ba7ad47f5e1187073d520fcec1ace112d5e6f826`.

Sync rule: when the driver or the adb client moves, diff each row's source path between the pinned commit and the new one and port the
fixes.

| Appium path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `lib/winapi/user32.ts` (`charToKeyboardEvents`, printable characters), `lib/winapi/types/scancode.ts` (`N0`-`N9`, `A`-`Z`) | `9fa30b6` | `crates/touch-inject/src/typing.rs` (`type`) | port (TypeScript → Rust) | its special keys (Appium's private-use key characters: `key` sends virtual keys), `forceUnicode` |
| `lib/powershell/elements.ts` (`INVOKE_ELEMENT`, `TOGGLE_ELEMENT`, `EXPAND_ELEMENT`, `COLLAPSE_ELEMENT`, `SELECT_ELEMENT`, `SET_ELEMENT_VALUE`, `SET_ELEMENT_RANGE_VALUE`) | `9fa30b6` | `scripts/a11y-uia.ps1` (`do`'s verbs) | port (the pattern calls) | everything else (sessions, element ids, XPath, caching); which pattern `click` picks is Narrator's default action (Appium leaves that choice to the test) |
| `lib/commands/app.ts` (`getWindowHandles`, `setWindow`, `waitForNewWindow`: the desktop root's children, matched by process, handle or name) | `9fa30b6` | `scripts/a11y-uia.ps1` (`os`, `os-do`), `scripts/widgets-checks.py` (`Uia.os_up`, `uia_os_window`) | port (TypeScript → PowerShell, Python) | sessions, element ids, the 20 retries (the `os` step's wait), `SetForegroundWindow`. Added: the locator kinds (`alert:`, `window:`, `menu:`, `menubar:`, `share`); `accept` takes WebDriverAgent's `FBAlert` last-button rule when a dialog has no `IDOK` |
| appium-uiautomator2-server `app/src/main/java/io/appium/uiautomator2/utils/AlertHelpers.java` (the alert title id `.+:id/(alertTitle\|alert_title\|custom)$`, buttons `^android:id/button\d+$`, button1 accepts, button2 dismisses) | `4a81391` | `scripts/widgets-checks.py` (`Android.os_up`, `os_button`, `ALERT_TITLE`, `ALERT_BUTTON`) | port (Java → Python) | UiAutomator's `UiObject2` search (→ `uiautomator dump`, which lists every window), the alert text from `android:id/content`'s children (the table names the title), the `buttonLabel` lookup by exact text only, its exceptions (→ RuntimeError) |
| WebDriverAgent `WebDriverAgentLib/FBAlert.m` (an alert or sheet anywhere on screen, the system app's too; accept = last button and dismiss = first for an alert, reversed for a sheet; a button by label) | `02cb92f` | `scripts/widgets-checks.py` (`Idb.os_alert`, `os_up`, `os_button`) | port (Objective-C → Python) | XCUITest queries (→ idb's `describe-all`, the whole screen), the Safari web-alert path, typing into an alert's text field, notifications and the springboard special cases. Added (Parallax's rules): iOS 26's dump has no Alert element, so an alert is its title text and the buttons under it (`titled`); a `label:` locator and a button by label anywhere on screen (a date picker's Done, an edit menu's row) |
| appium-mac2-driver `WebDriverAgentMac/WebDriverAgentLib/Utilities/FBElementTypeTransformer.m` (the OS UI's element types: Sheet, Dialog, Popover, Menu, Window), `test/functional/interaction-e2e.test.ts` (a menu item found by `title == '…'` in the whole app and clicked), `test/functional/keys-e2e.test.ts` (Escape through `macos: keys` closes OS UI) | `cd3b05b` | `scripts/widgets-checks.py` (`AX_TYPES`, `ax_os_find`, `ax_os_press`, `Ax`), `scripts/a11y-ax.swift` (`os`, `press`, `key`, `click`) | port (Objective-C and TypeScript → Python and Swift) | XCTest and the WebDriver server (→ the AX API straight: XCTest's role mapping as `AX_TYPES` rows), sessions, element caching, predicates and class chains beyond a title match, screenshots and recording. mac2 has no alert endpoints: accept takes WebDriverAgent's FBAlert rule (its row above, the same Appium family) over NSAlert's buttons. Added: `nodes` (the widget table's node shape from AXIdentifier) and the self-test rows `AX_OS_ROWS` |
| appium-adb `lib/tools/system-calls.ts` (`changeUserPrivileges`'s `retryIfOffline`, `getDevicesWithRetry`, `reconnect`) | `ba7ad47` | `scripts/android-smoke.sh` (the step loop) | port (TypeScript → Bash) | its other retried errors (`protocol fault`, `device not found`, `still connecting`), the device list (one serial), `restartAdb`'s `suppressKillServer` |
