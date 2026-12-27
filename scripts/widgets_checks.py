#!/usr/bin/env python3
"""Gate 8's per-widget checks on one target (docs/widgets-checks.md): replays examples/widgets/a11y/expected.json
against the running widgets demo with the target's own input tools and reads the result back through the target's
screen-reader API. widgets-checks.sh sets the target up (builds, starts the compositor, emulator, simulator or
browser) and runs this; the same table runs on GPUI's test platform in `cargo test -p widgets`
(examples/widgets/src/checks.rs).

Usage: widgets-checks.py [--table <json>] [--ci] <backend> [check…]   backend: atspi, uia, android, idb, web, ax (a BACKENDS row)
       --table: another app's table, e.g. plugins/system/example/checks/expected.json (docs/system-checks.md):
       its rows name an `item` and a `route`, and run only where `routes[item][target]` is that route
       --ci: a CI runner: the checks CI_ROWS names print skip
       widgets-checks.py --test                 run the engine's own rows (STABLE_ROWS) on a fake backend
  check: run only rows whose "widget/input/name" contains it. Each backend reads its setup from the environment
  (the class says which variables). Output: one line per screen and check, `pass`, `FAIL …` or `skip …` (a step the
  target cannot drive); failed dumps land in $WIDGETS_OUT. Exits 1 on any failure.

Per screen: a fresh app, its tab opened, every `nodes` row of that screen (and the shared ones) found and compared.
Per check: a fresh app, its screen opened, its steps performed at the nodes' centres, then its `expect` rows (and
`focus`, where the API reports focus) compared until they match or 10 s pass. Compared: presence, role (through
ROLES), name, a text field's value and a toggle's state; the host test checks everything else.
"""
import json
import os
import re
import shlex
import subprocess
import sys
import time

# How long a `settle` step waits for motion to finish (an overlay's close fade), seconds: as checks.rs's SETTLE.
SETTLE = 1.0
# How long a step looks for its node and waits for it to stop moving, per backend (`api`), seconds: Playwright's
# action timeout, which bounds its retry loop whatever one try costs. A uiautomator or idb read takes seconds, so
# those get room for several reads. To extend: a row per backend.
FIND_SECONDS = {"atspi": 10, "uia": 10, "web": 10, "android": 30, "idb": 30, "ax": 10}
# How long a step waits between two reads, seconds: at least a frame apart, so a moving node reads as moving (a web
# read takes milliseconds; Playwright's check compares two animation frames).
FIND_INTERVAL = 0.5
# How long a `hold` step keeps its finger down, per backend that has one, seconds: past the long-press timeout (GPUI's
# and Flutter's kLongPressTimeout, 500 ms; Android's ViewConfiguration, 400-500 ms, which uiautomator2's longClick
# holds by default), with room for a slow CI frame. To extend: a row for the backend that gains `hold`.
HOLD_SECONDS = {"atspi": 1.0, "uia": 1.0, "android": 1.0, "idb": 1.0, "web": 1.0}
# Why a backend has no method for a pointer verb, printed as the row's `skip` (a missing verb without a row here
# prints "no <verb> on <api>"). To extend: a row naming what the driver lacks.
WHY_NOT = {
    "android": {"right-click": "adb's `input` sends no mouse button (uiautomator2 injects a BUTTON_SECONDARY "
                               "MotionEvent through UiAutomation, which needs its instrumentation server)"},
    "idb": {"right-click": "idb's HID input has no mouse buttons, and XCUITest's rightClick is macOS only"},
    "ax": {"hold": "GPUI's long press comes only from touch; a mouse held down (mac2's press) raises nothing"},
    "web": {"hold": "Playwright's Firefox touchscreen only taps (Chromium holds through CDP)"},
}
# How long a fresh app pauses after its tab opens, before the row's steps, per backend, seconds: where the input call
# returns before the app has drawn its answer. The web's click and tap return once the page has drawn the frame after
# them (widgets-web.mjs `drawn`, Playwright's auto-wait), so it needs none. To extend: a row per backend.
OPENED_SECONDS = {"atspi": 1, "uia": 1, "web": 0, "android": 1, "idb": 1, "ax": 1}
REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EXPECTED = os.path.join(REPO, "examples", "widgets", "a11y", "expected.json")
# Backend → the target name a table's `routes` use (plugins/system/example/checks/expected.json).
TARGETS = {"atspi": "linux", "uia": "windows", "android": "android", "idb": "ios", "web": "web", "ax": "macos"}
# How long an `os` step waits for the OS UI to come up, seconds.
OS_SECONDS = 15
OUT = os.environ.get("WIDGETS_OUT", os.path.join(REPO, "target", "widgets-checks"))
# A failed row's dump file is named after the row, with every character actions/upload-artifact refuses in a path
# (and NTFS in a file name) made a `-`. To extend: add the character.
DUMP_NAME = str.maketrans({c: "-" for c in '/\\:*?"<>|\r\n'})

# AccessKit role (the table's) → the role each API reports for it; "" where the API shows no node for it (its rows
# are skipped there, its children still checked). "<Role>/toggled" is the role for a node of that role with a toggled
# state, where the API names it apart (a toggle button). A role missing for an API fails its rows with "add a ROLES
# row": when a widget brings a new role, add it for every API. Each value was read from a run of the demo on that
# API (CI, an emulator, a simulator), except the ones listed as unverified below the table, taken from the adapter's
# role mapping (accesskit_atspi_common, accesskit_windows, crates/android/src/a11y/node.rs `class_name`,
# crates/ios/src/node.rs traits as idb names them); a run that shows one takes it off that list.
ROLES = {
    "atspi": {
        "AlertDialog": "alert", "Button": "button", "Button/toggled": "toggle button", "CheckBox": "check box",
        "ComboBox": "combo box", "Dialog": "dialog", "EditableComboBox": "combo box", "Grid": "table", "GridCell": "table cell", "Group": "panel",
        "Heading": "heading", "Image": "image", "List": "list", "ListBox": "list box", "ListBoxOption": "list item",
        "ListItem": "list item", "Menu": "menu", "MenuItem": "menu item", "MenuItemCheckBox": "check menu item",
        "MenuItemRadio": "radio menu item", "MenuBar": "menu bar", "MultilineTextInput": "entry", "PasswordInput": "password text",
        "ProgressIndicator": "progress bar", "RadioButton": "radio button", "RadioGroup": "panel",
        "ScrollView": "panel", "Slider": "slider", "SpinButton": "spin button", "Status": "status bar",
        "Switch": "toggle button", "Tab": "page tab", "TabList": "page tab list", "TabPanel": "scroll pane",
        "TextInput": "entry", "Tooltip": "tool tip",
    },
    "uia": {
        "AlertDialog": "Window", "Button": "Button", "CheckBox": "CheckBox", "ComboBox": "ComboBox",
        "Dialog": "Window", "EditableComboBox": "ComboBox", "Grid": "DataGrid", "GridCell": "DataItem", "Group": "Group", "Heading": "Text",
        "Image": "Image", "List": "List", "ListBox": "List", "ListBoxOption": "ListItem", "ListItem": "ListItem",
        "Menu": "Menu", "MenuBar": "MenuBar", "MenuItem": "MenuItem", "MenuItemCheckBox": "CheckBox",
        "MenuItemRadio": "RadioButton", "MultilineTextInput": "Edit", "PasswordInput": "Edit", "ProgressIndicator": "ProgressBar",
        "RadioButton": "RadioButton", "RadioGroup": "Group", "ScrollView": "Pane", "Slider": "Slider",
        "SpinButton": "Spinner", "Status": "StatusBar", "Switch": "Button", "Tab": "TabItem", "TabList": "Tab",
        "TabPanel": "Pane", "TextInput": "Edit", "Tooltip": "ToolTip",
    },
    "android": {
        "AlertDialog": "android.app.Dialog", "Button": "android.widget.Button",
        "Button/toggled": "android.widget.ToggleButton", "CheckBox": "android.widget.CheckBox",
        "ComboBox": "android.widget.Spinner", "Dialog": "android.app.Dialog",
        "EditableComboBox": "android.widget.Spinner", "Grid": "android.widget.GridView",
        "GridCell": "android.view.View", "Group": "android.view.View", "Heading": "android.view.View",
        "Image": "android.widget.ImageView", "List": "android.widget.ListView", "ListBox": "android.widget.ListView",
        "ListBoxOption": "android.view.View", "ListItem": "android.view.View", "Menu": "android.widget.Spinner",
        "MenuBar": "android.view.View",
        "MenuItem": "android.view.MenuItem", "MenuItemCheckBox": "android.view.MenuItem",
        "MenuItemRadio": "android.view.MenuItem", "MultilineTextInput": "android.widget.EditText",
        "PasswordInput": "android.widget.EditText", "ProgressIndicator": "android.widget.ProgressBar",
        "RadioButton": "android.widget.RadioButton", "RadioGroup": "android.widget.RadioGroup",
        "ScrollView": "android.widget.ListView", "Slider": "android.widget.SeekBar", "SpinButton": "android.view.View",
        "Status": "android.view.View", "Switch": "android.widget.ToggleButton", "Tab": "android.view.View",
        "TabList": "android.widget.TabWidget", "TabPanel": "android.view.View", "TextInput": "android.widget.EditText",
        "Tooltip": "android.view.View",
    },
    # idb lists accessibility elements only: a container VoiceOver walks into is "" (not listed), and its type comes
    # from the traits (a button trait is "Button", a toggle "CheckBox", adjustable "Slider").
    "idb": {
        "AlertDialog": "", "Button": "Button", "Button/toggled": "CheckBox", "CheckBox": "CheckBox",
        "ComboBox": "Button", "Dialog": "Group", "EditableComboBox": "TextField", "Grid": "", "GridCell": "Button", "Group": "Group",
        "Heading": "Heading", "Image": "Image", "List": "", "ListBox": "", "ListBoxOption": "Button", "ListItem": "",
        "Menu": "", "MenuBar": "", "MenuItem": "Button", "MenuItemCheckBox": "CheckBox", "MenuItemRadio": "Button",
        "MultilineTextInput": "TextField", "PasswordInput": "TextField", "ProgressIndicator": "GenericElement",
        "RadioButton": "Button", "RadioGroup": "", "ScrollView": "", "Slider": "Slider", "SpinButton": "TextField",
        "Status": "GenericElement", "Switch": "CheckBox", "Tab": "Button", "TabList": "", "TabPanel": "",
        "TextInput": "TextField", "Tooltip": "",
    },
    # accesskit_macos `ns_role` (node.rs): AX roles as the AX API reports them.
    "ax": {
        "AlertDialog": "AXWindow", "Button": "AXButton", "Button/toggled": "AXCheckBox", "CheckBox": "AXCheckBox",
        "ComboBox": "AXPopUpButton", "Dialog": "AXWindow", "EditableComboBox": "AXComboBox", "Grid": "AXTable",
        "GridCell": "AXCell", "Group": "AXGroup", "Heading": "Heading", "Image": "AXImage", "List": "AXList",
        "ListBox": "AXList", "ListBoxOption": "AXStaticText", "ListItem": "AXGroup", "Menu": "AXMenu",
        "MenuBar": "AXMenuBar", "MenuItem": "AXMenuItem", "MenuItemCheckBox": "AXMenuItem",
        "MenuItemRadio": "AXMenuItem", "MultilineTextInput": "AXTextArea", "PasswordInput": "AXTextField",
        "ProgressIndicator": "AXProgressIndicator", "RadioButton": "AXRadioButton", "RadioGroup": "AXRadioGroup",
        "ScrollView": "AXUnknown", "Slider": "AXSlider", "SpinButton": "AXIncrementor", "Status": "AXGroup",
        "Switch": "AXCheckBox", "Tab": "AXRadioButton", "TabList": "AXTabGroup", "TabPanel": "AXGroup",
        "TextInput": "AXTextField", "Tooltip": "AXGroup",
    },
    "web": {
        "AlertDialog": "alertdialog", "Button": "button", "CheckBox": "checkbox", "ComboBox": "combobox",
        "Dialog": "dialog", "EditableComboBox": "combobox", "Grid": "grid", "GridCell": "gridcell", "Group": "group", "Heading": "heading",
        "Image": "img", "List": "list", "ListBox": "listbox", "ListBoxOption": "option", "ListItem": "listitem",
        "Menu": "menu", "MenuBar": "menubar", "MenuItem": "menuitem", "MenuItemCheckBox": "menuitemcheckbox",
        "MenuItemRadio": "menuitemradio", "MultilineTextInput": "textbox", "PasswordInput": "textbox",
        "ProgressIndicator": "progressbar", "RadioButton": "radio", "RadioGroup": "radiogroup", "ScrollView": "group",
        "Slider": "slider", "SpinButton": "slider", "Status": "status", "Switch": "switch", "Tab": "tab",
        "TabList": "tablist", "TabPanel": "tabpanel", "TextInput": "textbox", "Tooltip": "",
    },
}
# Unverified (from the adapter's mapping, no run has shown them yet): every API's EditableComboBox and MenuBar; atspi
# AlertDialog, Menu, MenuItem, MenuItemCheckBox, MenuItemRadio, Tooltip; uia all; android all; idb AlertDialog, Grid,
# List, ListBox, ListBoxOption, ListItem, Menu, MenuItem, MenuItemCheckBox, MenuItemRadio, MultilineTextInput,
# PasswordInput, ProgressIndicator, RadioGroup, ScrollView, TabPanel, Tooltip; ax all; web none.

