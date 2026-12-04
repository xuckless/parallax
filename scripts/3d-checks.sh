#!/usr/bin/env bash
# Runtime checks of parallax-3d (docs/plugin-3d.md), on Wayland or the web.
# wayland: runs plugins/3d/example in a private headless GNOME Shell, as scripts/wayland-native-view-checks.sh does (its own D-Bus session, runtime dir and settings), reads the
# Shell's screenshots back with scripts/pixels.py, and asserts on pixels and on what the example logged: the 3D shows
# at its element's size with no gap, the cube is drawn and turns, 3D frames keep pace with GPUI's, and a viewport
# resized every frame stays in step. The app renders with Mesa lavapipe and software GL (CLIENT_ICD=host keeps the
# host's drivers).
# Logs and screenshots land in target/3d-checks/<scale>/.
# web: builds the example with this workspace's cargo-parallax, serves it, and runs scripts/3d-web-check.mjs (the same
# checks) in a headless Chromium twice: on WebGL2 (Chromium's defaults) and on WebGPU, with SwiftShader as Chromium's
# Vulkan, which needs no display or GPU (a CI runner; docs/plugin-3d-checks.md). Logs and screenshots land in
# target/3d-checks/web-<backend>/.
#
# Usage: scripts/3d-checks.sh [wayland] [scale...]   (default: 1 1.25)
#        scripts/3d-checks.sh web                    (CHROMIUM names the browser; default chromium-browser)
# Needs: wayland: gnome-shell (with --headless), dbus-run-session, gdbus, python3; without them it prints why and
# exits 0, or fails where CI is set (a CI job must not pass by skipping). web: node 22, python3, a Chromium,
# wasm-bindgen at Cargo.lock's version.
set -euo pipefail

repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
bin=$repo/target/debug/parallax-3d-example
out=$repo/target/3d-checks
# The cube's clear colour (wgpu's cube example's 0.1, 0.2, 0.3 through an sRGB view). The example logs the rest of
# what is checked once at startup (plugins/3d/example/src/lib.rs), read by `geometry`: the viewport's size, its
# narrowest while animating, the div's and the gap's colours.
clear=597c95
frames_line='3d: gpui frames/s ([0-9]+), 3d frames/s ([0-9]+)'
geometry() { sed -nE 's/.*3d: geometry viewport ([0-9.]+)x([0-9.]+) narrowest ([0-9.]+) cover ([0-9a-f]+) gap ([0-9a-f]+).*/\1 \2 \3 \4 \5/p' "$1" | head -1; }
# Where CI is set, a missing tool fails the job instead of skipping it.
skip() { echo "skip: $*"; [[ -z ${CI:-} ]] || { echo "FAIL: CI is set, so a skip fails"; exit 1; }; exit 0; }

