#!/usr/bin/env bash
# Gate 8's per-widget checks on one target (docs/widgets-checks.md): sets the target up, then widgets-checks.py
# replays examples/widgets/a11y/expected.json's rows there with the target's own input tools (Weston's test plugin,
# touch-inject, adb input, idb, Playwright) and reads each result through its screen-reader API (AT-SPI, UI
# Automation, uiautomator, idb, parallax-web's semantics DOM).
#
# Usage: scripts/widgets-checks.sh [--app <name>] [--port <base>] [--device <id>] [--browser <name>] <target> [check…]
#   --app: whose table runs (an app row): widgets (default, examples/widgets) or native-ui (parallax-native-ui's
#   example and its plugins/native-ui/example/checks/expected.json, docs/native-ui-checks.md; on Linux with the
#   desktop portal mock, scripts/portal-mock.py).
#   target: wayland | x11      Weston headless, AT-SPI (as a11y-checks.sh)
#           windows            Git Bash on a desktop session (as windows-touch-checks.sh)
#           android            a running emulator: --device <serial>, else ANDROID_SERIAL or the only device
#           ios                macOS: an iOS simulator: --device <name or udid>, else the first iPhone
#           macos              the app on this Mac, read through the AX API (scripts/a11y-ax.swift), CGEvent input
#           web                the demo served by `cargo parallax run web --release` in --browser chromium (default),
#                              firefox or firefox-touch
#   check: run only rows whose "widget/input/name" contains one ("popover", "touch").
#   --ci: a CI runner: the rows widgets-checks.py's CI_ROWS says it cannot reach print skip, with why.
#   --driver presets: runs scripts/presets-checks.py (Gate 10's screenshots, docs/presets-checks.md) on the target
#   set up here instead of widgets-checks.py, the check arguments being its options; presets-checks.sh passes it.
#   --port <base> moves the local ports so parallel runs don't collide: web serves on <base> and Chromium's debugging
#   port is <base>+1 (default 8790 and 9240); ios's idb companion listens on <base> (default 10883).
# Needs: cargo-parallax on PATH for android, ios and web; wayland, x11: what a11y-checks.sh needs; android:
#        ANDROID_HOME; ios: idb and idb_companion (IDB, IDB_COMPANION_BIN as ios-a11y-checks.sh); web: Node 22,
#        Playwright in PLAYWRIGHT_DIR (docs/web-text-input.md), Chromium (CHROMIUM names it); macos: a GUI session
#        whose terminal has Accessibility access (the AX API), so an owner check (docs/widgets-checks.md#owner-checks).
# Output: target/widgets-checks/<target>/, web-<browser>/ for web (the app's log, each failed check's dump).
set -euo pipefail
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
# shellcheck source=atspi-session.sh
source "$repo/scripts/atspi-session.sh"
# Flags, then the target, then check filters. The flags are kept whole for the Wayland/X11 re-run in a private session.
args=("$@") session=false port_base='' device='' browser=chromium checks_app=widgets driver=widgets ci=()
while [[ ${1:-} == --* ]]; do
  case $1 in
    --session) session=true; shift ;;
    --app) checks_app=${2:?--app takes widgets or native-ui}; shift 2 ;;
    --port) port_base=${2:?--port takes a base port}; shift 2 ;;
    --device) device=${2:?--device takes a serial, simulator name or udid}; shift 2 ;;
    --browser) browser=${2:?--browser takes chromium, firefox or firefox-touch}; shift 2 ;;
    --driver) driver=${2:?--driver takes widgets or presets}; shift 2 ;;
    --ci) ci=(--ci); shift ;;
    *) echo "widgets-checks: unknown option $1" >&2; exit 2 ;;
  esac
done
# App → "cargo package|its directory|its check table|its Android and iOS id". To add an app: a row. A `case`, not
# an associative array: macOS's bash is 3.2.
case $checks_app in
  widgets) app_row="widgets|examples/widgets|examples/widgets/a11y/expected.json|io.github.xuckless.parallax.widgets" ;;
  native-ui) app_row="native-ui-example|plugins/native-ui/example|plugins/native-ui/example/checks/expected.json|io.github.xuckless.parallax.nativeui.example" ;;
  *) echo "widgets-checks: no app $checks_app (widgets, native-ui)" >&2; exit 2 ;;
esac
IFS='|' read -r app_package app_dir app_table app_id <<< "$app_row"
target=${1:?usage: scripts/widgets-checks.sh [--app <name>] [--port <base>] [--device <id>] [--browser <name>] <wayland|x11|windows|android|ios|macos|web> [check…]}
shift
if [[ $target == wayland || $target == x11 ]] && ! $session; then
  atspi_private_session "$0" "${args[@]}"