# APIs whose name for a node with a value ARIA gives no place (a progress bar without a number, a switch row) is its
# label then its value: Flutter's web `computeDomSemanticsLabel` joins them ("Upload 0", "Bluetooth On"); a screen
# reader reads that name, so the row's value is in it. Add an API here when its names carry the value.
NAME_WITH_VALUE = {"web"}
# APIs whose dump leaves some values out (uiautomator dumps no range value: a slider's): a node without one is not
# compared there, and TalkBack's reading of it is an owner check.
VALUES_OF_FIELDS_ONLY = {"android"}
# APIs whose checked state has no "mixed" (uiautomator's `checked` is a bool; UIKit's toggle value is 0 or 1, and
# parallax-ios gives a mixed one 1, node.rs `value_toggled_mixed`): a mixed check box reads as checked.
MIXED_AS_CHECKED = {"android", "idb"}
# APIs that write a labelled group with no children it shows (a skeleton's busy group) as text, and the role they
# give it: Flutter's web `GenericRole` is a "group" only when it has children (no role), and parallax-ios makes a
# labelled leaf with no other trait static text (Flutter's rule, node.rs).
LEAF_GROUP_AS_TEXT = {"web": None, "idb": "StaticText"}
# Nodes an API's adapter does not show yet, with why: their node rows and every check that steps on them or expects
# them present print `skip` there. Each one is a line in docs/known-gaps.md; fix the adapter, then delete both.
KNOWN_GAPS = {}
# Checks whose steps a platform answers differently by design, by check name, with why: they print `skip` there.
PLATFORM_ROWS = {
    "idb": {
        # Some runs' iPad simulator shows a software keyboard after the first tap, which takes the second (CI
        # 47054526547; none in 47048259285; pixl-mac's floats a number pad). WebDriverAgent's dismiss
        # (`fb_dismissKeyboardWithKeyNames`: on an iPad, tap the keyboard's last key) is not ported: no failing
        # run shows which keyboard it was, and a floating pad has no hide key to tap.
        "time-field/touch/tap AM/PM twice": "iPadOS's software keyboard, when the simulator shows one, takes the "
                                            "next tap outside it, which UIKit keeps from the field",
    },
}

# Checks a CI runner's device cannot reach, by API and check name, with why: they print `skip` under `--ci` and run
# everywhere else (an owner's simulator or device). Each needs the failing run's evidence; delete it once CI reaches it.
CI_ROWS = {
    "idb": {
        # CI's iPad Pro 13-inch (M5), iOS 26.4.1: after the swipe down from the top edge and the sweep along the strip
        # (`show_menu_bar`, `os_button`), the top 60 points hold only SpringBoard's DockFolderViewService, no menu bar
        # (runs 47222251838 and 47248386393).
        "app-menus/os/the iPad menu bar (patch 0131): the app menu's New":
            "the CI iPad simulator shows no menu bar to idb (only DockFolderViewService along the top)",
    },
    "android": {
        # With the soft keyboard up inside a sheet, the app's main thread stalls 20–25 s on the CI emulator's software
        # GPU, so the check sees no node; both pass on a GPU emulator (docs/known-flaky.md, runs 48343002962 and
        # 48424994225; red in 13 of 18 essentials android runs).
        "sheet/touch/detents: the close button closes":
            "the soft keyboard in a sheet stalls the CI emulator's software GPU 20–25 s (docs/known-flaky.md)",
        "combobox/touch/tap the field, type, tap an option":
            "the soft keyboard in a sheet stalls the CI emulator's software GPU 20–25 s (docs/known-flaky.md)",
    },
}


def api_role(api, role, states=None):
    """The API's role for a row's AccessKit role (a `/toggled` row first when the row has a toggled state), or None."""
    toggled = f"{role}/toggled"
    return ROLES[api].get(toggled if "toggled" in (states or {}) and toggled in ROLES[api] else role)


def inside(node, outer):
    """Whether `node` lies within `outer`'s bounds: AccessKit gives the platform focus to the focused node's active
    descendant (a list's active row, accesskit_consumer `focus_id`), which is what the screen reader reads, so a
    focus row naming the list holds on its row. Dumps without parents (uiautomator) place it by bounds."""
    if not node or not outer or not node.get("bounds") or not outer.get("bounds"):
        return False
    x, y, w, h = node["bounds"]
    ox, oy, ow, oh = outer["bounds"]
    return ox <= x and oy <= y and x + w <= ox + ow and y + h <= oy + oh


def same_name(api, found, expected):
    """Whether `found` is the row's name, or, where the API joins a value to it, the name and then a value."""
    return found == expected or (api in NAME_WITH_VALUE and found.startswith(expected + " "))


def value_in_name(api, node, name, value):
    """Whether the API shows no value for the node but joins it to its name (NAME_WITH_VALUE)."""
    return api in NAME_WITH_VALUE and node.get("value") is None and node.get("name") == f"{name} {value}"


# Key (GPUI's keystroke syntax, as the table writes it) → each tool's name or codes for it: Playwright's key name,
# Linux evdev codes (Weston's test plugin), Android key codes (`input keyevent` / `keycombination`), USB HID usages
# (idb), Windows virtual keys (touch-inject) and macOS virtual key codes (kVK_*, a11y-ax.swift `key`); a chord lists modifiers first. A tool without the key skips the row.
# To add a key, add a row.
KEYS = {
    "enter": {"web": "Enter", "evdev": [28], "android": ["KEYCODE_ENTER"], "hid": [40], "vk": [13], "mac": [36]},
    "down": {"web": "ArrowDown", "evdev": [108], "android": ["KEYCODE_DPAD_DOWN"], "hid": [81], "vk": [40], "mac": [125]},
    "up": {"web": "ArrowUp", "evdev": [103], "android": ["KEYCODE_DPAD_UP"], "hid": [82], "vk": [38], "mac": [126]},
    "right": {"web": "ArrowRight", "evdev": [106], "android": ["KEYCODE_DPAD_RIGHT"], "hid": [79], "vk": [39], "mac": [124]},
    "left": {"web": "ArrowLeft", "evdev": [105], "android": ["KEYCODE_DPAD_LEFT"], "hid": [80], "vk": [37], "mac": [123]},
    "home": {"web": "Home", "evdev": [102], "android": ["KEYCODE_MOVE_HOME"], "hid": [74], "vk": [36], "mac": [115]},
    "end": {"web": "End", "evdev": [107], "android": ["KEYCODE_MOVE_END"], "hid": [77], "vk": [35], "mac": [119]},
    "pagedown": {"web": "PageDown", "evdev": [109], "android": ["KEYCODE_PAGE_DOWN"], "hid": [78], "vk": [34], "mac": [121]},
    "pageup": {"web": "PageUp", "evdev": [104], "android": ["KEYCODE_PAGE_UP"], "hid": [75], "vk": [33], "mac": [116]},
    "space": {"web": " ", "evdev": [57], "android": ["KEYCODE_SPACE"], "hid": [44], "vk": [32], "mac": [49]},
    "tab": {"web": "Tab", "evdev": [15], "android": ["KEYCODE_TAB"], "hid": [43], "vk": [9], "mac": [48]},
    "shift-tab": {"web": "Shift+Tab", "evdev": [42, 15], "android": ["KEYCODE_SHIFT_LEFT", "KEYCODE_TAB"],
                  "vk": [16, 9], "mac": [56, 48]},
    "escape": {"web": "Escape", "evdev": [1], "android": ["KEYCODE_ESCAPE"], "hid": [41], "vk": [27], "mac": [53]},
    "backspace": {"web": "Backspace", "evdev": [14], "android": ["KEYCODE_DEL"], "hid": [42], "vk": [8], "mac": [51]},
    "alt-down": {"web": "Alt+ArrowDown", "evdev": [56, 108], "android": ["KEYCODE_ALT_LEFT", "KEYCODE_DPAD_DOWN"],
                 "vk": [18, 40], "mac": [58, 125]},
    "f5": {"web": "F5", "evdev": [63], "android": ["KEYCODE_F5"], "hid": [62], "vk": [116], "mac": [96]},
    "shift-f10": {"web": "Shift+F10", "evdev": [42, 68], "android": ["KEYCODE_SHIFT_LEFT", "KEYCODE_F10"],
                  "vk": [16, 121], "mac": [56, 109]},
    "f6": {"web": "F6", "evdev": [64], "android": ["KEYCODE_F6"], "hid": [63], "vk": [117], "mac": [97]},
}
# Lower-case letters' and digits' evdev codes (QWERTY rows), for typing through Weston: the table types lower-case
# text and numbers. A character without a code fails its row.
EVDEV_CHARS = {char: row + i for keys, row in [("1234567890", 2), ("qwertyuiop", 16), ("asdfghjkl", 30),
                                                ("zxcvbnm", 44)]
               for i, char in enumerate(keys)} | {" ": 57}
# Characters typed with Shift held (US layout), their key's evdev code. Add a character as a row.
EVDEV_SHIFTED = {"@": 3}
# How long one tool call may take, seconds: a hung tool (a UI Automation call into a busy app) fails its row instead
# of the run.
TOOL_TIMEOUT = 120


def run(command, **kwargs):
    """A tool's stdout; a failing or hung tool raises with its stderr."""
    try:
        # UTF-8 whatever the console's code page (a Windows file dialog's names are not cp1252).
        done = subprocess.run(command, capture_output=True, text=True, encoding="utf-8", errors="replace",
                              timeout=TOOL_TIMEOUT, **kwargs)
    except subprocess.TimeoutExpired:
        raise RuntimeError(f"{shlex.join(command)}: no answer in {TOOL_TIMEOUT} s") from None
    if done.returncode != 0:
        raise RuntimeError(f"{shlex.join(command)}: {done.stderr.strip() or done.stdout.strip()}")
    return done.stdout


def env_list(name):
    return shlex.split(os.environ.get(name, ""))


