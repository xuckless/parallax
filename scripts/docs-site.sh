#!/usr/bin/env bash
# Builds the GitHub Pages site into <site dir> (docs/site.md, docs/docs-site.md): docs-gen writes the static
# homepage, docs/, llms.txt, llms-full.txt and skill.md; guide-demos is built for the web (`cargo parallax build web`)
# and its pkg/ copied to docs/pkg/, where the pages load it.
# Usage: scripts/docs-site.sh <site dir> [--release] [--site-url <url>]
# Needs: build/ (scripts/apply-patches.sh), cargo-parallax and wasm-bindgen-cli on PATH (docs/cli-web.md).
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
site="${1:?usage: scripts/docs-site.sh <site dir> [--release] [--site-url <url>]}"
shift
release=()
site_url="https://xuckless.github.io/parallax/"
while (($#)); do
  case "$1" in
    --release) release=(--release) ;;
    --site-url) site_url="${2:?--site-url takes a URL}"; shift ;;
    *) echo "docs-site.sh: unknown argument $1" >&2; exit 2 ;;
  esac
  shift
done
mkdir -p "$site"
site="$(cd "$site" && pwd)"

cd "$root"
rm -rf "$site/docs"
cargo run -p docs-gen -- --guide guide --skill skills/parallax/SKILL.md --out "$site" --site-url "$site_url"
(cd guide/demos && cargo parallax build web "${release[@]}")
target="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
cp -r "$target/parallax/web/guide-demos/pkg" "$site/docs/pkg"
echo "docs-site: $site/docs"
