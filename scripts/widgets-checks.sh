#!/usr/bin/env bash
# Gate 8's per-widget checks on one target (docs/widgets-checks.md): sets the target up, then widgets-checks.py
# replays examples/widgets/a11y/expected.json's rows there with the target's own input tools (Weston's test plugin,
# touch-inject, adb input, idb, Playwright) and reads each result through its screen-reader API (AT-SPI, UI
# Automation, uiautomator, idb, parallax-web's semantics DOM).
#
# Usage: scripts/widgets-checks.sh wayland | x11            Weston headless, AT-SPI (as a11y-checks.sh)
#        scripts/widgets-checks.sh windows                  Git Bash on a desktop session (as windows-touch-checks.sh)
#        scripts/widgets-checks.sh android [<serial>]       a running emulator (ANDROID_SERIAL or the only device)
#        scripts/widgets-checks.sh ios [<simulator>]        macOS: an iOS simulator (default: the first iPhone)
#        scripts/widgets-checks.sh web chromium|firefox|firefox-touch   the demo served by `cargo parallax run web`
#   Any further arguments pick checks: rows whose "widget/input/name" contains one ("popover", "touch").
#   --port <base> (before the target) moves the local ports so parallel runs don't collide: web serves on <base> and
#   Chromium's debugging port is <base>+1 (default 8790 and 9240); ios's idb companion listens on <base> (default 10883).
# Needs: cargo-parallax on PATH for android, ios and web; wayland, x11: what a11y-checks.sh needs; android:
#        ANDROID_HOME; ios: idb and idb_companion (IDB, IDB_COMPANION_BIN as ios-a11y-checks.sh); web: Node 22,
#        Playwright in PLAYWRIGHT_DIR (docs/web-text-input.md), Chromium (CHROMIUM names it). macOS has no automated
#        run: the AX API needs Accessibility access, so it is an owner check (docs/widgets-checks.md#owner-checks).
# Output: target/widgets-checks/<target>/ (the app's log, each failed check's dump).
set -euo pipefail
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
# shellcheck source=atspi-session.sh
source "$repo/scripts/atspi-session.sh"
session=false port_base=''
while [[ ${1:-} == --* ]]; do
  case $1 in
    --session) session=true; shift ;;
    --port) port_base=${2:?--port takes a base port}; shift 2 ;;
    *) echo "widgets-checks: unknown option $1" >&2; exit 2 ;;
  esac
done
target=${1:?usage: scripts/widgets-checks.sh <wayland|x11|windows|android|ios|web> [args] [check…]}
shift
if [[ $target == wayland || $target == x11 ]] && ! $session; then
  atspi_private_session "$0" "$target" "$@"
fi
export WIDGETS_OUT=$repo/target/widgets-checks/$target
mkdir -p "$WIDGETS_OUT"
python=${PYTHON:-python3}
checks() { "$python" -I "$repo/scripts/widgets-checks.py" "$@"; }