fi
# One folder per app and target; web's per browser.
out=$target
[[ $target != web ]] || out=web-$browser
[[ $checks_app == widgets ]] || out=$checks_app-$out
export WIDGETS_OUT=$repo/target/widgets-checks/$out
mkdir -p "$WIDGETS_OUT"
python=${PYTHON:-python3}
# The drivers' `shot` step takes stable screenshots through shot-diff (crates/shot-diff).
export SHOT_DIFF=${SHOT_DIFF:-$repo/target/debug/shot-diff}
# Driver → how it runs: the backend, then the check filters or options. To add a driver: a row.
case $driver in
  widgets) checks() { "$python" -I "$repo/scripts/widgets-checks.py" --table "$repo/$app_table" "${ci[@]}" "$@"; } ;;
  presets) checks() { "$python" -I "$repo/scripts/presets-checks.py" "${@:2}" "$1"; } ;;
  *) echo "widgets-checks: no driver $driver (widgets, presets)" >&2; exit 2 ;;
esac

case $target in
  wayland | x11)
    # Weston from record-traces.sh (its setup builds hello too), then the AT-SPI bus; the demo on Wayland, or on the
    # Xwayland Weston starts.
    # shellcheck source=record-traces.sh
    source "$repo/scripts/record-traces.sh" "$target"
    # The checks do not scroll: an output as tall as the longest screen (the Lists screen ends near 950 px) puts
    # every row inside the window, where pointer and touch reach it (as android's tall display).
    "${target}_setup" --height=1200
    cargo build --quiet -p "$app_package"
    atspi_start_bus "$WIDGETS_OUT"
    trap weston_stop EXIT
    # native-ui's file pickers and Email answer through a stand-in portal on this private bus.
    if [[ $checks_app == native-ui ]]; then
      export PORTAL_MOCK_DIR=$WIDGETS_OUT/portal
      rm -rf "$PORTAL_MOCK_DIR" && mkdir -p "$PORTAL_MOCK_DIR"
      "$python" -I "$repo/scripts/portal-mock.py" "$PORTAL_MOCK_DIR" >"$WIDGETS_OUT/portal-mock.log" 2>&1 &
      portal_pid=$!
      trap 'kill $portal_pid 2>/dev/null; weston_stop' EXIT
      for _ in $(seq 50); do grep -q ready "$WIDGETS_OUT/portal-mock.log" && break; sleep 0.1; done
    fi
    export WESTON_ENV="${weston_env[*]}" WIDGETS_BIN=$repo/target/debug/$app_package
    export WESTON_SCREENSHOOTER=$weston_build/clients/weston-screenshooter
    if [[ $target == wayland ]]; then
      export WIDGETS_APP_ENV="${weston_env[*]}"
    else
      display=$(grep -o 'xserver listening on display :[0-9]*' "$work/weston.log" | grep -o ':[0-9]*$' | tail -1)
      export WIDGETS_APP_ENV="DISPLAY=${display:?Weston logged no Xwayland display}"
    fi
    checks atspi "$@"
    ;;
  windows)
    cargo build --quiet -p "$app_package" -p touch-inject
    # A display tall enough for the demo's 1000 px client area (widgets-checks.py's Uia.size); the old one comes
    # back on exit.
    inject=$repo/target/debug/touch-inject.exe
    display_was=$("$inject" display 1920 1080 100)
    trap '"$inject" display $display_was >/dev/null' EXIT
    WIDGETS_BIN=$(cygpath -w "$repo/target/debug/$app_package.exe") TOUCH_INJECT=$(cygpath -w "$repo/target/debug/touch-inject.exe") \
      checks uia "$@"
    ;;
  android)
    # shellcheck source=adb-helpers.sh
    source "$repo/scripts/adb-helpers.sh"
    serial=${device:-${ANDROID_SERIAL:-}}
    [[ -n $serial ]] || serial=$(only_device widgets-checks ANDROID_SERIAL)
    (cd "$repo/$app_dir" && cargo parallax build android) | tee "$WIDGETS_OUT/build.log"
    apk=$(sed -n 's/^cargo parallax: built //p' "$WIDGETS_OUT/build.log")
    # An install over the demo signed with another key (a release build) fails: uninstall it first, as `cargo
    # parallax run android` does.
    "$adb" -s "$serial" install -r "$apk" >/dev/null 2>&1 ||
      { "$adb" -s "$serial" uninstall "$app_id" >/dev/null; "$adb" -s "$serial" install "$apk" >/dev/null; }
    # The native-ui example's real picks (docs/native-ui-android.md): a text file and a photo in Download, where
    # DocumentsUI opens (it remembers the save row's folder), scanned into MediaStore for the photo picker.
    if [[ $checks_app == native-ui ]]; then
      printf 'Picked by the native-ui checks\n' > "$WIDGETS_OUT/picked.txt"
      "$python" -I -c '
