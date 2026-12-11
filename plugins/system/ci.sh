#!/usr/bin/env bash
# parallax-system's native checks, run by CI's plugin job after its cargo steps (docs/ci-tiers.md#plugins): the
# iOS Swift parses (`swiftc -parse` needs no SDK; the Objective-C and the link are the system-ios device job's, on
# macOS) and the Android Java's Robolectric tests (docs/system-android.md; Java 17+ and ANDROID_HOME, as
# scripts/java-test.sh). To add a check: a line. Extra args go to Gradle.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
swiftc -parse "$root"/plugins/system/ios/*.swift
"$root/scripts/java-test.sh" --project "$root/plugins/system/android/java-tests" "${@:-test}"
