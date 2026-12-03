#!/usr/bin/env bash
# parallax-native-ui's native checks, run by CI's plugin job after its cargo steps (docs/ci-tiers.md#plugins):
# the Android Java's Robolectric tests (docs/native-ui-android.md). Needs Java 17+ and ANDROID_HOME, as
# scripts/java-test.sh does. Extra args go to Gradle.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
"$root/scripts/java-test.sh" --project "$root/plugins/native-ui/android/java-tests" "${@:-test}"
