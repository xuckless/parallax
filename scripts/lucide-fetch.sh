#!/usr/bin/env bash
# Fetch Lucide's icon sources (icons/*.svg and icons/*.json, plus LICENSE) at one release tag into
# target/lucide/<tag>/ (git-ignored, a cache) for the parallax-icons generator. Never commit the cache: only the
# generated Rust is checked in, so crates.io builds never fetch.
# Usage: scripts/lucide-fetch.sh <tag>       e.g. scripts/lucide-fetch.sh 0.265.0
# Then:  cargo run -p parallax-icons-gen -- <tag>      (docs/icons.md)
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
die() { echo "lucide-fetch: $*" >&2; exit 1; }
[[ $# == 1 ]] || die "usage: scripts/lucide-fetch.sh <tag>"
tag=$1
out="$root/target/lucide/$tag"

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
curl -sSfL -o "$scratch/lucide.tar.gz" "https://github.com/lucide-icons/lucide/archive/refs/tags/$tag.tar.gz" \
  || die "cannot download tag $tag"
tar -xzf "$scratch/lucide.tar.gz" -C "$scratch" --wildcards '*/icons/*.svg' '*/icons/*.json' '*/LICENSE'
src="$(echo "$scratch"/lucide-*)"
rm -rf "$out"
mkdir -p "$out"
mv "$src/icons" "$src/LICENSE" "$out/"
echo "lucide-fetch: $(find "$out/icons" -name '*.svg' | wc -l) icons at $tag in $out"
