#!/usr/bin/env bash
# Builds (scripts/docs-site.sh --gallery) and serves the site with the local-only pages (docs/site.md): the homepage,
# the docs and "Meet the presets" (one island per look, a compare strip and the 0.6.1 widget gallery). The presets
# page is never deployed (pages.yml and docs-gen's ASSETS leave it out) until the owner signs the looks off.
# Usage: scripts/gallery-preview.sh [--release] [--port <n>] [--no-serve]
# Opens nothing; prints http://127.0.0.1:<port>/parallax/presets.html. Needs what docs-site.sh needs.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
release=()
port=8090
serve=1
while (($#)); do
  case "$1" in
    --release) release=(--release) ;;
    --port) port="${2:?--port takes a number}"; shift ;;
    --no-serve) serve=0 ;;
    *) echo "gallery-preview.sh: unknown argument $1" >&2; exit 2 ;;
  esac
  shift
done

cd "$root"
target="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
scripts/docs-site.sh "$target/site-preview/parallax" --gallery "${release[@]}"
echo "gallery-preview: http://127.0.0.1:$port/parallax/presets.html (homepage: http://127.0.0.1:$port/parallax/)"
if ((serve)); then
  cd "$target/site-preview" && exec python3 -m http.server "$port" --bind 127.0.0.1
fi
