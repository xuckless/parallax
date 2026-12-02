#!/usr/bin/env bash
# Gate 5 on Android (docs/ci-gate5.md), on the one running emulator or device: hello through `cargo parallax run
# android` and android-smoke.sh's steps, debug, then release (R8-shrunk, signed with examples/hello/parallax.toml's
# [android.release] key, PARALLAX_KEYSTORE_PASSWORD set: scripts/throwaway-upload-key.sh); then native-view with
# `-- --no-view`, which passes only when logcat shows the line that Intent extra causes; then the motion demo's
# no-idle-frames check (motion-idle-check.sh android) and Gate 8's widget checks (widgets-checks.sh android). CI's
# gate5-android job runs it inside the emulator runner;
# it runs the same locally.
#
# Usage: scripts/gate5-android.sh
# Needs: cargo-parallax on PATH (`cargo install --path crates/cli`) and what android-smoke.sh needs.
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
adb="${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}/platform-tools/adb"

(cd "$repo/examples/hello" && cargo parallax run android)
"$repo/scripts/android-smoke.sh"
"$repo/scripts/android-smoke.sh" --release

"$adb" logcat -c
(cd "$repo/examples/native-view" && cargo parallax run android -- --no-view)
# Logcat is polled, never streamed (android-smoke.sh says why). Each line must show within 90 s, or the run fails.
for pattern in "native-view: window open" "no native view: no-view"; do
  deadline=$((SECONDS + 90))
  until "$adb" logcat -d | grep -qF -- "$pattern"; do
    if ((SECONDS >= deadline)); then
      echo "gate5-android: FAIL: no \"$pattern\" in logcat within 90 s; native-view's lines:" >&2
      "$adb" logcat -d | grep -F "native-view" | tail -n 20 >&2 || true
      exit 1
    fi
    sleep 1
  done
  echo "gate5-android: ok: \"$pattern\""
done

# Gate 7: the motion demo draws no frame while idle (docs/motion-idle-check.md).
"$repo/scripts/motion-idle-check.sh" android

# Gate 8: every widget of examples/widgets by touch, mouse and keyboard, read through uiautomator
# (docs/widgets-checks.md).
"$repo/scripts/widgets-checks.sh" android
