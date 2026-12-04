#!/usr/bin/env bash
# The GTK reference app measured in GNOME 51 (docs/presets-donux.md, docs/refapps.md): builds refapps/gtk in its
# Fedora 45 container (refapps/gtk/Containerfile: GTK 4.24.2, libadwaita 1.10.0, GNOME Shell 51.1) and runs it
# under a private headless mutter (GNOME 51's compositor; the Shell itself needs logind, which a container lacks) inside it, once per page and appearance.
#
# Usage: scripts/gtk-ref.sh measure [page…]      each page's PNG and JSON (bounds, colours, fonts) per appearance
#        scripts/gtk-ref.sh record <page…>       each page's motion, every frame (refapps/gtk/src/main.rs)
#        then scripts/gtk-ref-measure.py reads target/gtk-ref/ and prints the measured rows.
# Headless only: the container gets --pid=host --network=host (the display guard, AGENTS.md) and no host display,
# runtime dir or session bus; DISPLAY and WAYLAND_DISPLAY are cleared inside. Needs podman. Nothing is committed:
# the output stays in target/gtk-ref/.
set -euo pipefail
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
image=localhost/parallax-gtk-ref:45
mode=${1:?usage: scripts/gtk-ref.sh measure|record [page…]}; shift
pages=("$@")
[[ ${#pages[@]} -gt 0 ]] || pages=(gallery buttons toggles entries ranges rows header tabs feedback calendar carousel
  split sidebar popover menu dropdown alert dialog sheet toast push)

if [[ ${GTK_REF_INSIDE:-} != 1 ]]; then
  podman image exists "$image" || podman build -q -t "$image" -f "$repo/refapps/gtk/Containerfile" "$repo/refapps/gtk"
  mkdir -p "$repo/target/refapps/gtk-cargo" "$repo/target/gtk-ref"
  exec podman run --rm --pid=host --network=host -v "$repo":/src:z -e CARGO_HOME=/src/target/refapps/gtk-cargo \
    -e CARGO_BUILD_JOBS=4 -e GTK_REF_INSIDE=1 -w /src "$image" scripts/gtk-ref.sh "$mode" "${pages[@]}"
fi

# Inside the container.
unset DISPLAY WAYLAND_DISPLAY
cargo build --quiet --manifest-path refapps/gtk/Cargo.toml --target-dir target/refapps/gtk
app=$PWD/target/refapps/gtk/debug/refapp-gtk
out=$PWD/target/gtk-ref/$mode
mkdir -p "$out"
export XDG_RUNTIME_DIR=$(mktemp -d) XDG_CONFIG_HOME=$(mktemp -d) XDG_DATA_HOME=$(mktemp -d) XDG_CACHE_HOME=$(mktemp -d)
chmod 700 "$XDG_RUNTIME_DIR"
# GNOME's settings as a fresh session has them (Adwaita Sans 11, grayscale antialiasing), from the schemas' defaults.
export GSETTINGS_BACKEND=memory
export VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json LIBGL_ALWAYS_SOFTWARE=1 GSK_RENDERER=${GSK_RENDERER:-ngl}
dbus-run-session -- bash -c '
  mutter --headless --wayland --no-x11 --virtual-monitor 1280x900 >"$XDG_RUNTIME_DIR/shell.log" 2>&1 &
  for _ in $(seq 200); do [[ -S $XDG_RUNTIME_DIR/wayland-0 ]] && break; sleep 0.1; done
  [[ -S $XDG_RUNTIME_DIR/wayland-0 ]] || { cat "$XDG_RUNTIME_DIR/shell.log"; echo "mutter did not start" >&2; exit 1; }
  # The socket is there before mutter takes clients: wait until it has drawn its first frame.
  sleep 3
  export WAYLAND_DISPLAY=wayland-0 GDK_BACKEND=wayland
  failed=0
  for page in '"${pages[*]}"'; do
    for appearance in light dark; do
      timeout 30 "'"$app"'" --page "$page" --appearance "$appearance" --'"$mode"' "'"$out"'" ||
        { echo "gtk-ref: $page $appearance failed" >&2; failed=$((failed + 1)); }
    done
  done
  exit $((failed > 0))
' || { echo "gtk-ref: a page failed (above)" >&2; exit 1; }
echo "gtk-ref: $(ls "$out" | wc -l) files in target/gtk-ref/$mode"
