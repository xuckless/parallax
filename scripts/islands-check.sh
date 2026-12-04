#!/usr/bin/env bash
# The docs site's islands in headless Chromium (docs/web-islands.md): serves a site docs-site.sh built and runs
# islands-check.mjs on the page with the most demos (all live at once, each its own window), on the page with an
# animating demo (it draws in view; with every island out of view nothing draws, no animation frame runs), and on a
# page it writes with 24 islands, more than Chromium's 16 WebGL contexts (the live-window cap holds, none is lost).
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

# The server's root: the site, and the many-islands page beside it.
www="$work/www"
mkdir -p "$www"
ln -s "$(cd "$site" && pwd)/parallax" "$www/parallax"
{
  echo '<!doctype html><meta charset="utf-8"><title>islands</title>'
  echo '<script type="module" src="/parallax/docs/islands.js"></script><body style="margin:0">'
  demos=(button switch checkbox slider progress card_avatar)
  for i in $(seq 24); do
    echo "<parallax-island demo=\"${demos[i % 6]}\" style=\"height:200px\">poster $i</parallax-island><div style=\"height:400px\"></div>"
  done
} > "$www/many.html"
python3 -m http.server "$port" --bind 127.0.0.1 --directory "$www" > /dev/null 2>&1 &
server=$!
# Page → its mode: the island that animates, --many, or empty (all live at once). Add a row to check another page.
pages=(
  "parallax/docs/widgets-overlays.html:"
  "parallax/docs/widgets-sliders.html:spinner"
  "many.html:--many"
)
failed=0
for row in "${pages[@]}"; do
  page="${row%%:*}" mode="${row#*:}"
  "${CHROMIUM:-chromium-browser}" --headless=new --remote-debugging-port=$debug_port --user-data-dir="$work/profile-${page//\//-}" \
    --no-first-run --window-size=1280,900 --force-device-scale-factor=1 about:blank > /dev/null 2>&1 &
  browser=$!
  for _ in $(seq 60); do curl -sf "http://127.0.0.1:$debug_port/json/version" > /dev/null && break; sleep 0.5; done
  echo "== $page"
  node "$root/scripts/islands-check.mjs" "http://127.0.0.1:$port/$page" $debug_port $mode || failed=1
  kill $browser; wait $browser 2>/dev/null || true
done
exit $failed
