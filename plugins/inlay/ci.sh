#!/usr/bin/env bash
# The inlay plugins' and parallax-passkeys' native checks on Android, run by hand (docs/ci-local.md): all their Kotlin
# compiles, in the native islands library and the host app that shows it. Their Swift is CI's macos and ios jobs'
# (docs/ci.md). Needs ANDROID_HOME, ANDROID_NDK_HOME and a JDK 17+.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cargo build --manifest-path "$root/Cargo.toml" -p cargo-parallax
PATH="${CARGO_TARGET_DIR:-$root/target}/debug:$PATH" "$root/scripts/inlay-native-code-build.sh" android
