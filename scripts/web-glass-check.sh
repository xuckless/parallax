#!/usr/bin/env bash
# The motion demo's Glass screen on WebGL2 in Firefox (docs/material-wgpu.md): `cargo parallax run web` serves the
# demo, web-glass-check.mjs opens the Glass tab and takes a PNG, and a pixel of the frosted pane over the dark bar
# across the stripes (examples/motion/src/glass.rs) must differ from the bar: blurred, the bar takes the colour of the
# stripes around it; a backdrop that drew nothing shows the bar exactly, and one on a window without a GPU tier its
# fallback quad's colour (both fail), as scripts/windows-backdrop-check.sh checks on
# Direct3D 11. The stripes beside the pane must still be drawn (the page itself rendered).
#
# Usage: scripts/web-glass-check.sh
# Needs: cargo-parallax, wasm-bindgen-cli, Node 22 and Playwright's Firefox in PLAYWRIGHT_DIR (docs/web-text-input.md),
#        an X display (xvfb-run -a scripts/web-glass-check.sh): headless Firefox finds no GL without one.
# Output: target/web-glass-check/: glass.png, server.log, run-check.txt.
set -euo pipefail
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
out=$repo/target/web-glass-check
mkdir -p "$out"
port=8773
"$repo/scripts/run-check.sh" --detach --log "$out/server.log" "$repo/examples/motion" \
  "at http://127.0.0.1:$port/ " -- cargo parallax run web --port "$port" | tee "$out/run-check.txt"
pids=$(sed -n 's/.*left running (pid \([0-9]*\)).*/\1/p' "$out/run-check.txt")
trap 'kill $pids 2>/dev/null || true' EXIT
node "$repo/scripts/web-glass-check.mjs" "http://127.0.0.1:$port/" "$out/glass.png"

# The picture's layout (glass.rs): the container sits at the dark bar's left edge, 200 px above the bar; the frosted pane
# is 16 px in and 160 px down, 336 x 72, its label centred. A column left of the label crosses the bar inside the pane.
python3 -I - "$repo/scripts" "$out/glass.png" <<'EOF'
import sys

sys.path.insert(0, sys.argv[1])
import pixels  # scripts/pixels.py: reads the PNG

width, height, data = pixels.read(sys.argv[2])
bar = (0x0D, 0x0D, 0x0D)  # hsla(0, 0, 0.05): the bar across the stripes
near = lambda a, b, tolerance: all(abs(x - y) <= tolerance for x, y in zip(a, b))
at = lambda x, y: tuple(data[(y * width + x) * 4 : (y * width + x) * 4 + 3])

# The bar's top-left: the first column (from the left) with a 24 px run of the bar colour.
found = next(
    ((x, y) for x in range(width) for y in range(height - 24) if all(near(at(x, y + i), bar, 3) for i in range(24))),
    None,
)
if found is None:
    sys.exit("FAIL: the Glass screen's dark bar is not on the page (the tab did not open, or nothing drew)")
left, top = found[0], found[1] - 200
inside = at(left + 100, top + 212)  # the pane's blur of the bar
beside = at(left + 4, top + 212)  # the bar itself
print(f"container at ({left}, {top}); the bar {beside}, behind the frosted pane {inside}")
if not near(beside, bar, 3):
    sys.exit("FAIL: the bar beside the pane is not the bar colour")
if near(inside, bar, 24):
    sys.exit(f"FAIL: the frosted pane shows the bar {inside}: the backdrop drew nothing")
# A window with no GPU tier draws the material's fallback quad instead (`glass()`: hsla(0, 0, 0.96, 0.92)) over the bar,
# which also differs from the bar: that is not a blur either.
fallback = tuple(round(0.92 * 0.96 * 255 + 0.08 * channel) for channel in bar)
if near(inside, fallback, 6):
    sys.exit(f"FAIL: the frosted pane shows its fallback colour {inside}: the backdrop did not blur")
print("pass [glass/web-firefox/the frosted pane blurs the bar behind it]")
EOF
