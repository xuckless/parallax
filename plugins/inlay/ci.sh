#!/usr/bin/env bash
# The plugins' Android code compiled by hand, as CI's android job does (docs/ci.md): the inlays' and passkeys' Kotlin in
# the native islands library and the host app that shows it, every other plugin's in an app. Needs ANDROID_HOME, ANDROID_NDK_HOME and a JDK 17+.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cargo build --manifest-path "$root/Cargo.toml" -p cargo-parallax
PATH="${CARGO_TARGET_DIR:-$root/target}/debug:$PATH" "$root/scripts/inlay-native-code-build.sh" android
