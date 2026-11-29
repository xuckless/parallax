#!/usr/bin/env bash
# Builds upstream GPUI's accessibility demo (upstream/gpui-pre/examples/a11y.rs, unchanged) against our fork crates
# and prints the binary's path, for scripts/a11y-checks.sh (docs/desktop-a11y.md). The fork crate can't build its own
# examples on Linux or Windows (gpui_platform is its dev-dependency on macOS only), so this writes a scratch crate in
# target/a11y-upstream-example/ (generated, rewritten every run) whose bin is upstream's file, on build/parallax-gpui/
# and the workspace's Cargo.lock. Run scripts/apply-patches.sh first.
#
# Usage: scripts/a11y-upstream-example.sh
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
out=$repo/target/a11y-upstream-example
fork=$repo/build/parallax-gpui
[[ -d $fork ]] || { echo "a11y-upstream-example: no $fork; run scripts/apply-patches.sh" >&2; exit 1; }
mkdir -p "$out"
# Cargo on Windows reads Windows paths in a manifest, not Git Bash's /c/… ones.
native() { if command -v cygpath >/dev/null; then cygpath -m "$1"; else echo "$1"; fi; }
# The display servers on Linux are opt-in upstream, and macOS draws no text without font-kit (the workspace's
# gpui_platform row says why); each feature is a no-op on the other OSes.
cat >"$out/Cargo.toml" <<TOML
[package]
name = "upstream-a11y"
version = "0.0.0"
edition = "2024"
publish = false

[[bin]]
name = "upstream-a11y"
path = "$(native "$repo/upstream/gpui-pre/examples/a11y.rs")"

[dependencies]
env_logger = "0.11"
gpui = { package = "parallax-gpui", path = "$(native "$fork/parallax-gpui")" }
gpui_platform = { package = "parallax-gpui-platform", path = "$(native "$fork/parallax-gpui-platform")", default-features = false, features = ["font-kit", "wayland", "x11"] }
log = "0.4"

[workspace]
TOML
cp "$repo/Cargo.lock" "$out/Cargo.lock"
target=${CARGO_TARGET_DIR:-$repo/target}
cargo build --quiet --manifest-path "$out/Cargo.toml" --target-dir "$target"
exe=$target/debug/upstream-a11y
[[ -f $exe ]] || exe=$exe.exe
echo "$exe"
