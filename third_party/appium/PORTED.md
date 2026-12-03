# Code ported from Appium

Appium's NovaWindows driver ([AutomateThePlanet/appium-novawindows-driver](https://github.com/AutomateThePlanet/appium-novawindows-driver),
npm `appium-novawindows-driver` 1.5.0) is Apache-2.0 (`LICENSE` here). Owner rule (2026-12-03): the Windows widget
checks' input and UI Automation drivers port it instead of hand-written code. Pinned commit:
`9fa30b6164abf54f0314eb519c4bc6224c8ee279`. Every file that ports it gets one row, with what it left out (AGENTS.md
porting rules 3, 4, 10 and 11). Nothing here ships in a published crate (touch-inject and the scripts are dev-only).

Appium's adb client ([appium/appium-adb](https://github.com/appium/appium-adb), Apache-2.0, the same licence text):
the Android checks' reconnect when the emulator drops off adb. Pinned commit: `ba7ad47f5e1187073d520fcec1ace112d5e6f826`.

Sync rule: when the driver or the adb client moves, diff each row's source path between the pinned commit and the new one and port the
fixes.

| Appium path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `lib/winapi/user32.ts` (`charToKeyboardEvents`, printable characters), `lib/winapi/types/scancode.ts` (`N0`-`N9`, `A`-`Z`) | `9fa30b6` | `crates/touch-inject/src/typing.rs` (`type`) | port (TypeScript → Rust) | its special keys (Appium's private-use key characters: `key` sends virtual keys), `forceUnicode` |
| `lib/powershell/elements.ts` (`INVOKE_ELEMENT`, `TOGGLE_ELEMENT`, `EXPAND_ELEMENT`, `COLLAPSE_ELEMENT`, `SELECT_ELEMENT`, `SET_ELEMENT_VALUE`, `SET_ELEMENT_RANGE_VALUE`) | `9fa30b6` | `scripts/a11y-uia.ps1` (`do`'s verbs) | port (the pattern calls) | everything else (sessions, element ids, XPath, caching); which pattern `click` picks is Narrator's default action (Appium leaves that choice to the test) |
| appium-adb `lib/tools/system-calls.ts` (`changeUserPrivileges`'s `retryIfOffline`, `getDevicesWithRetry`, `reconnect`) | `ba7ad47` | `scripts/android-smoke.sh` (the step loop) | port (TypeScript → Bash) | its other retried errors (`protocol fault`, `device not found`, `still connecting`), the device list (one serial), `restartAdb`'s `suppressKillServer` |