import struct, sys, zlib
w = h = 64
raw = b"".join(b"\x00" + bytes([200, 60, 40]) * w for _ in range(h))
def chunk(kind, data): return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
open(sys.argv[1], "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
                              + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))' "$WIDGETS_OUT/picked.png"
      # The save row saves notes.txt; an earlier one would make DocumentsUI name it "notes (1).txt".
      "$adb" -s "$serial" shell rm -f '/sdcard/Download/notes*.txt'
      "$adb" -s "$serial" push "$WIDGETS_OUT/picked.txt" /sdcard/Download/picked.txt >/dev/null
      "$adb" -s "$serial" push "$WIDGETS_OUT/picked.png" /sdcard/Download/picked.png >/dev/null
      for file in Download/picked.txt Download/picked.png; do
        "$adb" -s "$serial" shell am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d "file:///sdcard/$file" >/dev/null
      done
    fi
    # uiautomator dumps only what is on screen and the harness does not scroll: a display as tall as the longest
    # screen (the Dates screen ends near 2200 px) shows every row. The device's own size comes back on exit.
    "$adb" -s "$serial" shell wm size 1080x4200
    trap '"$adb" -s "$serial" shell wm size reset' EXIT
    ADB=$adb ANDROID_SERIAL=$serial WIDGETS_COMPONENT=$app_id/io.github.xuckless.parallax.ParallaxActivity \
      checks android "$@"
    ;;
  ios)
    simulator=${device:-$(xcrun simctl list devices available --json | "$python" -c 'import json,sys; print(next(d["udid"] for ds in json.load(sys.stdin)["devices"].values() for d in ds if d["name"].startswith("iPhone")))')}
    udid=$(xcrun simctl list devices available --json | "$python" -c '
import json, sys
want = sys.argv[1]
print(next(d["udid"] for ds in json.load(sys.stdin)["devices"].values() for d in ds if want in (d["name"], d["udid"])))' "$simulator")
    port=${port_base:-10883}
    companion_pid='' run_pid=''
    trap 'for pid in $companion_pid $run_pid; do kill "$pid" 2>/dev/null || true; done' EXIT
    # `run ios` builds, installs and launches the demo; the checks relaunch it per row.
    "$repo/scripts/run-check.sh" --detach --log "$WIDGETS_OUT/run.log" "$repo/$app_dir" "window open" -- \
      cargo parallax run ios --simulator "$udid" | tee "$WIDGETS_OUT/run-check.txt"
    run_pid=$(sed -n 's/.*left running (pid \([0-9]*\)).*/\1/p' "$WIDGETS_OUT/run-check.txt")
    "${IDB_COMPANION_BIN:-idb_companion}" --udid "$udid" --grpc-port "$port" >"$WIDGETS_OUT/companion.log" 2>&1 &
    companion_pid=$!
    for _ in $(seq 1 30); do nc -z localhost "$port" 2>/dev/null && break; sleep 1; done
    "${IDB:-idb}" connect localhost "$port" >/dev/null
    IDB=${IDB:-idb} IOS_UDID=$udid WIDGETS_BUNDLE=$app_id checks idb "$@"
    ;;
  web)
    http=${port_base:-8790} cdp=$(( ${port_base:-9239} + 1 ))
    # A release build: every row loads the page afresh, and the debug .wasm is several times the size (wasm-opt
    # shrinks it further where binaryen is installed); a 304 from the server's cache then serves the unchanged one.
    "$repo/scripts/run-check.sh" --detach --log "$WIDGETS_OUT/server.log" "$repo/$app_dir" \
      "at http://127.0.0.1:$http/ " -- cargo parallax run web --release --port "$http" | tee "$WIDGETS_OUT/run-check.txt"
    pids=$(sed -n 's/.*left running (pid \([0-9]*\)).*/\1/p' "$WIDGETS_OUT/run-check.txt")
    trap 'kill $pids 2>/dev/null || true' EXIT
    case $browser in
      chromium)
        profile=$(mktemp -d "$WIDGETS_OUT/chrome-XXXXXX")
        "${CHROMIUM:-chromium-browser}" --headless=new --remote-debugging-port=$cdp --user-data-dir="$profile" \
          --window-size=412,915 --force-device-scale-factor=1 --touch-events=enabled about:blank \
          >"$WIDGETS_OUT/chrome.log" 2>&1 &
        pids="$pids $!"
        for _ in $(seq 60); do curl -sf "http://127.0.0.1:$cdp/json/version" >/dev/null && break; sleep 0.5; done
        WIDGETS_BROWSER=chromium:$cdp ;;
      firefox | firefox-touch) WIDGETS_BROWSER=$browser ;;
      *) echo "widgets-checks: --browser takes chromium, firefox or firefox-touch" >&2; exit 2 ;;
    esac
    WIDGETS_URL=http://127.0.0.1:$http/ WIDGETS_BROWSER=$WIDGETS_BROWSER checks web "$@"
    ;;
  macos)
    # A logged-in GUI session whose terminal has Accessibility access (System Settings → Privacy & Security →
    # Accessibility): the AX API reads and CGEvents drive. Over ssh there is none, so it is an owner check.
    cargo build --quiet -p "$app_package"
    swiftc -O -o "$WIDGETS_OUT/a11y-ax" "$repo/scripts/a11y-ax.swift"
    WIDGETS_BIN=$repo/target/debug/$app_package AX_TOOL=$WIDGETS_OUT/a11y-ax checks ax "$@"
    ;;
  *) echo "widgets-checks: no target $target" >&2; exit 2 ;;
esac
