#!/usr/bin/env bash
# parallax-native-ui's native checks, run by CI's plugin job after its cargo steps (docs/ci-tiers.md#plugins): the
# iOS Swift parses (`swiftc -parse` needs no SDK; the Objective-C and the link are the native-ui-ios device job's, on
# macOS) and the Android Java's Robolectric tests (docs/native-ui-android.md; Java 17+ and ANDROID_HOME, as
# scripts/java-test.sh). To add a check: a line. Extra args go to Gradle.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
swiftc -parse "$root"/plugins/native-ui/ios/*.swift
"$root/scripts/java-test.sh" --project "$root/plugins/native-ui/android/java-tests" "${@:-test}"