class Atspi:
    """Wayland and X11 in Weston's headless backend (widgets-checks.sh starts it, the AT-SPI bus and registry):
    WIDGETS_BIN the demo's binary, WIDGETS_APP_ENV its display variables, WESTON_ENV Weston's socket for
    weston-touch.py. Bounds are window px = Weston's logical px (kiosk shell, scale 1)."""
    api, open_verb = "atspi", "click"
    keys = "evdev"
    # The demo's command-line arguments (looks-checks.py: `--look`, `--appearance`).
    args = []
    # No SetValue: AccessKit's AT-SPI adapter has no EditableText interface (Orca edits by typing).
    a11y_verbs = {"Click": lambda data: "click", "CustomAction": lambda data: f"action={data['label']}"}

    def __init__(self):
        self.app = None

    def launch(self):
        env = dict(os.environ)
        env.update(dict(item.split("=", 1) for item in env_list("WIDGETS_APP_ENV")))
        for name in ("WAYLAND_DISPLAY", "DISPLAY"):
            if name not in dict(item.split("=", 1) for item in env_list("WIDGETS_APP_ENV")):
                env.pop(name, None)
        # A fresh app, fresh portal requests: an `os` step sees only this row's.
        if os.environ.get("PORTAL_MOCK_DIR"):
            for name in ("requests.jsonl", "answer"):
                try:
                    os.remove(os.path.join(os.environ["PORTAL_MOCK_DIR"], name))
                except FileNotFoundError:
                    pass
        log = open(os.path.join(OUT, "app.log"), "a")
        self.app = subprocess.Popen([os.environ["WIDGETS_BIN"], *self.args], env=env, stderr=log, stdout=log)

    def stop(self):
        if self.app:
            self.app.kill()
            self.app.wait()

    def capture_command(self):
        """Weston's screenshooter (WESTON_SCREENSHOOTER, set by widgets-checks.sh) writes the output to
        XDG_PICTURES_DIR, a new file per shot; the shot is the newest one on stdout."""
        script = 'd=$1 s=$2; shift 2; mkdir -p "$d" && env "$@" XDG_PICTURES_DIR="$d" "$s" >/dev/null && ' \
                 'cat "$(ls -t "$d"/*.png | head -n 1)"'
        return ["sh", "-c", script, "sh", os.path.join(OUT, "shooter"), os.environ["WESTON_SCREENSHOOTER"],
                *env_list("WESTON_ENV")]

    def nodes(self, _ids):
        return json.loads(run([sys.executable, "-I", os.path.join(REPO, "scripts", "a11y-atspi.py"), "nodes",
                               str(self.app.pid)]))

    def input(self, *frames):
        env = dict(os.environ)
        env.update(dict(item.split("=", 1) for item in env_list("WESTON_ENV")))
        run([sys.executable, "-I", os.path.join(REPO, "scripts", "weston-touch.py"), *frames], env=env)

    def click(self, x, y):
        self.input(f"50 pointer:{x}:{y}", "50 button:down", "50 button:up")

    def right_click(self, x, y):
        self.input(f"50 pointer:{x}:{y}", "50 button:down:right", "50 button:up:right")

    def tap(self, x, y):
        self.input(f"50 0:{x}:{y}", "50 0:up")

    def hold(self, x, y):
        self.input(f"{int(HOLD_SECONDS[self.api] * 1000)} 0:{x}:{y}", "50 0:up")

    def key(self, name):
        codes = KEYS[name][self.keys]
        self.input(*[f"20 key:{code}:down" for code in codes], *[f"20 key:{code}:up" for code in reversed(codes)])

    def type(self, text):
        missing = sorted(set(text) - set(EVDEV_CHARS) - set(EVDEV_SHIFTED))
        if missing:
            raise RuntimeError(f"type: no evdev code for {missing}: add it to EVDEV_CHARS or EVDEV_SHIFTED")
        shift = 42
        frames = []
        for c in text:
            code = EVDEV_CHARS.get(c, EVDEV_SHIFTED.get(c))
            held = [shift] if c in EVDEV_SHIFTED else []
            frames += [f"20 key:{k}:down" for k in [*held, code]] + [f"20 key:{k}:up" for k in [code, *held]]
        self.input(*frames)

    def a11y(self, node, action, data):
        run([sys.executable, "-I", os.path.join(REPO, "scripts", "a11y-atspi.py"), "do", str(self.app.pid),
             node["id"], self.a11y_verbs[action](data)])

    def os_up(self, locator):
        """Linux's only OS UI is the desktop portal: `portal:<Method>[:<filter name>]` is up once the mock
        (portal-mock.py in PORTAL_MOCK_DIR) has a request for that method, with that filter when named."""
        kind, method, *named = locator.split(":", 2)
        if kind != "portal":
            raise RuntimeError(f"os: no {kind} UI on Linux")
        log = os.path.join(os.environ["PORTAL_MOCK_DIR"], "requests.jsonl")
        requests = [json.loads(line) for line in open(log)] if os.path.exists(log) else []
        return any(r["method"] == method and (not named or named[0] in [f[0] for f in r["options"].get("filters", [])])
                   for r in requests)

    def os_button(self, which):
        if which not in ("accept", "dismiss"):
            raise RuntimeError(f"os-button: the portal mock answers accept or dismiss, not {which!r}")
        with open(os.path.join(os.environ["PORTAL_MOCK_DIR"], "answer"), "w") as answer:
            answer.write(which)


class Uia:
    """Windows (Git Bash): WIDGETS_BIN the demo's .exe and TOUCH_INJECT the tool's (Windows paths). touch-inject
    launches, raises and drives the window in its client area's logical px; UI Automation reports physical px on
    screen, moved here to the client area (touch-inject's `client-origin`) and divided by the window's scale."""
    api, open_verb = "uia", "click"
    keys = "vk"
    a11y_verbs = {"Click": lambda data: "click", "SetValue": lambda data: f"set-text={data['value']}"}
    # The checks never scroll: a client area as tall as the longest screen (the Lists screen ends near 950 px), on
    # the 1920 × 1080 display widgets-checks.sh sets, shows every row (as Weston's 1200 px output).
    size = ("420", "1000")
    args = []

    def __init__(self):
        self.pid, self.scale, self.origin = None, 1.0, [0.0, 0.0]
        # The OS window the last `os` step found (a dialog, a popup menu, the main window for its menu bar).
        self.os_target = None

    def inject(self, *args):
        return run([os.environ["TOUCH_INJECT"], *args])

    def launch(self):
        self.inject("park")
        # The app inherits touch-inject's handles, so the pid comes through a file, never a pipe: reading a pipe
        # waits for the app to exit (as a11y-checks.sh, crates/touch-inject's `launch`).
        pid = os.path.join(OUT, "pid")
        with open(pid, "w") as out, open(os.path.join(OUT, "launch.log"), "w") as err:
            subprocess.run([os.environ["TOUCH_INJECT"], "launch", os.environ["WIDGETS_BIN"],
                            os.path.join(OUT, "app.log"), *self.args], stdout=out, stderr=err, timeout=TOOL_TIMEOUT,
                           check=True)
        with open(pid) as out:
            self.pid = out.read().strip()
        time.sleep(2)
        self.inject(self.pid, "raise")
        self.inject(self.pid, "place", *self.size)
        self.scale = float(self.inject(self.pid, "scale"))
        self.origin = [float(v) for v in self.inject(self.pid, "client-origin").split()]

    def stop(self):
        if self.pid:
            subprocess.run(["taskkill", "/F", "/PID", self.pid], capture_output=True)

    def uia(self, *args):
        return run(["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
                    os.path.join(REPO, "scripts", "a11y-uia.ps1"), *args])

    def nodes(self, _ids):
        found = json.loads(self.uia("nodes", self.pid) or "[]")
        # UI Automation's bounds are on screen; the clicks and taps are in the client area's logical px.
        (ox, oy) = self.origin
        for node in found:
            if node.get("bounds"):
                x, y, w, h = node["bounds"]
                node["bounds"] = [(x - ox) / self.scale, (y - oy) / self.scale, w / self.scale, h / self.scale]
        return found

    def click(self, x, y):
        self.inject(self.pid, "click", str(x), str(y))

    def right_click(self, x, y):
        self.inject(self.pid, "right-click", str(x), str(y))

    def tap(self, x, y):
        self.inject(self.pid, "touch", f"50 0:{x}:{y}", "0 0:up")

    def hold(self, x, y):
        """A touch held still, then lifted: the W3C actions' down, pause, up that NovaWindows plays
        (lib/commands/actions.ts), on touch-inject's touch frames, as NovaWindows rejects a touch pointer."""
        self.inject(self.pid, "touch", f"{int(HOLD_SECONDS[self.api] * 1000)} 0:{x}:{y}", "0 0:up")

    def key(self, name):
        self.inject(self.pid, "key", *map(str, KEYS[name][self.keys]))

    def type(self, text):
        self.inject(self.pid, "type", text)

    def a11y(self, node, action, data):
        self.uia("do", self.pid, node["id"], self.a11y_verbs[action](data))

    def os_up(self, locator):
        """The desktop's top-level windows (a11y-uia.ps1 `os`, searched from the root as Appium's NovaWindows driver
        does) hold the one `locator` names (uia_os_window)."""
        self.os_seen = json.loads(self.uia("os", self.pid) or "[]")
        self.os_target = uia_os_window(self.os_seen, locator)
        return self.os_target is not None

    def click_screen(self, bounds):
        """A click at the centre of `bounds` (physical px on screen) after a move there: a menu ignores a click on the
        row it opened under until the pointer has moved onto it (CI run 47090508185). The client area's origin is read
        again: a menu bar put on after launch moves it."""
        x, y, w, h = bounds
        ox, oy = (float(v) for v in self.inject(self.pid, "client-origin").split())
        at = (str((x + w / 2 - ox) / self.scale), str((y + h / 2 - oy) / self.scale))
        self.inject(self.pid, "move", *at)
        time.sleep(0.3)
        self.inject(self.pid, "click", *at)

    def os_describe(self):
        """The top-level windows the last `os` step saw, for its failure."""
        return f"top-level windows (class, name, foreground): {[(w['class'], w['name'], w.get('foreground')) for w in getattr(self, 'os_seen', [])]}"

    def evidence(self):
        """A failed row's dump gets the last `os` step's windows with their elements and the app's log."""
        try:
            with open(os.path.join(OUT, "app.log"), encoding="utf-8", errors="replace") as log:
                app_log = log.read()[-4000:]
        except OSError:
            app_log = None
        return {"os": getattr(self, "os_seen", None), "app_log": app_log}

    def os_button(self, which):
        """`dismiss` is Escape (every Win32 dialog, menu and the share window close on it). `accept`: a file dialog
        gets a path typed into its name box (focused when it opens: Open's a file it writes, Save As's one it removes
        first) and Enter; a TaskDialog its last button (WebDriverAgent's FBAlert rule, as on iOS); any other dialog
        OK. `#rrggbb` types ChooseColor's red, green and blue, then OK. A label clicks that menu row (its rectangle
        from Win32), opens that menu bar item from the keyboard, or presses that TaskDialog button or element."""
        target = self.os_target
        if target is None:
            raise RuntimeError("os-button: no OS window found by an `os` step first")
        if which == "dismiss":
            return self.key("escape")
        items = target["items"]
        ids = {item.get("id") for item in items}
        hwnd = str(target["hwnd"])
        tasks = [i for i in items if (i.get("id") or "").startswith(UIA_TASK_BUTTON)]

        def win(verb):
            self.uia("win", self.pid, "dialog", verb, hwnd)

        def task_button(item):
            win(f"task-button={item['id'][len(UIA_TASK_BUTTON):]}")

        if which == "accept":
            box = next((name for box, name in UIA_FILE_NAME_BOXES if box in ids), None)
            if box is not None:
                path = os.path.join(OUT, box)
                if box == UIA_FILE_NAME_BOXES[0][1]:
                    with open(path, "w") as picked:
                        picked.write("picked by widgets-checks.py\n")
                elif os.path.exists(path):
                    os.remove(path)
                self.type(path.replace("/", "\\"))
                return self.key("enter")
            if tasks:
                return task_button(tasks[-1])
            return win(f"command={UIA_OK}")
        if len(which) == 7 and which.startswith("#"):
            # Typed as a person does: ChooseColor reads its boxes as they are typed into.
            for box, hex_pair in zip(UIA_RGB_BOXES, (which[1:3], which[3:5], which[5:7])):
                field = next((i for i in items if i.get("id") == box and i.get("bounds")), None)
                if field is None:
                    raise RuntimeError(f"os-button: no colour box {box} in {target['name']!r}")
                self.click_screen(field["bounds"])
                self.key("end")
                for _ in range(3):
                    self.key("backspace")
                self.type(str(int(hex_pair, 16)))
            return win(f"command={UIA_OK}")
        rows = [i for i in items if i["role"] == "MenuItem" and i.get("bounds")]
        if which.startswith("click:"):
            # NovaWindows' `click`: the pointer onto the element's rectangle centre, then a left press and release
            # (SendInput), so the window gets the press a person's mouse makes (a menu bar's: WM_NCLBUTTONDOWN).
            row = next((i for i in rows if i.get("name") == which[len("click:"):]), None)
            if row is None:
                raise RuntimeError(f"os-button: no {which[len('click:'):]!r} with a rectangle in {target['name']!r}")
            return self.click_screen(row["bounds"])
        row = next((i for i in rows if i.get("name") == which), None)
        if row is not None and target["class"] != "#32768":
            # A menu bar item opens from the keyboard, as Alt or F10 and the arrows do (a person's way to it that
            # needs no rectangle).
            win("key-menu=0")
            time.sleep(0.3)
            for _ in range(rows.index(row)):
                self.key("right")
            return self.key("down")
        if row is not None:
            return self.click_screen(row["bounds"])
        task = next((i for i in tasks if i.get("name") == which), None)
        if task is not None:
            return task_button(task)
        self.uia("os-do", self.pid, which, "click", hwnd)


