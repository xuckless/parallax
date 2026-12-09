#!/usr/bin/env bash
# Build build/gpui-patched/ from pristine upstream/ plus patches/*.patch, applied in sorted order, and
# build/accesskit-patched/ from pristine third_party/accesskit/upstream/ plus third_party/accesskit/patches/*.patch,
# then the fork crates the workspace builds on (build/parallax-gpui/, by fork-crates.sh). One command for a fresh
# clone. Patch paths are relative to their pristine tree (e.g. a/gpui/src/app.rs, a/accesskit_macos/src/node.rs).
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
# upstream/ must be exactly what sync-upstream.sh vendored: every file its crate's .cargo-checksum.json lists (one
# "path": "sha256" entry per line), unchanged, and no other file. Portable to macOS's sha256sum: short options only,
# the list on stdin as "-" (it reads no implicit stdin); its "OK" lines are dropped, so only failures print.
for crate in upstream/*/; do
    sums="$(sed -n '/^"files": {$/,/^},$/ s/^"\(.*\)": "\([0-9a-f]\{64\}\)",\{0,1\}$/\2  \1/p' "$crate.cargo-checksum.json")"
    [[ -n $sums ]] || { echo "error: $crate has no .cargo-checksum.json (rerun scripts/sync-upstream.sh)" >&2; exit 1; }
    checked="$(cd "$crate" && sha256sum -c - <<<"$sums" 2>&1)" || {
        sed '/: OK$/d' <<<"$checked" >&2
        echo "error: $crate differs from what sync-upstream.sh vendored; never hand-edit upstream/" >&2
        exit 1
    }
    extra="$(comm -13 <(cut -c67- <<<"$sums" | LC_ALL=C sort) \
        <(cd "$crate" && find . -type f ! -name .cargo-checksum.json | sed 's|^\./||' | LC_ALL=C sort))"
    [[ -z $extra ]] || { printf 'error: files added to %s:\n%s\n' "$crate" "$extra" >&2; exit 1; }
done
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
