#!/usr/bin/env bash
# Live system colours on Linux (docs/system-colors.md): examples/widgets in headless Weston on a private D-Bus session
# whose desktop portal is scripts/portal-mock.py. The check changes the portal's accent, contrast and colour scheme
# live (SettingChanged, as GNOME's Settings app does) and, after each, waits for the demo's log of the new snapshot and
# screenshots the window: its "Accent" chip beside the theme switch must be the new accent.
#
# With `web`, the demo runs in Playwright's Chromium instead (system-colors-web.mjs): the page's colour scheme and
# contrast switch live; browsers have no accent event.
#
# Usage: scripts/system-colors-checks.sh [web]
# Needs: wayland: what widgets-checks.sh needs for wayland (Weston's build, dbus-run-session), python3 with gi.
#        web: cargo-parallax, Node 22 and Playwright in PLAYWRIGHT_DIR (docs/web-text-input.md).
# Output: target/system-colors-checks/: the app's and the mock's logs, before.png, accent.png, contrast.png, dark.png;
#         web: web-light.png, web-dark.png, web-dark-contrast.png.
set -euo pipefail
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
if [[ ${1:-} == web ]]; then
  out=$repo/target/system-colors-checks
  mkdir -p "$out"
  "$repo/scripts/run-check.sh" --detach --log "$out/server.log" "$repo/examples/widgets" \
    "at http://127.0.0.1:8790/ " -- cargo parallax run web --port 8790 | tee "$out/run-check.txt"
  pids=$(sed -n 's/.*left running (pid \([0-9]*\)).*/\1/p' "$out/run-check.txt")
  trap 'kill $pids 2>/dev/null || true' EXIT
  node "$repo/scripts/system-colors-web.mjs" http://127.0.0.1:8790/ "$out"
  exit
fi
# shellcheck source=atspi-session.sh
source "$repo/scripts/atspi-session.sh"
if [[ ${1:-} != --session ]]; then
  atspi_private_session "$0"
fi
out=$repo/target/system-colors-checks
rm -rf "$out" && mkdir -p "$out/portal"
python=${PYTHON:-python3}

# shellcheck source=record-traces.sh
source "$repo/scripts/record-traces.sh" wayland
wayland_setup --width=420 --height=760
cargo build --quiet -p widgets
"$python" -I "$repo/scripts/portal-mock.py" "$out/portal" >"$out/portal-mock.log" 2>&1 &
portal_pid=$!
trap 'kill $portal_pid 2>/dev/null; weston_stop' EXIT
for _ in $(seq 50); do grep -q ready "$out/portal-mock.log" && break; sleep 0.1; done
grep -q ready "$out/portal-mock.log" || { echo "system-colors-checks: the portal mock did not start" >&2; exit 1; }

env -u DISPLAY "${weston_env[@]}" "$repo/target/debug/widgets" 2>"$out/widgets.log" &

# Waits until the demo has logged $1 snapshots (the observer logs each), then screenshots the window to $2.
snapshots=0
expect_snapshot() {
  snapshots=$1
  for _ in $(seq 100); do
    (($(grep -c 'widgets: system colours' "$out/widgets.log") >= snapshots)) && break
    sleep 0.1
  done
  (($(grep -c 'widgets: system colours' "$out/widgets.log") >= snapshots)) ||
    { echo "system-colors-checks: no snapshot $snapshots, see $out/widgets.log" >&2; exit 1; }
  sleep 0.5 # the frame after the snapshot
  weston_screenshot "$out/$2"
  grep 'widgets: system colours' "$out/widgets.log" | tail -1 | sed 's/.*widgets: /  /'
}
# Writes one setting change for the mock to store and announce.
change() {
  printf '{"namespace": "org.freedesktop.appearance", "key": "%s", "signature": "%s", "value": %s}' "$1" "$2" "$3" \
    >"$out/portal/setting.tmp"
  mv "$out/portal/setting.tmp" "$out/portal/setting"
}
# The accent chip's colour on screen: present (≥ 200 px) or absent.
has_colour() {
  local count
  count=$("$python" -I "$repo/scripts/pixels.py" "$out/$1" count "$2")
  echo "  $1: $count px of #$2"
  (($3 ? count >= 200 : count < 200)) || { echo "system-colors-checks: $1 #$2 expected $3" >&2; exit 1; }
}

# Snapshot 1 is the role table's (before the portal answers), 2 the portal's first answer: GNOME's default blue.
expect_snapshot 2 before.png
has_colour before.png 3584e4 1
# GNOME's red accent (#e01b24), live.
change accent-color '(ddd)' '[0.878, 0.106, 0.141]'
expect_snapshot 3 accent.png
has_colour accent.png e01b24 1
has_colour accent.png 3584e4 0
grep 'widgets: system colours' "$out/widgets.log" | tail -1 | grep -q 'Accent #E01B24' ||
  { echo "system-colors-checks: the snapshot did not carry the new accent" >&2; exit 1; }
# High contrast, live.
change contrast u 1
expect_snapshot 4 contrast.png
grep 'widgets: system colours' "$out/widgets.log" | tail -1 | grep -q 'contrast more' ||
  { echo "system-colors-checks: the snapshot did not carry the contrast" >&2; exit 1; }
# Dark: GPUI's own portal listener changes the window's appearance; the dark column of the role table follows.
change color-scheme u 1
expect_snapshot 5 dark.png
grep 'widgets: system colours' "$out/widgets.log" | tail -1 | grep -q 'Background #222226' ||
  { echo "system-colors-checks: the snapshot did not follow the dark appearance" >&2; exit 1; }
echo "system-colors-checks: passed; screenshots in $out"