# Win32 dialog control ids the Windows OS rows use (winuser.h, colordlg.h, the common file dialogs' name boxes). To
# extend: a constant.
UIA_OK = "1"  # IDOK
# A file dialog by its name box's id → the file `accept` types: Open's (cmb13 = 1148) first, it also has a 1001 (the
# address bar); Save As's (edt1 = 1001).
UIA_FILE_NAME_BOXES = [("1148", "picked.txt"), ("1001", "saved.txt")]
# A TaskDialog's buttons are DirectUI elements with this AutomationId prefix and their button id after it.
UIA_TASK_BUTTON = "CommandButton_"
UIA_RGB_BOXES = ("706", "707", "708")  # COLOR_RED, COLOR_GREEN, COLOR_BLUE


def uia_os_window(windows, locator):
    """The top-level window (a11y-uia.ps1 `os` rows) that `locator` names, or None:
    `alert:<text>` a dialog of the app showing <text> (a TaskDialog); `window:<name>[:<text>]` a window of that name,
    of the app showing <text> when named (a file dialog's type filter); `menu:<label>` a popup menu (`#32768`) of the
    app with that row; `menubar:<label>` the app's main window with that menu bar item. The main window is the one holding the example's status node."""
    kind, _, rest = locator.partition(":")

    def shows(window, text):
        return any(text in (item.get("name"), item.get("value")) for item in window["items"])

    def main(window):
        return any(item.get("id") == "system-status" for item in window["items"])

    mine = [w for w in windows if w["mine"]]
    if kind == "alert":
        found = [w for w in mine if not main(w) and shows(w, rest)]
    elif kind == "window":
        name, _, text = rest.partition(":")
        found = [w for w in windows if w["name"] == name and (not text or shows(w, text))]
    elif kind == "menu":
        found = [w for w in mine if w["class"] == "#32768" and shows(w, rest)]
    elif kind == "menubar":
        found = [w for w in mine if main(w) and any(i["role"] == "MenuItem" and i.get("name") == rest
                                                     for i in w["items"])]
    else:
        raise RuntimeError(f"os: no {kind} locator on Windows")
    return found[0] if found else None


# appium-adb lib/tools/keyboard-commands.ts `inputText` @ afeb7e91f6e78b59d1dae5d1da9fea7115777059 (Apache-2.0, see
# third_party/appium/PORTED.md): the device shell's special characters escaped, a space as `%s` (`input text` reads
# its argument as one word), the whole in '' quotes.
ADB_INPUT_ESCAPE = re.compile(r"""[()<>|;&*\\~^"'$`]""")


def adb_input_text(text):
    """The argument `adb shell input text` types `text` from."""
    return "''" + ADB_INPUT_ESCAPE.sub(lambda m: "\\" + m.group(0), text).replace(" ", "%s") + "''"


class Android:
    """An Android emulator with the demo installed: ANDROID_SERIAL, WIDGETS_COMPONENT (package/activity), ADB.
    Nodes are found by resource id, which parallax-android sets to the author id (Flutter's identifier). A node's
    content description is its name and its text its value; a field's or spin button's label is its hint, which
    uiautomator does not dump (TalkBack reads it): no name, not compared. Bounds and input are device px. No mouse steps:
    `input mouse` sends no button, which Flutter's processor reads as a trackpad pan (android-mouse.md); no
    screen-reader steps: TalkBack runs by ear (docs/widgets-checks.md#owner-checks)."""
    api, open_verb = "android", "tap"
    keys = "android"
    a11y_verbs = {}
    # `am start` arguments after the component (a reference app's `--es appearance dark`); the demo takes none.
    args = []

    def adb(self, *args):
        return run([os.environ.get("ADB", "adb"), "-s", os.environ["ANDROID_SERIAL"], *args])

    def launch(self):
        # appium-adb lib/logcat.js @ afeb7e91f6e78b59d1dae5d1da9fea7115777059 (Apache-2.0, third_party/appium/PORTED.md):
        # the device log cleared at start (`clearDeviceLogsOnStart`), so a failed row's dump holds this launch's only.
        self.adb("logcat", "-c")
        self.adb("shell", "am", "start", "-S", "-W", "-n", os.environ["WIDGETS_COMPONENT"], *self.args)

    def evidence(self):
        """A failed row's dump gets the device log since the launch, as appium-adb's logcat reads it (`-v threadtime`):
        an app that died or restarted mid-row shows there (CI run 47261206645's sheet row ended on the first tab)."""
        # The last lines alone lose a slow launch: the app's own lines, the starts, exits and crashes are read whole. The
        # focused window and the raw tree say what covers an app that shows no node (an "isn't responding" dialog).
        reads = {
            "logcat": ["logcat", "-d", "-v", "threadtime", "-t", "800"],
            "app": ["logcat", "-d", "-v", "threadtime", "-b", "main,system,crash", "-s", "parallax:V", "ActivityManager:I",
                    "ActivityTaskManager:I", "AndroidRuntime:E", "DEBUG:V", "libc:F", "Zygote:I"],
            "focus": ["shell", "dumpsys window | grep -E 'mCurrentFocus|mFocusedApp'"],
            "tree": ["exec-out", "uiautomator", "dump", "/dev/tty"],
        }
        found = {}
        for name, command in reads.items():
            try:
                found[name] = self.adb(*command)
            except RuntimeError as error:  # the dump must not fail the report
                found[name] = f"unread: {error}"
        return found

    def capture_command(self):
        return [os.environ.get("ADB", "adb"), "-s", os.environ["ANDROID_SERIAL"], "exec-out", "screencap", "-p"]

    def stop(self):
        self.adb("shell", "am", "force-stop", os.environ["WIDGETS_COMPONENT"].split("/")[0])

    def nodes(self, _ids):
        import html
        import re
        package = os.environ["WIDGETS_COMPONENT"].split("/")[0]
        found = []
        for match in re.finditer(r"<node [^>]*>", self.adb("exec-out", "uiautomator", "dump", "/dev/tty")):
            # XML attribute values: entities (a field's line break is `&#10;`) decoded.
            attrs = {key: html.unescape(value) for key, value in re.findall(r'([a-z-]+)="([^"]*)"', match.group(0))}
            if attrs.get("package") != package:
                continue
            left, top, right, bottom = map(int, re.findall(r"-?\d+", attrs["bounds"]))
            found.append({
                "id": attrs.get("resource-id") or None,
                "role": attrs.get("class"),
                "name": attrs.get("content-desc") or None,
                "value": attrs.get("text") or None,
                "toggled": attrs.get("checked") == "true" if attrs.get("checkable") == "true" else None,
                "focused": attrs.get("focused") == "true",
                "bounds": [left, top, right - left, bottom - top],
            })
        return found

    def tap(self, x, y):
        self.adb("shell", "input", "touchscreen", "tap", str(int(x)), str(int(y)))

    # appium-uiautomator2-server's AlertHelpers.java @ 4a8139161cbb3aad078e36539995eb734297d56e (Apache-2.0,
    # third_party/appium/PORTED.md): an alert is a window holding a title node, its buttons `android:id/button<n>`
    # (button1 the positive one, button2 the negative). Over `uiautomator dump`, which lists every window.
    ALERT_TITLE = r".+:id/(alertTitle|alert_title|custom)$"
    ALERT_BUTTON = r"^android:id/button\d+$"

    def os_nodes(self):
        import html
        import re
        found = []
        for match in re.finditer(r"<node [^>]*>", self.adb("exec-out", "uiautomator", "dump", "/dev/tty")):
            attrs = {key: html.unescape(value) for key, value in re.findall(r'([a-z-]+)="([^"]*)"', match.group(0))}
            left, top, right, bottom = map(int, re.findall(r"-?\d+", attrs["bounds"]))
            found.append({"id": attrs.get("resource-id", ""), "text": attrs.get("text", ""),
                          "package": attrs.get("package", ""), "bounds": [left, top, right - left, bottom - top]})
        return found

    def os_up(self, locator):
        """`alert:<title>`: an alert whose title node (AlertHelpers' rule) reads <title>; `package:<name>`: a window
        of another app (DocumentsUI, the chooser); `id:<resource-id>`: a node with that id (the date picker's
        `android:id/datePicker`); `text:<text>`: a node reading <text> (a popup menu's row)."""
        import re
        kind, _, wanted = locator.partition(":")
        nodes = self.os_nodes()
        if kind == "alert":
            return any(re.match(self.ALERT_TITLE, n["id"]) and n["text"] == wanted for n in nodes)
        if kind == "package":
            return any(n["package"] == wanted for n in nodes)
        if kind == "id":
            return any(n["id"] == wanted for n in nodes)
        if kind == "text":
            return any(n["text"] == wanted for n in nodes)
        raise RuntimeError(f"os: no {kind} locator on Android")

    def os_button(self, which):
        """`accept` / `dismiss`: AlertHelpers' button1 / button2; `id:<resource-id>`: the first node with that id (a
        photo picker's thumbnail); else a button labelled `which`, then any node reading it (a list or menu row, a
        file in DocumentsUI, a day). `a | b` tries each in turn (pickers differ per API level). Read again until it
        shows, for OS_SECONDS: a picker's window is up before its list loads."""
        import re
        end = time.time() + OS_SECONDS
        while True:
            nodes = self.os_nodes()
            buttons = {n["id"]: n for n in nodes if re.match(self.ALERT_BUTTON, n["id"])}
            # Buttons read in any case: Android 9's dialog buttons are all caps (textAllCaps), as uiautomator reports.
            by_label = {n["text"].casefold(): n for n in buttons.values()}
            for option in which.split(" | "):
                kind, _, wanted = option.partition(":")
                node = ({"accept": buttons.get("android:id/button1"),
                         "dismiss": buttons.get("android:id/button2")}.get(option)
                        or by_label.get(option.casefold())
                        or (next((n for n in nodes if n["id"] == wanted), None) if kind == "id" else None)
                        or next((n for n in nodes if n["text"] == option), None))
                if node is not None:
                    x, y, w, h = node["bounds"]
                    return self.tap(x + w / 2, y + h / 2)
            if time.time() > end:
                raise RuntimeError(f"os-button: no {which!r} (buttons {sorted(by_label)})")
            time.sleep(FIND_INTERVAL)

    def hold(self, x, y):
        """A long press: uiautomator2's GestureController.longClick (a pointer paused at the point for the duration,
        third_party/appium/PORTED.md) as `input swipe` that stays put."""
        self.adb("shell", "input", "touchscreen", "swipe", *(str(int(v)) for v in (x, y, x, y)),
                 str(int(HOLD_SECONDS[self.api] * 1000)))

    def back(self):
        self.adb("shell", "input", "keyevent", "KEYCODE_BACK")

    def key(self, name):
        codes = KEYS[name][self.keys]
        self.adb("shell", "input", *(["keycombination"] if len(codes) > 1 else ["keyevent"]), *codes)

    def type(self, text):
        # One `input text` types the whole run as one batch of key events: a type-ahead's letters and spaces land
        # inside its search window, which separate adb calls (each 0.3-1 s) overrun.
        if text:
            self.adb("shell", "input", "text", adb_input_text(text))


