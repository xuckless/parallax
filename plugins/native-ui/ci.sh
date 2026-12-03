#!/usr/bin/env bash
# parallax-native-ui's own CI checks (docs/ci-tiers.md#plugins), run after the plugin row's clippy and tests on the
# Linux runner: the iOS Swift parses (`swiftc -parse` needs no SDK; the Objective-C and the link are the native-ui-ios
# device job's, on macOS). To add a check: a line.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
swiftc -parse ios/*.swift
