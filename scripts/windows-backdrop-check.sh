#!/usr/bin/env bash
# Screenshots of backdrop materials drawn by the Direct3D 11 renderer (patch 0153, docs/material-directx.md): builds
# scripts/backdrop-demo.rs as a scratch crate on build/parallax-gpui/ (as a11y-upstream-example.sh does), runs it
# with 1 and with 10 glass panels over coloured stripes, reads its client area through crates/touch-inject, and
# checks that the glass shows something other than the stripes under it and that the stripes beside it are untouched.
# Screenshots (touch-inject's raw RGBA) and logs land in target/backdrop-windows/.
#
# Usage: scripts/windows-backdrop-check.sh
# Needs: Git Bash on Windows with a desktop session and python3 (as CI's windows runners have); run
# scripts/apply-patches.sh first.
set -euo pipefail

repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
out=$repo/target/backdrop-windows
crate=$repo/target/backdrop-demo
fork=$repo/build/parallax-gpui
bin=$repo/target/debug
[[ -d $fork ]] || { echo "windows-backdrop-check: no $fork; run scripts/apply-patches.sh" >&2; exit 1; }
mkdir -p "$out" "$crate"
native() { cygpath -m "$1"; }
cat >"$crate/Cargo.toml" <<TOML
[package]
name = "backdrop-demo"
version = "0.0.0"
edition = "2024"
publish = false

[[bin]]
name = "backdrop-demo"
path = "$(native "$repo/scripts/backdrop-demo.rs")"

[dependencies]
gpui = { package = "parallax-gpui", path = "$(native "$fork/parallax-gpui")" }
gpui_platform = { package = "parallax-gpui-platform", path = "$(native "$fork/parallax-gpui-platform")", default-features = false }

[workspace]
TOML
cp "$repo/Cargo.lock" "$crate/Cargo.lock"
cargo build --quiet --manifest-path "$crate/Cargo.toml" --target-dir "$repo/target"
cargo build --quiet -p touch-inject

# The demo's layout (backdrop-demo.rs): first panel's middle, and a red stripe below every panel.
glass_point="92 140"
stripe_point="8 455"
red="255 0 0"
# The four stripe colours; glass that only shows one of them sharp has drawn nothing.
stripes=("255 0 0" "0 0 255" "255 255 0" "0 255 0")
failures=0
pid=
stop() { [[ -z $pid ]] || taskkill //F //PID "$pid" >/dev/null 2>&1 || true; }
trap stop EXIT
inject() { MSYS2_ARG_CONV_EXCL='*' "$bin/touch-inject.exe" "$pid" "$@"; }
pixel() { python3 -I "$repo/scripts/pixels.py" "$1" at $2; }
near() {
  local -a want=($2) have=($1)
  local c d
  for c in 0 1 2; do
    d=$((have[c] - want[c]))
    ((d * d <= 24 * 24)) || return 1
  done
}

for panels in 1 10; do
  log=$out/panels-$panels.log
  shot=$out/panels-$panels.raw
  "$bin/touch-inject.exe" park
  "$bin/touch-inject.exe" launch "$(cygpath -w "$bin/backdrop-demo.exe")" "$(cygpath -w "$log")" "$panels" >"$out/pid"
  pid=$(<"$out/pid")
  inject raise
  inject place 800 480
  tries=80
  until grep -q 'backdrop-demo: window open' "$log"; do
    ((tries-- > 0)) || { echo "FAIL [$panels]: the demo never opened"; failures=$((failures + 1)); break; }
    sleep 0.25
  done
  sleep 2
  inject screenshot "$(cygpath -w "$shot")"
  grep 'backdrop-demo:' "$log" || true
  glass=$(pixel "$shot" "$glass_point")
  plain=true
  for colour in "${stripes[@]}"; do near "$glass" "$colour" && plain=false; done
  if $plain; then echo "pass [$panels]: glass at $glass_point is $glass, none of the stripes"; else
    echo "FAIL [$panels]: glass at $glass_point is $glass, a stripe drawn sharp"; failures=$((failures + 1)); fi
  beside=$(pixel "$shot" "$stripe_point")
  if near "$beside" "$red"; then echo "pass [$panels]: the stripe beside the glass is $beside"; else
    echo "FAIL [$panels]: the stripe at $stripe_point is $beside, not red"; failures=$((failures + 1)); fi
  stop
  pid=
done
exit $((failures > 0))
