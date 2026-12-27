#!/usr/bin/env bash
# Gate 7's no-idle-frames check (docs/motion-idle-check.md): runs examples/motion, whose window opens playing its
# curves, and passes only when the demo's idle meter logs `motion: idle frames 0 over 2000 ms` after the animation
# settled, with the animation itself drawn first (`idle window starts, F frames so far`, F > 1; not judged when the
# app logs `reduce_motion: true`, where the curves snap). Wayland also counts
# the app's wl_surface commits in that window (WAYLAND_DEBUG), the web the browser's rAF callbacks: both must be 0.
#
# Usage: scripts/motion-idle-check.sh wayland | x11            in a private headless GNOME Shell (linux-run-check.sh)
#        scripts/motion-idle-check.sh macos | windows          the host's desktop (run-check.sh)
#        scripts/motion-idle-check.sh ios <simulator udid>     `cargo parallax run ios --simulator`
#        scripts/motion-idle-check.sh android [<serial>]       `cargo parallax run android`, then logcat
#        scripts/motion-idle-check.sh web <url> <chromium>     a served demo (`cargo parallax run web`) in a fresh
#                                                              headless Chromium, through motion-idle-check.mjs
# Needs: cargo-parallax on PATH (`cargo install --path crates/cli`) and each target's own needs (docs/ci-gate5.md).
# Logs go to target/motion-idle-check/ (Linux: target/linux-run-check/motion*/).
set -uo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
target=${1:?usage: scripts/motion-idle-check.sh <wayland|x11|macos|windows|ios|android|web> [args]}
shift
out=$repo/target/motion-idle-check
mkdir -p "$out"

# Pass or fail on a log holding the demo's lines; the last measurement counts. With the OS's reduce motion on (the
# Android host logs `reduce_motion: true`; CI's emulator runs with animations off) the curves snap, so only the idle
# half is judged: nothing is animated before it.
verdict() {
  local before idle
  before=$(grep -ao 'motion: idle window starts, [0-9]* frames' "$1" | tail -n 1 | grep -o '[0-9]*' | tail -n 1)
  idle=$(grep -ao 'motion: idle frames [0-9]*' "$1" | tail -n 1 | grep -o '[0-9]*$')
  echo "motion-idle-check $target: ${idle:-no} frames while idle, ${before:-no} frames before (the animation)"
  if grep -aqF 'reduce_motion: true' "$1"; then
    echo "motion-idle-check $target: reduce motion is on, so the animation before is not judged"
    [[ $idle == 0 ]]
  else
    [[ $idle == 0 && ${before:-0} -gt 1 ]]
  fi
}

case $target in
  wayland | x11)
    option=() log=$repo/target/linux-run-check/motion/app.log
    [[ $target == x11 ]] && option=(--x11) log=$repo/target/linux-run-check/motion-x11/app.log
    # libwayland logs every request on stderr, in order with the app's own lines.
    WAYLAND_DEBUG=client "$repo/scripts/linux-run-check.sh" ${option[@]+"${option[@]}"} motion "motion: idle frames" || exit 1
    verdict "$log" || exit 1
    if [[ $target == wayland ]]; then
      commits=$(awk '/motion: idle window starts/ { on = 1 } on && /wl_surface#[0-9]+\.commit\(/ { n++ }
        /motion: idle frames/ { on = 0 } END { print n + 0 }' "$log")
      echo "motion-idle-check wayland: $commits wl_surface commits while idle"
      ((commits == 0)) || exit 1
    fi
    ;;
  macos | windows)
    "$repo/scripts/run-check.sh" --log "$out/$target.log" "$repo/examples/motion" "motion: idle frames" -- \
      cargo parallax run "$target" || exit 1
    verdict "$out/$target.log"
    ;;
  ios)
    simulator=${1:?usage: scripts/motion-idle-check.sh ios <simulator udid>}
    "$repo/scripts/run-check.sh" --log "$out/ios.log" "$repo/examples/motion" "motion: idle frames" -- \
      cargo parallax run ios --simulator "$simulator" || exit 1
    verdict "$out/ios.log"
    ;;
  android)
    adb="${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}/platform-tools/adb"
    device=() serial=()
    [[ -n ${1:-} ]] && device=(--device "$1") serial=(-s "$1")
    "$adb" ${serial[@]+"${serial[@]}"} logcat -c
    (cd "$repo/examples/motion" && cargo parallax run android ${device[@]+"${device[@]}"}) || exit 1
    # Logcat is polled, never streamed (android-smoke.sh says why).
    deadline=$((SECONDS + 120))
    until "$adb" ${serial[@]+"${serial[@]}"} logcat -d | grep -F "motion:" >"$out/android.log" && grep -qF "motion: idle frames" "$out/android.log"; do
      ((SECONDS < deadline)) || { echo "motion-idle-check android: FAIL: no idle line in logcat within 120 s" >&2; exit 1; }
      sleep 1
    done
    verdict "$out/android.log"
    ;;
  web)
    url=${1:?usage: scripts/motion-idle-check.sh web <url> <chromium>} chromium=${2:?usage: scripts/motion-idle-check.sh web <url> <chromium>}
    profile=$(mktemp -d "$out/chrome-XXXXXX")
    CHROMIUM=$chromium "$repo/scripts/chrome.sh" --remote-debugging-port=9230 --user-data-dir="$profile" --window-size=420,720 \
      about:blank >"$out/chrome.log" 2>&1 &
    pid=$!
    for _ in $(seq 60); do curl -sf http://127.0.0.1:9230/json/version >/dev/null && break; sleep 0.5; done
    node "$repo/scripts/motion-idle-check.mjs" "$url" 9230
    status=$?
    kill $pid; wait $pid 2>/dev/null
    rm -rf "$profile" 2>/dev/null  # the killed browser's helpers may still be writing it
    exit $status
    ;;
  *) echo "motion-idle-check: no target $target" >&2; exit 2 ;;
esac