class Idb:
    """An iOS simulator through idb, on the Mac running it: IOS_UDID, WIDGETS_BUNDLE, IDB (the client's command line,
    e.g. its venv's `idb`). Bounds and input are points. idb sends no chords and has no screen-reader steps
    (VoiceOver runs by ear). idb's accessibility dump lists a labelled group but not what is inside it (it stops at an
    accessibility element, where VoiceOver walks in); its view tree (`--api axbridge`) walks into groups but names
    types its own way. So every node the dump leaves out is found in the tree and read with `describe-point` at its
    centre or, when a child covers that, just inside a corner. A node on screen that none of those reach is a
    container (a group of avatars, a sheet: iOS hit-tests elements only), read from the tree as a group, or, with no
    children, a leaf a sibling with its frame covers (a colour area's two sliders: the hit test answers the last),
    typed from its traits (`COVERED_TYPES`). Each
    `describe-point` costs up to a second on CI, so only the nodes the caller asks for (`ids`) are read that way; the
    other backends dump every node at once and ignore `ids`."""
    api, open_verb = "idb", "tap"
    keys = "hid"
    a11y_verbs = {}
    # The demo's launch arguments (`simctl launch` passes them on as its command line).
    args = []
    # Where a node is read, as fractions of its frame: its centre, then just inside its corners (a dialog's padding
    # around its children). Add a point when a container's children cover all of these.
    POINTS = ((0.5, 0.5), (0.02, 0.02), (0.98, 0.02), (0.02, 0.98), (0.98, 0.98))
    # A covered leaf's trait → the type describe-all gives an element with it (the tree names the adapter's class
    # instead), first match wins; one with none keeps the tree's type, so its row fails until a row is added here.
    COVERED_TYPES = (("Adjustable", "Slider"),)

    def __init__(self):
        # The route variant a table's `routes` may name, read where the web reads its engine: `ios-ipad` on an iPad
        # (system's `MenuBar` probe), from the simulator's device type.
        devices = json.loads(run(["xcrun", "simctl", "list", "devices", "--json"]))["devices"].values()
        kind = next((d.get("deviceTypeIdentifier", "") for ds in devices for d in ds
                     if d["udid"] == os.environ["IOS_UDID"]), "")
        self.browser = "ipad" if ".iPad" in kind else None
    # The words idb ends an error with when the read may be run again (FBSimulatorAX AccessibilityError.swift: the
    # accessibility service did not answer in time, or SpringBoard just restarted; "Retrying is safe").
    RETRY_READ = "retry the read"

    def idb(self, *args):
        """idb's answer; a read idb says to retry runs once more (the first read after a launch can outwait the
        simulator's 10 s accessibility timeout). WebDriverAgent has no such retry to port: XCTest retries its own
        snapshot requests."""
        command = [*env_list("IDB"), *args, "--udid", os.environ["IOS_UDID"]]
        try:
            return run(command)
        except RuntimeError as error:
            if self.RETRY_READ not in str(error):
                raise
            return run(command)

    def launch(self):
        udid, bundle = os.environ["IOS_UDID"], os.environ["WIDGETS_BUNDLE"]
        subprocess.run(["xcrun", "simctl", "terminate", udid, bundle], capture_output=True)
        run(["xcrun", "simctl", "launch", udid, bundle, *self.args])

    def capture_command(self):
        script = 'xcrun simctl io "$1" screenshot "$2" >/dev/null 2>&1 && cat "$2"'
        return ["sh", "-c", script, "sh", os.environ["IOS_UDID"], os.path.join(OUT, "simulator.png")]

    def stop(self):
        pass

    def nodes(self, ids):
        elements = json.loads(self.idb("ui", "describe-all"))
        read = {None} | {e.get("AXUniqueId") for e in elements}
        screen = next(e["frame"] for e in elements if e.get("type") == "Application")
        # The view tree only when the dump lacks a node asked for: a step's read (one id) then costs one call.
        stack = [] if ids <= read else \
            json.loads(self.idb("ui", "describe-all", "--nested", "--api", "axbridge"))[::-1]
        while stack:
            node = stack.pop()
            stack += (node.get("children") or [])[::-1]
            frame = node.get("frame") or {}
            if node.get("AXUniqueId") in read or node.get("AXUniqueId") not in ids or not frame.get("width") \
                    or not frame.get("height"):
                continue
            hit = {}
            for fx, fy in self.POINTS:
                x, y = frame["x"] + frame["width"] * fx, frame["y"] + frame["height"] * fy
                try:
                    hit = json.loads(self.idb("ui", "describe-point", str(int(x)), str(int(y))))
                except (RuntimeError, ValueError):
                    continue  # no element there: off screen, or a container's own space
                if hit.get("AXUniqueId") == node["AXUniqueId"]:
                    break
            x, y = frame["x"] + frame["width"] / 2, frame["y"] + frame["height"] / 2
            if hit.get("AXUniqueId") != node["AXUniqueId"] and 0 <= x < screen["width"] and 0 <= y < screen["height"]:
                hit = {**node, "type": "Group" if node.get("children") else next(
                    (kind for trait, kind in self.COVERED_TYPES if trait in (node.get("traits") or [])), node.get("type"))}
            if hit.get("AXUniqueId") == node["AXUniqueId"]:
                elements.append(hit)
                read.add(node["AXUniqueId"])
        found, seen = [], set()
        for element in elements:
            if element.get("AXUniqueId") in seen:
                continue
            seen.add(element.get("AXUniqueId"))
            frame = element.get("frame") or {}
            found.append({
                "id": element.get("AXUniqueId"),
                "role": element.get("type"),
                "name": element.get("AXLabel"),
                "value": element.get("AXValue"),
                "toggled": {"0": False, "1": True}.get(element.get("AXValue")) if element.get("type") == "CheckBox"
                else None,
                "focused": None,
                "bounds": [frame.get("x", 0), frame.get("y", 0), frame.get("width", 0), frame.get("height", 0)],
            })
        return found

    def tap(self, x, y):
        self.idb("ui", "tap", str(int(x)), str(int(y)))

    # WebDriverAgent's FBElementCommands.m @ 02cb92f (BSD-3-Clause, third_party/appium): `handleTouchAndHold:` (a
    # press held for a duration at a point), as idb's `ui tap --duration`: a second, as Android's hold. No `back`:
    # UIKit's screen-edge recognizer never starts on idb's synthetic touches (Wave 22), so the edge swipe is an owner
    # check.

    def hold(self, x, y):
        """WebDriverAgent's touchAndHold (FBElementCommands.m: a press at the point for the duration, ledger row) as
        idb's tap with a duration."""
        self.idb("ui", "tap", str(int(x)), str(int(y)), "--duration", str(HOLD_SECONDS[self.api]))

    # WebDriverAgent's FBAlert.m @ 02cb92f0e93c8b021443bcbb8eeb80932c113220 (BSD-3-Clause, third_party/appium):
    # an alert or sheet anywhere on screen (the app's, or a system one: idb's describe-all is the whole screen);
    # accept is the last button and dismiss the first for an alert, the other way round for a sheet. iOS 26's
    # dump has no Alert or Sheet element: there an alert is its title text and the buttons below it (Parallax's
    # rule, `titled`), read as an alert.
    def os_alert(self, title=None):
        elements = json.loads(self.idb("ui", "describe-all"))
        alert = next((e for e in elements if e.get("type") in ("Alert", "Sheet")), None) or self.titled(elements, title)
        if alert is None:
            return None, []
        box = alert["frame"]
        inside = [e for e in elements if e.get("type") == "Button" and box["x"] <= e["frame"]["x"] < box["x"] + box["width"]
                  and box["y"] <= e["frame"]["y"] < box["y"] + box["height"]]
        return alert, inside

    # How far below its title an untyped alert's buttons reach, points: a few rows of buttons.
    TITLED_REACH = 320

    @classmethod
    def titled(cls, elements, title):
        """An untyped alert: the text reading `title`, framed down over the buttons under it."""
        text = next((e for e in elements if title and e.get("type") == "StaticText" and e.get("AXLabel") == title), None)
        if text is None:
            return None
        below = [e for e in elements if e.get("type") == "Button" and 0 < e["frame"]["y"] - text["frame"]["y"] < cls.TITLED_REACH]
        left = min([text["frame"]["x"]] + [e["frame"]["x"] for e in below])
        return {"type": "Alert", "AXLabel": title,
                "frame": {"x": left, "y": text["frame"]["y"], "width": 10_000, "height": cls.TITLED_REACH}}

    # Where an iPad's menu bar has its first (app) menu, points: right after the window controls (iPadOS 26).
    APP_MENU = (240, 16)

    def show_menu_bar(self):
        """Shows an iPad's menu bar, which hides until a swipe down from the screen's top edge (iPadOS 26). Parallax's
        rule: WebDriverAgent and the XCUITest driver have no menu bar verb."""
        width = json.loads(self.idb("ui", "describe-all"))[0]["frame"]["width"]
        self.idb("ui", "swipe", str(int(width / 3)), "1", str(int(width / 3)), "120", "--duration", "0.4")
        time.sleep(1)

    def os_up(self, locator):
        """`alert:<title>`: an alert or sheet whose label reads <title>; `label:<text>`: anything on screen labelled
        <text> (a date picker's Done, a menu's row); `checked:<text>`: that, checked."""
        kind, _, wanted = locator.partition(":")
        if kind == "label":
            return any(e.get("AXLabel") == wanted for e in json.loads(self.idb("ui", "describe-all")))
        if kind == "checked":
            # WebDriverAgent's `isWDSelected` (XCUIElement+FBWebDriverAttributes.m @ 02cb92f): the Selected trait, which
            # UIKit gives a menu row in the `on` state (its check mark).
            return any(e.get("AXLabel") == wanted and "Selected" in (e.get("traits") or [])
                       for e in json.loads(self.idb("ui", "describe-all")))
        if kind != "alert":
            raise RuntimeError(f"os: no {kind} locator on iOS")
        self.title = wanted
        alert, _ = self.os_alert(wanted)
        return alert is not None and wanted in (alert.get("AXLabel") or "")

    def os_button(self, which):
        """accept / dismiss (FBAlert's rule) or a label: the alert's button so labelled, else anything on screen
        so labelled (a menu row, a day in a calendar); `menubar:<label>` an iPad menu bar item."""
        if which.startswith("menubar:"):
            # The bar's items reach the accessibility dump only while one of its menus is open, and the bar hides
            # again within seconds: shown, its first menu opened where iPadOS 26 puts it (after the window
            # controls), then the item pressed unless it is that one.
            which = which.removeprefix("menubar:")
            self.show_menu_bar()
            width = json.loads(self.idb("ui", "describe-all"))[0]["frame"]["width"]

            def named():
                return next((e for e in json.loads(self.idb("ui", "describe-all"))
                             if e.get("AXLabel") == which and e.get("type") == "Button"), None)

            # Where the first menu is depends on the iPad (CI's 13-inch iPad Pro, iOS 26.4.1, found nothing at the 11-inch
            # one's (240, 16), run 47222251838): the bar's strip is swept from the window controls on, one menu opened
            # per tap, until the item reads its label.
            node = None
            for x in [self.APP_MENU[0], *range(120, int(width / 2), 48)]:
                self.tap(x, self.APP_MENU[1])
                time.sleep(1)
                node = named()
                if node is not None:
                    self.app_menu_x = x
                    break
                self.show_menu_bar()
            if node is None:
                top = [(e.get("AXLabel"), e.get("type")) for e in json.loads(self.idb("ui", "describe-all"))
                       if e["frame"]["y"] < 60]
                raise RuntimeError(f"os-button: no menu bar item {which!r}; the top strip: {top}")
            f = node["frame"]
            if not f["x"] <= self.app_menu_x < f["x"] + f["width"]:
                self.tap(f["x"] + f["width"] / 2, f["y"] + f["height"] / 2)
            return None
        alert, buttons = self.os_alert(getattr(self, "title", None))
        sheet = (alert or {}).get("type") == "Sheet"
        pick = {"accept": buttons[0] if sheet else buttons[-1], "dismiss": buttons[-1] if sheet else buttons[0]} \
            if buttons else {}
        node = pick.get(which) or next((b for b in buttons if b.get("AXLabel") == which), None)
        if node is None and which not in ("accept", "dismiss"):
            # Never the app itself, which bears the app's name as an iPad menu bar's app menu does.
            node = next((e for e in json.loads(self.idb("ui", "describe-all"))
                         if e.get("AXLabel") == which and e.get("type") != "Application"), None)
        if node is None:
            raise RuntimeError(f"os-button: no {which!r} on screen")
        f = node["frame"]
        self.tap(f["x"] + f["width"] / 2, f["y"] + f["height"] / 2)

    def key(self, name):
        (code,) = KEYS[name][self.keys]
        self.idb("ui", "key", str(code))

    def type(self, text):
        self.idb("ui", "text", text)


