#!/usr/bin/env bash
# The android job's run check (docs/ci-gate5.md), on the one running emulator or device: hello through `cargo parallax
# run android`, debug, then release (R8-shrunk, signed with examples/hello/parallax.toml's [android.release] key,
# PARALLAX_KEYSTORE_PASSWORD set: scripts/throwaway-upload-key.sh); each passes when logcat shows its first frame.
# CI runs it inside the emulator runner; it runs the same locally.
#
# Usage: scripts/gate5-android.sh
# Needs: cargo-parallax on PATH (`cargo install --path crates/cli`), ANDROID_HOME and an NDK.
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
adb="${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}/platform-tools/adb"

pattern="parallax: first frame drawn on a"
for release in '' --release; do
  "$adb" logcat -c
  # Unquoted on purpose: empty is no argument.
  (cd "$repo/examples/hello" && cargo parallax run android $release)
  # Logcat is polled, never streamed (android-smoke.sh says why). The line must show within 90 s, or the run fails.
  deadline=$((SECONDS + 90))
  until "$adb" logcat -d | grep -qF -- "$pattern"; do
    if ((SECONDS >= deadline)); then
      echo "gate5-android: FAIL: no \"$pattern\" in logcat within 90 s; the app's lines:" >&2
      "$adb" logcat -d | grep -E "parallax|AndroidRuntime" | tail -n 40 >&2 || true
      exit 1
    fi
    sleep 1
  done
  echo "gate5-android: ok: hello ${release:-debug}"
done
