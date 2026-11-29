#!/usr/bin/env bash
# Vendor one AccessKit adapter crate pristine into third_party/accesskit/upstream/<crate>/ from crates.io, checked
# against the sparse index's checksum, and rewrite its line in third_party/accesskit/upstream/UPSTREAM. Run it when
# upstream GPUI moves to a new accesskit_macos / accesskit_windows version, then rebase third_party/accesskit/patches/
# and bump the fork revision (docs/accesskit-fork-crates.md). Never edit the vendored copies by hand.
# Usage: scripts/sync-accesskit.sh <crate> <version>     e.g. scripts/sync-accesskit.sh accesskit_macos 0.26.3
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
vendor="$root/third_party/accesskit/upstream"

die() { echo "sync-accesskit: $*" >&2; exit 1; }
[[ $# == 2 ]] || die "usage: scripts/sync-accesskit.sh <crate> <version>"
crate=$1 version=$2
grep -q "^$crate " "$vendor/UPSTREAM" || die "$crate has no line in $vendor/UPSTREAM (add one by hand for a new crate)"

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
curl -sSfL -o "$scratch/index" "https://index.crates.io/${crate:0:2}/${crate:2:2}/$crate" || die "cannot read the index"
sum="$(jq -r --arg v "$version" 'select(.vers == $v) | .cksum' "$scratch/index")"
[[ $sum =~ ^[0-9a-f]{64}$ ]] || die "$crate $version is not on crates.io"
curl -sSfL -o "$scratch/crate" "https://static.crates.io/crates/$crate/$crate-$version.crate" || die "cannot download"
[[ $(sha256sum "$scratch/crate" | cut -d' ' -f1) == "$sum" ]] || die "checksum mismatch for $crate $version"

tar -xzf "$scratch/crate" -C "$scratch"
rm -rf "${vendor:?}/$crate"
mv "$scratch/$crate-$version" "$vendor/$crate"
sed -i -E "s/^$crate +[^ ]+ +[0-9a-f]{64} +.*$/$(printf '%-17s' "$crate") $version  $sum  $crate-v$version/" \
    "$vendor/UPSTREAM"
echo "vendored $crate $version into $vendor/$crate; its commit goes in third_party/accesskit/PORTED.md"
