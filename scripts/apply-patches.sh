#!/usr/bin/env bash
# Build build/gpui-patched/ from pristine upstream/ plus patches/*.patch, applied in sorted order, and
# build/accesskit-patched/ from pristine third_party/accesskit/upstream/ plus third_party/accesskit/patches/*.patch,
# then the fork crates the workspace builds on (build/parallax-gpui/, by fork-crates.sh). One command for a fresh
# clone. Patch paths are relative to their pristine tree (e.g. a/gpui-pre/src/app.rs, a/accesskit_macos/src/node.rs).
# build/ is generated and git-ignored: never edit it. Every run starts from a fresh copy.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

# Pristine tree → its patches → the tree they build. One row per fork; the GPUI fork's patches are filed against Zed,
# the AccessKit fork's never are (docs/accesskit-fork-crates.md).
trees=(
    "upstream patches build/gpui-patched"
    "third_party/accesskit/upstream third_party/accesskit/patches build/accesskit-patched"
)

shopt -s nullglob
for row in "${trees[@]}"; do
    read -r pristine patches out <<<"$row"
    rm -rf "$out"
    mkdir -p "$out"
    cp -a "$pristine/." "$out/"
    for patch in "$patches"/*.patch; do
        echo "applying $patch"
        git apply --directory="$out" "$patch" || { echo "error: $patch does not apply to $pristine/" >&2; exit 1; }
    done
    echo "built $out"
done
scripts/fork-crates.sh