# ---- Inside the private D-Bus session: one compositor, one scale. ----
if [[ ${1:-} == --session ]]; then
  scale=$2 work=$3
  failures=0
  fail() { echo "FAIL [$scale]: $*"; failures=$((failures + 1)); }
  pass() { echo "pass [$scale]: $*"; }
  px() { python3 -I "$repo/scripts/pixels.py" "$@"; }
  eval_js() { gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell \
    --method org.gnome.Shell.Eval "$1"; }
  shot() { gdbus call --session --dest org.gnome.Shell.Screenshot --object-path /org/gnome/Shell/Screenshot \
    --method org.gnome.Shell.Screenshot.Screenshot false false "$1" >/dev/null; }
  # How many pixels inside the box (left top right bottom) differ between two shots by more than pixels.py's
  # tolerance in any channel.
  changed() { python3 -I - "$repo/scripts" "$@" <<'EOF'
import sys
sys.path.insert(0, sys.argv[1])
import pixels
a, b, (left, top, right, bottom) = sys.argv[2], sys.argv[3], map(int, sys.argv[4:8])
width, _, one = pixels.read(a)
_, _, two = pixels.read(b)
print(sum(any(abs(one[at + c] - two[at + c]) > pixels.TOLERANCE for c in range(3))
          for y in range(top, bottom) for x in range(left, right) for at in [(y * width + x) * 4]))
EOF
  }
  gsettings set org.gnome.mutter experimental-features "['scale-monitor-framebuffer']" 2>/dev/null || true
  gsettings set org.gnome.shell welcome-dialog-last-shown-version "999" 2>/dev/null || true
  gsettings set org.gnome.desktop.background picture-options none 2>/dev/null || true
  gsettings set org.gnome.desktop.background primary-color '#000000' 2>/dev/null || true
  gnome-shell --headless --unsafe-mode --wayland --no-x11 --virtual-monitor 1280x800 >"$work/shell.log" 2>&1 &
  shell=$!
  trap 'kill $shell 2>/dev/null || true' EXIT
  for _ in $(seq 150); do [[ -S $XDG_RUNTIME_DIR/wayland-0 ]] && break; sleep 0.1; done
  [[ -S $XDG_RUNTIME_DIR/wayland-0 ]] || { tail -5 "$work/shell.log"; \
    skip "[$scale] gnome-shell --headless did not start"; }
  export WAYLAND_DISPLAY=wayland-0
  sleep 2
  if [[ $scale != 1 ]]; then
    dc() { gdbus call --session --dest org.gnome.Mutter.DisplayConfig --object-path /org/gnome/Mutter/DisplayConfig \
      --method "org.gnome.Mutter.DisplayConfig.$1" "${@:2}"; }
    serial=$(dc GetCurrentState | sed -E 's/^\(uint32 ([0-9]+),.*/\1/')
    dc ApplyMonitorsConfig "$serial" 1 "[(0, 0, $scale, 0, true, [('Meta-0', '1280x800@60.000', {})])]" "{}" \
      >/dev/null || fail "mutter refused scale $scale"
    sleep 1
  fi
  if [[ ${CLIENT_ICD:-lvp} != host ]]; then
    lvp=$(ls /usr/share/vulkan/icd.d/lvp_icd*.json 2>/dev/null | grep -v i686 | head -1 || true)
    [[ -n $lvp ]] || { echo "FAIL [$scale]: no Mesa lavapipe ICD in /usr/share/vulkan/icd.d"; exit 1; }
    export VK_ICD_FILENAMES=$lvp
    # GL in software too: GPUI's own window renderer probes Vulkan and GL (gpui_wgpu's WgpuContext::instance), and
    # without a DRM device (a CI runner) Mesa's EGL fails eglInitialize ("DRI2: failed to get driver name") and wgpu
    # logs it as an error. The 3D itself is on Vulkan only (src/host/wayland.rs).
    export LIBGL_ALWAYS_SOFTWARE=1
  fi

  # Still: the cube turns in the viewport under the div.
  "$bin" --seconds 12 >"$work/still.log" 2>&1 &
  app=$!
  sleep 4
  eval_js "Main.overview.hide()" >/dev/null
  sleep 2
  shot "$work/still-1.png"
  sleep 0.5
  shot "$work/still-2.png"
  read -r vw vh narrowest over gap <<<"$(geometry "$work/still.log")"
  [[ -n ${gap:-} ]] && pass "the example logged its geometry: ${vw}x${vh}" || { fail "no geometry logged"; exit 1; }
  stage_width=$(eval_js "global.stage.width" | sed -E "s/^\(true, '([0-9.]+)'\)$/\1/")
  read -r shot_width _ <<<"$(px "$work/still-1.png" size)"
  factor=$(python3 -c "print($shot_width / $stage_width)")
  grep -q '3d: drawing with' "$work/still.log" \
    && pass "a GPU adapter: $(grep -oE 'name: "[^"]*"' "$work/still.log" | head -1)" || fail "no adapter logged"
  read -r sw sh <<<"$(python3 -c "print(round($vw * $scale), round($vh * $scale))")"
  grep -q "3d: surface ${sw}x${sh}" "$work/still.log" && pass "the surface is ${sw}x${sh} device pixels" \
    || fail "no ${sw}x${sh} surface: $(grep '3d: surface' "$work/still.log" | tail -1)"
  read -r l t r b <<<"$(px "$work/still-1.png" bbox "$clear" "$over" "$gap" || echo "0 0 0 0")"
  python3 -c "import sys; f=$factor; sys.exit(not (abs($r - $l - $vw * f) <= 2 and abs($b - $t - $vh * f) <= 2))" \
    && pass "the 3D shows at $l $t $r $b (device pixels), ${vw}x${vh} at $factor" \
    || fail "the 3D is $l $t $r $b, not ${vw}x${vh} at $factor"
  ring=$([[ $scale == 1 ]] && echo 0 || echo 1)
  inner=$(px "$work/still-1.png" inside "$gap" "$ring" "$clear" "$over")
  ((inner == 0)) && pass "no gap inside the view (edge ring $ring)" || fail "$inner gap pixels inside the view"
  read -r cleared covered <<<"$(px "$work/still-1.png" counts "$clear" "$over")"
  cube=$(((r - l) * (b - t) - cleared - covered))
  python3 -c "import sys; sys.exit(not $cube >= 0.05 * ($r - $l) * ($b - $t))" \
    && pass "the cube covers $cube device pixels" || fail "no cube: $cube device pixels"
  [[ $covered -gt 1000 ]] && pass "the div shows over the 3D ($covered pixels)" || fail "no div over the 3D"
  turned=$(changed "$work/still-1.png" "$work/still-2.png" "$l" "$t" "$r" "$b")
  ((turned > 500)) && pass "the cube turns: $turned pixels changed in 0.5 s" || fail "the cube stands still ($turned)"
  wait $app || fail "the example exited $?"
  paced=$(grep -oE "$frames_line" "$work/still.log" | sed -n '4,10p')
  echo "$paced"
  # Fields: 3d: gpui frames/s G 3d frames/s D (commas dropped). D may trail G by the odd skipped frame.
  if [[ -n $paced ]] && awk '{ gsub(",", ""); if ($7 < 20 || $7 < $4 - 2) bad = 1 } END { exit bad }' <<<"$paced"
  then pass "3D frames keep pace with GPUI's frames, 20 or more a second"
  else fail "3D frames fall behind GPUI's or under 20 a second"; fi

  # Resized every frame: the surface follows the element (narrowest..vw wide) and stays in step with the hole.
  "$bin" --animate --seconds 9 >"$work/animate.log" 2>&1 &
  app=$!
  sleep 4
  eval_js "Main.overview.hide()" >/dev/null
  sleep 1
  shots=6
  for i in $(seq 1 $shots); do shot "$work/resize-$i.png"; done
  wait $app || fail "the example exited $? while resizing"
  sizes=$(grep -oE '3d: surface [0-9]+x[0-9]+' "$work/animate.log" | sort -u | wc -l)
  ((sizes >= 20)) && pass "$sizes surface sizes while resizing" || fail "only $sizes surface sizes while resizing"
  out_of_step=0
  for i in $(seq 1 $shots); do
    inner=$(px "$work/resize-$i.png" inside "$gap" "$((ring + 1))" "$clear" "$over")
    read -r ml mt mr mb <<<"$(px "$work/resize-$i.png" bbox "$clear" "$over" "$gap" || echo "0 0 0 0")"
    python3 -c "import sys; f=$factor; w=$mr-$ml; h=$mb-$mt
sys.exit(not ($inner == 0 and abs(h - $vh * f) <= 3 and $narrowest * f - 3 <= w <= $vw * f + 3))" \
      || { echo "resize, shot $i: $inner gap pixels in $ml $mt $mr $mb"; out_of_step=$((out_of_step + 1)); }
  done
  ((out_of_step == 0)) && pass "resizing: the 3D fills its element with no gap in all $shots shots" \
    || fail "resizing: out of step in $out_of_step of $shots shots"
  grep -qE 'panicked| ERROR |[Pp]rotocol error' "$work/still.log" "$work/animate.log" \
    && fail "errors logged: $(grep -hE 'panicked| ERROR |[Pp]rotocol error' "$work"/*.log | head -3)" \
    || pass "no error, panic or protocol error logged"
  exit $((failures > 0))
fi

# ---- Outside, the web: build, serve, one fresh Chromium per backend. ----
if [[ ${1:-} == web ]]; then
  cargo build -p cargo-parallax
  (cd "$repo/plugins/3d/example" && "$repo/target/debug/cargo-parallax" parallax build web)
  python3 -m http.server 8790 --bind 127.0.0.1 --directory "$repo/target/parallax/web/parallax-3d-example" \
    >/dev/null 2>&1 &
  server=$!
  trap 'kill $server 2>/dev/null || true' EXIT
  failed=0
  # backend → Chromium flags. To check another backend, add a row.
  for row in "webgl:" "webgpu:--enable-unsafe-webgpu --enable-features=Vulkan --use-vulkan=swiftshader --use-angle=swiftshader --enable-unsafe-swiftshader"; do
    backend=${row%%:*} flags=${row#*:}
    work=$out/web-$backend
    rm -rf "$work"
    mkdir -p "$work"
    # shellcheck disable=SC2086 # the flags are words
    "${CHROMIUM:-chromium-browser}" --headless=new --remote-debugging-port=9290 --user-data-dir="$work/profile" \
      --window-size=900,600 --force-device-scale-factor=1 $flags about:blank >"$work/chromium.log" 2>&1 &
    browser=$!
    for _ in $(seq 60); do curl -sf http://127.0.0.1:9290/json/version >/dev/null && break; sleep 0.5; done
    echo "== web, $backend"
    node "$repo/scripts/3d-web-check.mjs" http://127.0.0.1:8790/ 9290 "$work" || failed=1
    kill $browser 2>/dev/null || true
    wait $browser 2>/dev/null || true
  done
  exit $failed
fi
[[ ${1:-} == wayland ]] && shift

# ---- Outside, Wayland: build, then one private session per scale. ----
for tool in gnome-shell dbus-run-session gdbus python3; do
  command -v "$tool" >/dev/null || skip "no $tool; the 3D checks need a headless GNOME Shell"
done
if (($#)); then scales=("$@"); else scales=(1 1.25); fi
cargo build -p parallax-3d-example
failed=0
for scale in "${scales[@]}"; do
  work=$out/$scale
  rm -rf "$work"
  mkdir -p "$work/config" "$work/data" "$work/cache"
  # Wayland socket paths must fit sun_path (108 bytes), so the runtime dir is short.
  run=$(mktemp -d /tmp/p3d-XXXXXX)
  chmod 700 "$run"
  XDG_RUNTIME_DIR=$run XDG_CONFIG_HOME=$work/config XDG_DATA_HOME=$work/data XDG_CACHE_HOME=$work/cache \
    GSETTINGS_BACKEND=keyfile env -u WAYLAND_DISPLAY -u DISPLAY \
    dbus-run-session -- "$0" --session "$scale" "$work" || failed=1
  for mount in "$run"/doc "$run"/gvfs; do fusermount3 -u "$mount" 2>/dev/null || fusermount -u "$mount" 2>/dev/null || true; done
  sleep 1
  rm -rf "$run" 2>/dev/null || echo "note: $run is left behind (a FUSE mount)"
done
exit $failed
