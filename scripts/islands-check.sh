#!/usr/bin/env bash
# The docs site's islands in headless Chromium (docs/web-islands.md): serves a site docs-site.sh built and runs
# islands-check.mjs on the page with the most demos (all live at once, each its own window) and on the page with an
# animating demo (it draws in view; with every island out of view nothing draws, no animation frame runs).
# Usage: scripts/islands-check.sh <site dir>   (the directory holding parallax/docs/, as docs-site.sh's argument's parent)
# CHROMIUM names the browser (default chromium-browser); PORT the server's port (default 8790). Exits 1 on a failure.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
site="${1:?usage: scripts/islands-check.sh <site dir>}"
port="${PORT:-8790}"
debug_port=9290
work="$(mktemp -d)"
cleanup() { kill "${server:-}" "${browser:-}" 2>/dev/null || true; sleep 1; rm -rf "$work" || true; }
trap cleanup EXIT

python3 -m http.server "$port" --bind 127.0.0.1 --directory "$site" > /dev/null 2>&1 &
server=$!
# Page → the island that animates (empty: none). Add a row to check another page.
pages=(
  "widgets-overlays.html:"
  "widgets-sliders.html:spinner"
)
failed=0
for row in "${pages[@]}"; do
  page="${row%%:*}" animating="${row#*:}"
  "${CHROMIUM:-chromium-browser}" --headless=new --remote-debugging-port=$debug_port --user-data-dir="$work/$page" \
    --no-first-run --window-size=1280,900 --force-device-scale-factor=1 about:blank > /dev/null 2>&1 &
  browser=$!
  for _ in $(seq 60); do curl -sf "http://127.0.0.1:$debug_port/json/version" > /dev/null && break; sleep 0.5; done
  echo "== $page"
  node "$root/scripts/islands-check.mjs" "http://127.0.0.1:$port/parallax/docs/$page" $debug_port $animating || failed=1
  kill $browser; wait $browser 2>/dev/null || true
done
exit $failed
