#!/usr/bin/env bash
# Builds and serves the site with the local-only pages (docs/site.md): the homepage, the docs and "Meet the presets"
# (site/web/presets.html: one island per look, a compare strip and the 0.6.1 widget gallery). The presets page is
# never deployed (pages.yml and docs-gen's ASSETS leave it out) until the owner signs the looks off.
# Usage: scripts/gallery-preview.sh [--release] [--port <n>] [--no-serve]
# Opens nothing; prints http://127.0.0.1:<port>/parallax/presets.html. Needs build/ (scripts/apply-patches.sh) and
# wasm-bindgen-cli on PATH at Cargo.lock's version (docs/cli-web.md).
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
profile=debug
cargo_profile=()
bindgen=(--debug)
port=8090
serve=1
while (($#)); do
  case "$1" in
    --release) profile=release; cargo_profile=(--release); bindgen=() ;;
    --port) port="${2:?--port takes a number}"; shift ;;
    --no-serve) serve=0 ;;
    *) echo "gallery-preview.sh: unknown argument $1" >&2; exit 2 ;;
  esac
  shift
done

cd "$root"
target="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
site="$target/site-preview/parallax"
rm -rf "$site"
cargo run -q -p docs-gen -- --guide guide --skill skills/parallax/SKILL.md --out "$site" --site-url https://xuckless.github.io/parallax/
# The demos' bundle with the gallery feature (the 3D viewport): cargo parallax build web takes no features, so this
# runs its two steps (cargo build --lib, wasm-bindgen --target web) itself.
cargo build -p guide-demos --lib --features gallery --target wasm32-unknown-unknown "${cargo_profile[@]}"
wasm-bindgen --target web --no-typescript --out-name guide_demos "${bindgen[@]}" --out-dir "$site/docs/pkg" \
  "$target/wasm32-unknown-unknown/$profile/guide_demos.wasm"
cp site/web/presets.html site/web/presets.js site/web/presets.css "$site/"
cargo run -q -p guide-demos --example look_tokens > "$site/looks.json"
echo "gallery-preview: http://127.0.0.1:$port/parallax/presets.html (homepage: http://127.0.0.1:$port/parallax/)"
if ((serve)); then
  cd "$site/.." && exec python3 -m http.server "$port" --bind 127.0.0.1
fi