class Web:
    """A browser through widgets-web.mjs: WIDGETS_URL, WIDGETS_BROWSER (`chromium:<debugging port>`, `firefox` or
    `firefox-touch`), PLAYWRIGHT_DIR. Bounds and input are CSS px; the nodes are parallax-web's semantics elements.
    Playwright's Firefox page has touch or a mouse, not both (with touch on, its mouse reaches no pointer listener):
    `firefox` runs the mouse rows, `firefox-touch` the touch rows, both the keyboard and screen-reader rows."""
    api, open_verb = "web", "click"
    keys = "web"
    a11y_verbs = {"Click": None, "SetValue": None, "CustomAction": None}
    # The demo's launch arguments, given to the page as its query (`--look x` → `?look=x`).
    args = []

    def __init__(self):
        browser = os.environ["WIDGETS_BROWSER"]
        if browser == "firefox":
            self.tap = self.hold = None
        if browser == "firefox-touch":
            self.click, self.right_click, self.hold, self.open_verb = None, None, None, "tap"
        # The engine: a table's `routes` may name `web-<browser>` where a probe answers apart (navigator.share), and
        # a row's `browsers` limits it to engines.
        self.browser = browser.split(":")[0].removesuffix("-touch")
        # A screenshot through a second CDP client (cdp-touch.mjs): Chromium only.
        if self.browser == "chromium":
            port = browser.split(":")[1]
            self.capture_command = lambda: ["node", os.path.join(REPO, "scripts", "cdp-touch.mjs"), port,
                                            "screenshot", "/dev/stdout"]
        self.helper = subprocess.Popen(
            ["node", os.path.join(REPO, "scripts", "widgets-web.mjs"), os.environ["WIDGETS_URL"],
             os.environ["WIDGETS_BROWSER"]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

    def call(self, *command):
        self.helper.stdin.write(json.dumps(command) + "\n")
        self.helper.stdin.flush()
        reply = json.loads(self.helper.stdout.readline() or '{"ok": false, "error": "widgets-web.mjs exited"}')
        if not reply["ok"]:
            raise RuntimeError(reply["error"])
        return reply["result"]

    def launch(self):
        pairs = zip(self.args[::2], self.args[1::2])
        self.call("launch", "?" + "&".join(f"{flag.removeprefix('--')}={value}" for flag, value in pairs))

    def stop(self):
        pass

    def nodes(self, _ids):
        found = self.call("dump")
        for node in found:
            node["toggled"] = {"true": True, "false": False}.get(node.pop("toggled"))
        return found

    def click(self, x, y):
        self.call("click", x, y)

    def right_click(self, x, y):
        self.call("right-click", x, y)

    def tap(self, x, y):
        self.call("tap", x, y)

    def hold(self, x, y):
        self.call("hold", x, y, int(HOLD_SECONDS[self.api] * 1000))

    def key(self, name):
        self.call("key", KEYS[name][self.keys])

    def type(self, text):
        self.call("type", text)

    def a11y(self, node, action, data):
        self.call("a11y", node["id"], action, data)

    def os_up(self, locator):
        """The browser's UI outside the page's tree (widgets-web.mjs `os-up`): Playwright's filechooser and download
        events, and the spies an init script puts in place of showPicker, navigator.share and showSaveFilePicker."""
        return self.call("os-up", locator)

    def os_button(self, which):
        self.call("os-button", which)


# appium-mac2-driver @ cd3b05be232bb16e8dc121133c66248e6e9f9c3c (Apache-2.0, third_party/appium): the OS UI's element
# types (WebDriverAgentMac FBElementTypeTransformer.m: Sheet, Dialog, Popover, Menu, Window) as the AX roles and
# subroles XCTest reads them from. A locator `<Type>[:<text>]` names one; `alert:<text>` (the shared table's) is a
# sheet or dialog. To add a type: a row.
AX_TYPES = {
    "Sheet": [("AXSheet", None)],
    "Dialog": [("AXWindow", "AXDialog"), ("AXWindow", "AXSystemDialog")],
    "alert": [("AXSheet", None), ("AXWindow", "AXDialog"), ("AXWindow", "AXSystemDialog")],
    "Popover": [("AXPopover", None)],
    "Menu": [("AXMenu", None)],
    "Window": [("AXWindow", None)],
}


def ax_os_find(elements, locator):
    """The OS element `locator` names among a11y-ax.swift `os`'s elements, or None: the type's roles, then the text
    (mac2's `title == '…'` predicate, over the element's title and the texts inside it)."""
    kind, _, text = locator.partition(":")
    if kind not in AX_TYPES:
        raise RuntimeError(f"os: no {kind} locator on macOS ({', '.join(AX_TYPES)})")
    for element in elements:
        typed = any(element["role"] == role and (sub is None or element.get("subrole") == sub)
                    for role, sub in AX_TYPES[kind])
        if typed and (not text or text == element.get("title") or text in element.get("texts", [])):
            return element
    return None


def ax_os_press(element, which):
    """What `os-button <which>` does to an OS element: ("key", "escape") or ("press", title). Dismiss is Escape (mac2's
    `macos: keys` XCUIKeyboardKeyEscape, which closes menus, popovers, sheets and panels); accept is the alert's last
    button (WebDriverAgent's FBAlert rule, ported for iOS, applied to NSAlert's buttons); a label presses that
    button or menu item."""
    titles = [b["title"] for b in element.get("buttons", [])]
    if which == "dismiss":
        return ("key", "escape")
    if which == "accept":
        if not titles:
            raise RuntimeError("os-button: no buttons to accept with")
        return ("press", titles[-1])
    if which not in titles:
        raise RuntimeError(f"os-button: no {which!r} in {titles}")
    return ("press", which)


class Ax:
    """macOS through the AX API (a11y-ax.swift, compiled to AX_TOOL): WIDGETS_BIN the app's binary. Needs a logged-in
    GUI session and Accessibility access for the terminal that runs it, so over ssh it is an owner check. Bounds are
    points from the window's top-left; input is CGEvents. The OS UI (NSAlert sheets, NSMenus, popovers, panels) is
    found in the whole app, menus included, as appium-mac2-driver searches the XCUIApplication."""
    api, open_verb = "ax", "click"
    # The demo's command-line arguments.
    args = []
    keys = "mac"
    a11y_verbs = {"Click": lambda data: "click"}

    def __init__(self):
        self.app = None
        self.last_os = None

    def tool(self, *args):
        return run([os.environ["AX_TOOL"], args[0], str(self.app.pid), *map(str, args[1:])])

    def launch(self):
        log = open(os.path.join(OUT, "app.log"), "a")
        self.app = subprocess.Popen([os.environ["WIDGETS_BIN"], *self.args], stderr=log, stdout=log)

    def stop(self):
        if self.app:
            self.app.kill()
            self.app.wait()

    def nodes(self, _ids):
        return json.loads(self.tool("nodes"))

    def click(self, x, y):
        self.tool("click", x, y)

    def right_click(self, x, y):
        self.tool("right-click", x, y)

    def key(self, name):
        self.tool("key", *KEYS[name][self.keys])

    def a11y(self, node, action, data):
        self.tool("do", node["name"], self.a11y_verbs[action](data))

    def os_up(self, locator):
        self.last_os = ax_os_find(json.loads(self.tool("os")), locator)
        return self.last_os is not None

    def os_button(self, which):
        if self.last_os is None:
            raise RuntimeError("os-button: no OS UI found by an `os` step")
        how, what = ax_os_press(self.last_os, which)
        if how == "key":
            self.key(what)
        else:
            self.tool("press", what)


# Backend name → its class. To add a target with a new API: a class with the same methods, a ROLES column, a KEYS
# column, and a row here.
BACKENDS = {"atspi": Atspi, "uia": Uia, "android": Android, "idb": Idb, "web": Web, "ax": Ax}


def unsupported(backend, step):
    """Why the backend cannot perform this step, or None."""
    verb, *args = step
    if verb in ("settle", "result"):
        return None
    if verb in STEPS:
        method = STEPS[verb][0]
        return None if method is None or getattr(backend, method, None) else f"no {verb} on {backend.api}"
    if getattr(backend, verb.replace("-", "_"), None) is None:
        return WHY_NOT.get(backend.api, {}).get(verb, f"no {verb} on {backend.api}")
    if verb == "key" and backend.keys not in KEYS[args[0]]:
        return f"no {args[0]} key on {backend.api}"
    if verb == "a11y" and args[1] not in backend.a11y_verbs:
        return f"no screen-reader {args[1]} on {backend.api}"
    # Every backend's SetValue types text; a slider's numeric SetValue is the host test's.
    if verb == "a11y" and args[1] == "SetValue" and "value" not in (args[2] if len(args) > 2 else {}):
        return f"no numeric SetValue on {backend.api}"
    return None


class Run:
    def __init__(self, backend, table, ci=False):
        self.backend = backend
        self.table = table
        # A CI runner: CI_ROWS's checks skip.
        self.ci = ci
        self.trail = []
        # The table's names and roles by id, from every row (a `nodes` row wins): an `expect` row without them is
        # read with them.
        rows = table["nodes"] + [row for check in table["checks"] for row in check.get("expect", [])]
        self.names = {row["id"]: row["name"] for row in reversed(rows) if "name" in row}
        self.roles = {row["id"]: row["role"] for row in reversed(rows) if "role" in row}
        self.failures = 0
        # `shot` steps' screenshots by name: {path, nodes}.
        self.shots = {}

    def find(self, nodes, row):
        return next((n for n in nodes if n.get("id") == row["id"]), None)

    def problems(self, nodes, row):
        if api_role(self.backend.api, row.get("role", self.roles.get(row["id"])), row.get("states")) == "":
            return []
        node = self.find(nodes, row)
        present = row.get("present", True)
        if node is None or not present:
            return [] if (node is None) != present else [f"{row['id']} {'missing' if present else 'present'}"]
        out = []
        api = self.backend.api
        if "role" in row:
            want = api_role(api, row["role"], row.get("states"))
            if want is None:
                out.append(f"{row['id']}: no {api} role for {row['role']}: add a ROLES row")
            elif node.get("role") != want and not (api in LEAF_GROUP_AS_TEXT and row["role"] == "Group"
                                                    and node.get("role") == LEAF_GROUP_AS_TEXT[api]):
                out.append(f"{row['id']}: role {node.get('role')!r}, expected {want!r} ({row['role']})")
        if "name" in row and node.get("name") is not None and not same_name(api, node["name"], row["name"]):
            out.append(f"{row['id']}: name {node.get('name')!r}, expected {row['name']!r}")
        name = row.get("name", self.names.get(row["id"]))
        if row.get("value") is not None and (node.get("value") or "") != row["value"] \
                and not value_in_name(api, node, name, row["value"]) \
                and not (api in VALUES_OF_FIELDS_ONLY and node.get("value") is None):
            out.append(f"{row['id']}: value {node.get('value')!r}, expected {row['value']!r}")
        toggled = row.get("states", {}).get("toggled")
        if toggled is not None and node.get("toggled") is not None and node["toggled"] != (toggled == "True") \
                and not (api in MIXED_AS_CHECKED and toggled == "Mixed" and node["toggled"]):
            out.append(f"{row['id']}: toggled {node['toggled']}, expected {toggled}")
        bounds = node.get("bounds")
        if not bounds or bounds[2] <= 0 or bounds[3] <= 0:
            out.append(f"{row['id']}: empty bounds {bounds}")
        return out

    def settle(self, rows, focus=None, seconds=10):
        """Dumps until every row matches (and focus, where reported), or `seconds` pass; returns the problems."""
        end = time.time() + seconds
        while True:
            try:
                nodes = self.backend.nodes({row["id"] for row in rows} | {focus})
            except RuntimeError as error:
                nodes, found = [], [str(error)]
            else:
                found = [p for row in rows for p in self.problems(nodes, row)]
                focused = next((n for n in nodes if n.get("focused")), None)
                if focus and any(n.get("focused") is not None for n in nodes) \
                        and (focused or {}).get("id") != focus \
                        and not inside(focused, self.find(nodes, {"id": focus})):
                    found.append(f"focus on {(focused or {}).get('id')!r}, expected {focus!r}")
            if not found or time.time() > end:
                self.last = nodes
                return found
            time.sleep(0.5)

    def perform(self, step):
        verb, *args = step
        if verb == "settle":
            return time.sleep(SETTLE)
        if verb in STEPS:
            return STEPS[verb][1](self, *args)
        if verb in ("key", "type"):
            return getattr(self.backend, verb)(args[0])
        node = self.actionable(verb, args[0])
        if verb == "a11y":
            return self.backend.a11y(node, args[1], args[2] if len(args) > 2 else None)
        x, y, w, h = node["bounds"]
        # Where each pointer step landed, in the failed row's dump: a node still moving (a toast sliding in) shows
        # up as bounds that differ from the dump's.
        self.trail.append({"step": step, "bounds": node["bounds"], "time": time.time()})
        getattr(self.backend, verb.replace("-", "_"))(x + w / 2, y + h / 2)

    def actionable(self, verb, node_id):
        """The node a step acts on, read until it is there (a popover fading in) and, for a pointer step, until it is
        stable: Playwright's actionability check (packages/injected/src/injectedScript.ts `_checkElementIsStable` @
        031ea3ec9c405e52849267055b08b612bc456483, Apache-2.0, see third_party/playwright/PORTED.md), the same
        bounds on two reads in a row, so a toast still sliding in is not clicked where it was. Playwright compares
        animation frames; here a read is one screen-reader dump, every FIND_INTERVAL. The reads repeat until the
        backend's FIND_SECONDS pass, as `_retryAction`'s loop (packages/playwright-core/src/server/dom.ts @ the same
        commit) runs until the action's timeout."""
        seconds = FIND_SECONDS[self.backend.api]
        end = time.time() + seconds
        last = None
        while True:
            # Kept for the failed row's dump: what the step saw, not the tree settle read before it (CI's Android
            # sheet rows dumped the launch screen's tree).
            self.last = self.backend.nodes({node_id})
            node = self.find(self.last, {"id": node_id})
            if node is not None and (verb == "a11y" or (last is not None and node["bounds"] == last["bounds"])):
                return node
            if time.time() > end:
                if node is None:
                    raise RuntimeError(f"{verb}: no node {node_id}")
                raise RuntimeError(f"{verb}: {node_id} never stood still in {seconds} s: bounds "
                                   f"{(last or {}).get('bounds')}, then {node['bounds']}")
            last = node
            time.sleep(FIND_INTERVAL)

    def fresh(self, tab):
        """A fresh app on screen `tab`: launched, the tab found (the first tree can take a while), opened."""
        self.trail = []
        self.backend.stop()
        self.backend.launch()
        first = tab or self.table["nodes"][0]["id"]
        if self.settle([{"id": first}], seconds=30):
            raise RuntimeError(f"no {first} after launch")
        # Open the tab, or press a table's first node when it has no tabs (a status line): Xwayland spends the first
        # pointer press on raising the window.
        self.perform([self.backend.open_verb, first])
        time.sleep(OPENED_SECONDS[self.backend.api])

    def report(self, name, problems):
        if problems:
            self.failures += 1
            print(f"FAIL [{name}]: " + "; ".join(problems), flush=True)
            with open(os.path.join(OUT, f"{name.translate(DUMP_NAME)}.json"), "w") as dump:
                # What the backend can add: the OS windows its last `os` step saw, the app's log.
                extra = self.backend.evidence() if hasattr(self.backend, "evidence") else {}
                json.dump({"steps": self.trail, "nodes": getattr(self, "last", []), **extra}, dump, indent=1)
        else:
            print(f"pass [{name}]", flush=True)

    def screens(self, wanted):
        tabs = sorted({row["screen"] for row in self.table["nodes"] if row.get("screen")})
        for tab in tabs:
            name = f"nodes/{tab}"
            if wanted and not any(w in name for w in wanted):
                continue
            rows = [r for r in self.table["nodes"] if r.get("screen") in (None, tab)]
            gaps = KNOWN_GAPS.get(self.backend.api, {})
            for row in [r for r in rows if r["id"] in gaps and r.get("present", True)]:
                print(f"skip [{name}/{row['id']}]: {gaps[row['id']]}", flush=True)
            rows = [r for r in rows if r["id"] not in gaps or not r.get("present", True)]
            try:
                self.fresh(tab)
                self.report(name, self.settle(rows))
            except RuntimeError as error:
                self.report(name, [str(error)])

    def checks(self, wanted):
        for row in self.table["checks"]:
            name = f"{row['widget']}/{row['input']}/{row['name']}"
            if wanted and not any(w in name for w in wanted):
                continue
            target = TARGETS[self.backend.api]
            browser = getattr(self.backend, "browser", None)
            if "routes" in self.table:
                routes = self.table["routes"][row["item"]]
                if routes.get(f"{target}-{browser}", routes[target]) != row["route"]:
                    continue
            if self.backend.api not in row.get("backends", [self.backend.api]):
                continue
            if browser not in row.get("browsers", [browser]):
                continue
            # A key the table names but KEYS lacks is the table's mistake: a failure, not a skip.
            unknown = [step[1] for step in row["steps"] if step[0] == "key" and step[1] not in KEYS]
            if unknown:
                self.report(name, [f"no KEYS row for key {key!r}: add one" for key in unknown])
                continue
            why = next(filter(None, (unsupported(self.backend, step) for step in row["steps"])), None)
            gaps = KNOWN_GAPS.get(self.backend.api, {})
            ids = [step[1] for step in row["steps"] if len(step) > 1] + [
                e["id"] for e in row.get("expect", []) if e.get("present", True)]
            why = why or next((gaps[i] for i in ids if i in gaps), None)
            why = why or PLATFORM_ROWS.get(self.backend.api, {}).get(name)
            why = why or (self.ci and CI_ROWS.get(self.backend.api, {}).get(name))
            if why:
                print(f"skip [{name}]: {why}", flush=True)
                continue
            try:
                self.fresh(row.get("screen"))
                for step in row["steps"]:
                    self.perform(step)
                    time.sleep(0.5)
                focus = row.get("focus")
                self.report(name, self.settle(row.get("expect", []), focus))
            except RuntimeError as error:
                self.report(name, [str(error)])


def os_wait(checks, locator):
    """Waits until the OS UI `locator` names is up (the backend's `os_up`, read every FIND_INTERVAL)."""
    end = time.time() + OS_SECONDS
    # `a | b`: either is up (an OS's UI differs per version: the chooser's package, the photo picker's).
    while not any(checks.backend.os_up(one) for one in locator.split(" | ")):
        if time.time() > end:
            seen = checks.backend.os_describe() if hasattr(checks.backend, "os_describe") else ""
            raise RuntimeError(f"os: {locator} not up in {OS_SECONDS} s" + (f"; {seen}" if seen else ""))
        time.sleep(FIND_INTERVAL)


def shot(checks, name):
    """A screenshot of the screen as it rests, to $WIDGETS_OUT/<name>.png: shot-diff's stable capture (Playwright's
    rule: two consecutive equal screenshots, crates/shot-diff) over the backend's capture command, then the nodes'
    bounds read once more for the crops (`Run.shots`, scripts/looks-checks.py)."""
    path = os.path.join(OUT, f"{name}.png")
    done = subprocess.run([os.environ.get("SHOT_DIFF", os.path.join(REPO, "target", "debug", "shot-diff")), "stable",
                           "--out", path, "--", *checks.backend.capture_command()], capture_output=True, text=True,
                          timeout=TOOL_TIMEOUT)
    if done.returncode != 0:
        raise RuntimeError(f"shot {name}: {done.stderr.strip() or done.stdout.strip()}")
    tries = int(done.stdout.split()[2]) if done.stdout.startswith("stable after") else None
    checks.shots[name] = {"path": path, "nodes": checks.backend.nodes(set()), "tries": tries}


def result(checks, line):
    """The app's status node shows `line` (plugins/system/example: `system: <item> <result>`)."""
    problems = checks.settle([{"id": "system-status", "name": line}])
    if problems:
        raise RuntimeError("result: " + "; ".join(problems))


def result_prefix(checks, prefix):
    """The status node's line starts with `prefix`: the rest is the OS's (a photo picker names its own copies)."""
    end = time.time() + OS_SECONDS
    while True:
        node = checks.find(checks.backend.nodes({"system-status"}), {"id": "system-status"})
        name = (node or {}).get("name") or ""
        if name.startswith(prefix):
            return
        if time.time() > end:
            raise RuntimeError(f"result-prefix: {name!r} does not start with {prefix!r}")
        time.sleep(FIND_INTERVAL)


# Verbs for UI outside the app's tree (docs/system-checks.md): verb → (the backend method it needs, how it runs).
# examples' checks.rs files have the same verbs where the test platform can play them. To add one: a row here, and
# the method on each backend that can drive it (a backend without it skips the row).
STEPS = {
    "os": ("os_up", os_wait),
    "os-button": ("os_button", lambda checks, which: checks.backend.os_button(which)),
    "back": ("back", lambda checks: checks.backend.back()),
    "result": (None, result),
    "shot": ("capture_command", shot),
    "result-prefix": (None, result_prefix),
}


class Fake:
    """A backend for `--test`: one node whose bounds are `frames`, one per dump (the last one repeats); records
    where pointer steps land."""
    api = "fake"

    def __init__(self, frames):
        self.frames, self.clicks = list(frames), []

    def nodes(self, _ids):
        bounds = self.frames.pop(0) if len(self.frames) > 1 else self.frames[0]
        return [{"id": "button", "role": "Button", "bounds": bounds}]

    def click(self, x, y):
        self.clicks.append((x, y))


# The engine's rows: (name, the node's bounds per read, where the click lands, or the error). To extend: a row.
STABLE_ROWS = [
    ("a still node is clicked at once", [[0, 0, 10, 10]], [(5, 5)], None),
    ("a moving node is clicked where it settles",
     [[0, 100, 10, 10], [0, 60, 10, 10], [0, 20, 10, 10]], [(5, 25)], None),
    ("a node that never stands still fails at the cap",
     [[0, y, 10, 10] for y in range(1000)], [], "click: button never stood still"),
]

# The macOS OS-UI rules' rows: (name, a11y-ax.swift `os` elements, locator, which, the element's role found and the
# press, or the error). To extend: a row.
AX_OS_ROWS = [
    ("an NSAlert sheet: accept is its last button",
     [{"role": "AXWindow", "title": "system"},
      {"role": "AXSheet", "texts": ["Delete the file?", "Cancel", "Delete"],
       "buttons": [{"title": "Cancel"}, {"title": "Delete"}]}],
     "alert:Delete the file?", "accept", ("AXSheet", ("press", "Delete")), None),
    ("a popup menu by an item's title: press that item",
     [{"role": "AXMenu", "texts": ["Copy", "Word wrap"], "buttons": [{"title": "Copy"}, {"title": "Word wrap"}]}],
     "Menu:Copy", "Word wrap", ("AXMenu", ("press", "Word wrap")), None),
    ("dismiss is Escape",
     [{"role": "AXPopover", "texts": [], "buttons": []}], "Popover", "dismiss", ("AXPopover", ("key", "escape")),
     None),
    ("the colour panel by its window title",
     [{"role": "AXWindow", "title": "system"}, {"role": "AXWindow", "subrole": "AXFloatingWindow",
                                                   "title": "Colors", "texts": [], "buttons": []}],
     "Window:Colors", "dismiss", ("AXWindow", ("key", "escape")), None),
    ("an open panel is a dialog window",
     [{"role": "AXWindow", "subrole": "AXDialog", "title": "Open", "texts": [], "buttons": [{"title": "Cancel"}]}],
     "Dialog", "dismiss", ("AXWindow", ("key", "escape")), None),
    ("nothing up yet", [{"role": "AXWindow", "title": "system"}], "Menu:Copy", "dismiss", None, None),
    ("a label the menu does not have",
     [{"role": "AXMenu", "texts": ["Copy"], "buttons": [{"title": "Copy"}]}], "Menu:Copy", "Paste", None,
     "os-button: no 'Paste'"),
]


# uia_os_window's rows: (name, locator, the handle of the window it finds, or None). To extend: a row.
UIA_DESKTOP = [
    {"hwnd": 1, "class": "GPUI", "name": "system", "mine": True,
     "items": [{"id": "system-status", "role": "Text", "name": "system: ready"},
               {"id": None, "role": "MenuItem", "name": "File"}]},
    {"hwnd": 2, "class": "#32770", "name": "Warning", "mine": True,
     "items": [{"id": None, "role": "Text", "name": "Delete the file?"}, {"id": None, "role": "Button", "name": "Delete"}]},
    {"hwnd": 3, "class": "#32768", "name": "Context", "mine": True,
     "items": [{"id": None, "role": "MenuItem", "name": "Copy"}]},
    {"hwnd": 4, "class": "#32770", "name": "Open", "mine": True,
     "items": [{"id": "1148", "role": "Edit", "name": "File name:"}, {"id": None, "role": "ComboBox", "value": "Text"}]},
]
UIA_OS_ROWS = [
    ("an alert by its text", "alert:Delete the file?", 2),
    ("the main window is no alert", "alert:system: ready", None),
    ("a dialog by title and filter", "window:Open:Text", 4),
    ("a filter it does not show", "window:Open:Images", None),
    ("a popup menu by its row", "menu:Copy", 3),
    ("the menu bar item", "menubar:File", 1),
]


# Idb.idb's retry rows: (name, what each run does in turn: an error's text or None for an answer, how many runs, the
# error the caller gets or None). To extend: a row.
IDB_RETRY_ROWS = [
    ("an answer is read once", [None], 1, None),
    ("the query timeout is read again", [
        "The simulator's accessibility service did not answer within the query's 10.0s timeout, 10.0s into the read; "
        "retry the read.", None], 2, None),
    ("a SpringBoard restart is read again", [
        "SpringBoard restarted 1.0 seconds ago. The simulator's accessibility service still answers for the SpringBoard "
        "that exited (pid 9) until it refreshes, which takes a few seconds; retry the read.", None], 2, None),
    ("a second timeout fails the read", ["retry the read.", "retry the read."], 2, "retry the read."),
    ("another error is not retried", ["SpringBoard is not running on the simulator", None], 1,
     "SpringBoard is not running"),
]
# appium-adb's `inputText` escaping: (name, text, the `input text` argument). To extend: a row.
ADB_TEXT_ROWS = [
    ("letters pass through", "new", "''new''"),
    ("a space is %s", "new y", "''new%sy''"),
    ("shell characters are escaped", "a&b (c)", "''a\\&b%s\\(c\\)''"),
    ("quotes and a backslash are escaped", "it's \\", "''it\\'s%s\\\\''"),
]
# The pointer verbs a backend drives or names a WHY_NOT row for. To extend: the verb.
POINTER_VERBS = ("right-click", "hold")


def self_test():
    global FIND_INTERVAL, run
    FIND_SECONDS["fake"], FIND_INTERVAL = 0.05, 0.001
    failed = 0
    for name, frames, clicks, error in STABLE_ROWS:
        checks = Run(Fake(frames), {"nodes": [], "checks": []})
        try:
            checks.perform(["click", "button"])
            got = None
        except RuntimeError as e:
            got = str(e)
        ok = checks.backend.clicks == clicks and (got or "").startswith(error or "")
        failed += not ok
        print(f"{'pass' if ok else 'FAIL'} [{name}]: clicks {checks.backend.clicks}, error {got!r}")
    for name, elements, locator, which, want, error in AX_OS_ROWS:
        try:
            found = ax_os_find(elements, locator)
            got = found and (found["role"], ax_os_press(found, which))
            got_error = None
        except RuntimeError as e:
            got, got_error = None, str(e)
        ok = (got or None) == want and (got_error or "").startswith(error or "")
        failed += not ok
        print(f"{'pass' if ok else 'FAIL'} [{name}]: {got!r}, error {got_error!r}")
    for name, text, want in ADB_TEXT_ROWS:
        got = adb_input_text(text)
        ok = got == want
        failed += not ok
        print(f"{'pass' if ok else 'FAIL'} [{name}]: {text!r} → {got!r}")
    for name, locator, want in UIA_OS_ROWS:
        found = uia_os_window(UIA_DESKTOP, locator)
        ok = (found or {}).get("hwnd") == want
        failed += not ok
        print(f"{'pass' if ok else 'FAIL'} [{name}]: {locator} found window {(found or {}).get("hwnd")}")
    os.environ.setdefault("IOS_UDID", "test")
    real_run = run
    for name, outcomes, runs, error in IDB_RETRY_ROWS:
        calls = []

        def run(command, **_kwargs):
            if command[:2] == ["xcrun", "simctl"]:
                return '{"devices": {}}'  # Idb()'s device-type probe, not an idb read
            calls.append(command)
            if outcomes[len(calls) - 1]:
                raise RuntimeError(f"{shlex.join(command)}: {outcomes[len(calls) - 1]}")
            return "[]"
        try:
            Idb().idb("ui", "describe-all")
            got = None
        except RuntimeError as e:
            got = str(e)
        ok = len(calls) == runs and (got == error or (got is not None and error is not None and error in got))
        failed += not ok
        print(f"{'pass' if ok else 'FAIL'} [{name}]: {len(calls)} runs, error {got!r}")
    run = real_run
    # Every backend has its per-backend rows (a backend added without one fails its first step with a KeyError).
    holds = [name for name, backend in BACKENDS.items() if getattr(backend, "hold", None)]
    for table_name, want, table in [("FIND_SECONDS", BACKENDS, FIND_SECONDS), ("TARGETS", BACKENDS, TARGETS),
                                    ("OPENED_SECONDS", BACKENDS, OPENED_SECONDS),
                                    ("HOLD_SECONDS (with hold)", holds, HOLD_SECONDS)]:
        missing = sorted(set(want) - set(table))
        failed += bool(missing)
        print(f"{'FAIL' if missing else 'pass'} [every backend has a {table_name} row]: missing {missing}")
    # A backend without a pointer verb says why (WHY_NOT), so its rows' skips name what is missing.
    silent = [(name, verb) for name, backend in BACKENDS.items() for verb in POINTER_VERBS
              if not getattr(backend, verb.replace("-", "_"), None) and verb not in WHY_NOT.get(backend.api, {})]
    failed += bool(silent)
    print(f"{'FAIL' if silent else 'pass'} [every backend drives each pointer verb or says why not]: {silent}")
    total = len(STABLE_ROWS) + len(AX_OS_ROWS) + len(UIA_OS_ROWS) + len(IDB_RETRY_ROWS) + 5
    print(f"{total - failed}/{total} rows pass")
    sys.exit(1 if failed else 0)


def main(argv):
    global EXPECTED
    if argv[1:] == ["--test"]:
        self_test()
    if argv[1:2] == ["--table"]:
        EXPECTED, argv = os.path.abspath(argv[2]), argv[:1] + argv[3:]
    ci = argv[1:2] == ["--ci"]
    argv = argv[:1] + argv[1 + ci:]
    if len(argv) < 2 or argv[1] not in BACKENDS:
        sys.exit(__doc__)
    os.makedirs(OUT, exist_ok=True)
    # The table and the report in UTF-8: Python on Windows defaults to the ANSI code page (cp1252), which read the
    # table's `°` as `Â°` and printed the app's `°` as a byte the CI log shows as U+FFFD.
    sys.stdout.reconfigure(encoding="utf-8")
    with open(EXPECTED, encoding="utf-8") as table:
        checks = Run(BACKENDS[argv[1]](), json.load(table), ci)
    try:
        checks.screens(argv[2:])
        checks.checks(argv[2:])
    finally:
        checks.backend.stop()
    print(f"widgets-checks: {checks.failures} failed" if checks.failures else "widgets-checks: all passed")
    sys.exit(1 if checks.failures else 0)


if __name__ == "__main__":
    main(sys.argv)
