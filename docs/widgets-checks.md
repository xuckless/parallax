# Widget checks (Gate 8)

Gate 8: every widget works by keyboard, touch, mouse and screen reader on every target ([ROADMAP.md](../ROADMAP.md),
Phase 8). One table, [examples/widgets/a11y/expected.json](../examples/widgets/a11y/expected.json), drives two runs
of [examples/widgets](examples-widgets.md):

- **Host** ([checks.rs](../examples/widgets/src/checks.rs), `cargo test -p widgets`): GPUI's test platform plays
  mouse, touchscreen, keyboard and screen reader (patch 0073); every property of every row is checked through
  [crates/a11y-table](../crates/a11y-table/) (shared with hello's table, [examples-a11y.md](examples-a11y.md)). It
  also fails when a widget lacks a row for one of the four input kinds, or a screen has no node rows.
- **Per target** ([widgets-checks.sh](../scripts/widgets-checks.sh) sets up,
  [widgets-checks.py](../scripts/widgets-checks.py) replays): the target's own input tools, the screen reader's API.

## The table

- `nodes`: rows as hello's ([examples-a11y.md](examples-a11y.md#the-expected-tables)): `id`, `role`, `name`,
  `value`, `states` (AccessKit names: `toggled`, `expanded`, `selected`, `live`, …), `actions`, `parent`, or
  `"present": false`. `screen` is the tab whose screen shows it; rows without one show on every screen.
- `checks`: `{widget, input, name, screen, steps, expect, focus}`. `input` is `keyboard`, `mouse`, `touch` or
  `screen-reader`; `steps` run in order on a fresh window with `screen` open; then every `expect` row must hold and,
  if given, `focus` must be on that id. Steps:

| Step | Does |
|---|---|
| `["click", id]` | a left mouse click at the node's centre |
| `["tap", id]` | a finger down and up at the node's centre |
| `["key", "enter"]` | a key pressed and released (GPUI's syntax: `enter`, `space`, `tab`, `shift-tab`, `escape`, `backspace`, `f6`) |
| `["type", "ada"]` | lower-case text typed into the focused control |
| `["settle"]` | wait for running motion to finish (an overlay's close fade): 1 s of frames on the host, 1 s on a target; put it after an input that closes something before asserting `"present": false` |
| `["a11y", id, "Click"]`, `["a11y", id, "SetValue", {"value": "ada"}]`, `["a11y", id, "CustomAction", {"label": "Archive"}]` | a screen reader's AccessKit action (a custom action: AT-SPI action by name, the web's labelled button) |

**Adding a widget is one row per input kind plus its node rows** (and its screen, [examples-widgets.md](examples-widgets.md)).
A new step verb is a row in `STEPS` (checks.rs) and a method on each backend; a new key a row in `KEYS`; a new
role a row per API in `ROLES` (widgets-checks.py, with `<Role>/toggled` where an API names a toggled node apart),
else its rows fail with "add a ROLES row"; a value no run has shown yet is listed as unverified under the table.

## Per target

```sh
scripts/widgets-checks.sh wayland | x11          # Weston headless, Weston's test plugin, AT-SPI (as a11y-checks.sh)
scripts/widgets-checks.sh windows                # touch-inject, UI Automation
scripts/widgets-checks.sh android                # adb input (touchscreen, keyevent, text), uiautomator
scripts/widgets-checks.sh ios                    # macOS: idb (tap, key, text), idb describe-all
scripts/widgets-checks.sh web                    # Playwright (widgets-web.mjs) in Chromium, the semantics DOM
scripts/widgets-checks.sh --browser firefox web popover   # Firefox, only rows whose widget/input/name has "popover"
scripts/widgets-checks.sh --device emulator-5556 android   # that device (an iOS simulator's name or udid for ios)
scripts/widgets-checks.sh --port 8800 web        # web on 8800, Chromium's debugging port 8801
```

Flags come before the target, check filters after it. `--browser` is `chromium` (default), `firefox` or
`firefox-touch`; `--device` defaults to ANDROID_SERIAL or the only device, or the first iPhone simulator; `--port
<base>` moves the local ports so parallel runs don't collide: the web server on `<base>` and Chromium's debugging port
on `<base>+1` (default 8790 and 9240), iOS's idb companion on `<base>` (default 10883).

Each screen's node rows, then each check row, run on a fresh app; a result is polled for up to 10 s, and a tool
call that hangs fails its row after 120 s. Compared per
target: presence, role (`ROLES`), name, a text field's value (a slider's value text on the web), a toggle's state, non-empty bounds, and focus where
the API reports it (AT-SPI, UIA, uiautomator). The web reads values as a screen reader does (an
input's value, a range's `aria-valuetext`, a combo box's content); for a role ARIA gives no value it names the node by
its label and value, as Flutter's web engine ("Upload 0", "Bluetooth On"), and writes a group with no shown
children as text with no role; `NAME_WITH_VALUE` and `LEAF_GROUP_AS_TEXT` in widgets-checks.py accept those. A row a target cannot drive prints `skip` with why: Android and iOS
have no screen-reader steps (TalkBack and VoiceOver are run by ear), Playwright's Firefox page has a mouse or a touchscreen, not
both (with touch on, its mouse reaches no pointer listener), so `firefox` runs the mouse rows and `firefox-touch`
the touch rows; idb sends no chords (`shift-tab`), iOS has no mouse, and Android's `input mouse` sends no button (Flutter's processor reads it as a trackpad pan,
[android-mouse.md](android-mouse.md)), so Android's mouse is left to parallax-android's host tests. uiautomator has no author ids, so Android finds nodes by name (a field, whose label is a hint uiautomator does
not dump, by being the only one of its class, or, with several fields on a screen, by its place in the screen's rows); idb stops at a labelled group, so its frame is probed with
`describe-point`. Every target's SetValue types text, so a slider's numeric SetValue row is the host's only. Logs and failed dumps:
`target/widgets-checks/<target>/` (`web-<browser>/`). Needs: as [a11y-checks.md](a11y-checks.md) (Linux, Windows),
[ios-a11y-checks.md](ios-a11y-checks.md) (idb), [web-text-input.md](web-text-input.md) (Playwright), and
cargo-parallax on PATH.

**macOS** is not automated: the AX API needs Accessibility access, which ssh and CI lack (as
[a11y-checks.md](a11y-checks.md)). Owner checks below.

CI ([ci.md](ci.md)): `linux-touch` runs `wayland` and `x11`, `windows-touch` runs `windows`, `gate5-web` runs
`web` with `--browser chromium`, `firefox` and `firefox-touch`, `gate5-ios` runs `ios`, `gate5-android` runs `android`.

## Owner checks

By ear, per target, on the demo's Buttons and Text field screens (batch 2 adds its screens): Orca (Linux), Narrator
and NVDA (Windows), VoiceOver (macOS, iOS, a real iPad), TalkBack (Android), NVDA or VoiceOver with Chromium and
Firefox (web). For each widget: it is announced with its role, name and state; it activates by the screen reader's
gesture or key; the popover's dialog is announced on open and focus returns to "Details" on Escape; "Saved N
times" is read without moving focus. On macOS also run `scripts/widgets-checks.sh`'s rows by hand with the mouse,
keyboard and a Sidecar touch. On the iPad: touch, a hardware keyboard and VoiceOver.