case $target in
  wayland | x11)
    # Weston from record-traces.sh (its setup builds hello too), then the AT-SPI bus; the demo on Wayland, or on the
    # Xwayland Weston starts.
    # shellcheck source=record-traces.sh
    source "$repo/scripts/record-traces.sh" "$target"
    "${target}_setup"
    cargo build --quiet -p widgets
    atspi_start_bus "$WIDGETS_OUT"
    trap 'kill $(jobs -p) 2>/dev/null; rm -rf "$weston_runtime"' EXIT
    export WESTON_ENV="${weston_env[*]}" WIDGETS_BIN=$repo/target/debug/widgets
    if [[ $target == wayland ]]; then
      export WIDGETS_APP_ENV="${weston_env[*]}"
    else
      display=$(grep -o 'xserver listening on display :[0-9]*' "$work/weston.log" | grep -o ':[0-9]*$' | tail -1)
      export WIDGETS_APP_ENV="DISPLAY=${display:?Weston logged no Xwayland display}"
    fi
    checks atspi "$@"
    ;;
  windows)
    cargo build --quiet -p widgets -p touch-inject
    WIDGETS_BIN=$(cygpath -w "$repo/target/debug/widgets.exe") TOUCH_INJECT=$(cygpath -w "$repo/target/debug/touch-inject.exe") \
      checks uia "$@"
    ;;
  android)
    # shellcheck source=adb-helpers.sh
    source "$repo/scripts/adb-helpers.sh"
    serial=${1:-${ANDROID_SERIAL:-}}
    [[ $# == 0 ]] || shift
    [[ -n $serial ]] || serial=$(only_device widgets-checks ANDROID_SERIAL)
    (cd "$repo/examples/widgets" && cargo parallax build android) | tee "$WIDGETS_OUT/build.log"
    "$adb" -s "$serial" install -r "$(sed -n 's/^cargo parallax: built //p' "$WIDGETS_OUT/build.log")" >/dev/null
    ADB=$adb ANDROID_SERIAL=$serial WIDGETS_COMPONENT=io.github.xuckless.parallax.widgets/io.github.xuckless.parallax.ParallaxActivity \
      checks android "$@"
    ;;
  ios)
    simulator=${1:-$(xcrun simctl list devices available --json | "$python" -c 'import json,sys; print(next(d["udid"] for ds in json.load(sys.stdin)["devices"].values() for d in ds if d["name"].startswith("iPhone")))')}
    [[ $# == 0 ]] || shift
    udid=$(xcrun simctl list devices available --json | "$python" -c '
import json, sys
want = sys.argv[1]
print(next(d["udid"] for ds in json.load(sys.stdin)["devices"].values() for d in ds if want in (d["name"], d["udid"])))' "$simulator")
    port=${port_base:-10883}
    companion_pid='' run_pid=''
    trap 'for pid in $companion_pid $run_pid; do kill "$pid" 2>/dev/null || true; done' EXIT
    # `run ios` builds, installs and launches the demo; the checks relaunch it per row.
    "$repo/scripts/run-check.sh" --detach --log "$WIDGETS_OUT/run.log" "$repo/examples/widgets" "window open" -- \
      cargo parallax run ios --simulator "$udid" | tee "$WIDGETS_OUT/run-check.txt"
    run_pid=$(sed -n 's/.*left running (pid \([0-9]*\)).*/\1/p' "$WIDGETS_OUT/run-check.txt")
    "${IDB_COMPANION_BIN:-idb_companion}" --udid "$udid" --grpc-port "$port" >"$WIDGETS_OUT/companion.log" 2>&1 &
    companion_pid=$!
    for _ in $(seq 1 30); do nc -z localhost "$port" 2>/dev/null && break; sleep 1; done
    "${IDB:-idb}" connect localhost "$port" >/dev/null
    IDB=${IDB:-idb} IOS_UDID=$udid WIDGETS_BUNDLE=io.github.xuckless.parallax.widgets checks idb "$@"
    ;;
  web)
    browser=${1:?usage: scripts/widgets-checks.sh web chromium|firefox|firefox-touch [check…]}
    shift
    http=${port_base:-8790} cdp=$(( ${port_base:-9239} + 1 ))
    "$repo/scripts/run-check.sh" --detach --log "$WIDGETS_OUT/server.log" "$repo/examples/widgets" \
      "at http://127.0.0.1:$http/ " -- cargo parallax run web --port "$http" | tee "$WIDGETS_OUT/run-check.txt"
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
      *) echo "widgets-checks: web takes chromium, firefox or firefox-touch" >&2; exit 2 ;;
    esac
    WIDGETS_URL=http://127.0.0.1:$http/ WIDGETS_BROWSER=$WIDGETS_BROWSER checks web "$@"
    ;;
  macos)
    echo "widgets-checks: macOS is an owner check: the AX API needs Accessibility access (docs/widgets-checks.md#owner-checks)" >&2
    exit 2
    ;;
  *) echo "widgets-checks: no target $target" >&2; exit 2 ;;
esac
