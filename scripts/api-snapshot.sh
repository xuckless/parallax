#!/usr/bin/env bash
# The public-API snapshots api/<crate>.txt (docs/api-checks.md): cargo-public-api's listing of each API_CRATES row
# (api/tools.env) on the host, or for the row's `@target`, blanket and auto-trait impls left out (-ss; cargo-semver-checks covers Send/Sync).
# Every change that moves a Tier A API rewrites its snapshot in the same commit, so the diff shows the API change.
#
# Usage: scripts/api-snapshot.sh           rewrite the snapshots
#        scripts/api-snapshot.sh --check   fail (exit 1) when a snapshot differs from the code, printing the diff (CI)
# Needs: the API_NIGHTLY toolchain and cargo-public-api CARGO_PUBLIC_API on PATH (api/tools.env); build/ from
# scripts/apply-patches.sh. Work dir: target/api/.
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo"
. api/tools.env

die() { echo "api-snapshot: $*" >&2; exit 2; }
command -v cargo-public-api > /dev/null \
  || die "cargo-public-api not on PATH: cargo install --locked cargo-public-api --version $CARGO_PUBLIC_API"
rustup run "$API_NIGHTLY" rustc --version > /dev/null 2>&1 \
  || die "no $API_NIGHTLY toolchain: rustup toolchain install $API_NIGHTLY --profile minimal"

check=false
[[ ${1:-} == --check ]] && check=true
mkdir -p target/api/snapshots
changed=()
IFS=, read -ra crates <<< "$API_CRATES"
for row in "${crates[@]}"; do
  crate=${row%@*} target=${row#*@}
  [[ $target != "$row" ]] || target=
  fresh=target/api/snapshots/$crate.txt
  CARGO_TARGET_DIR=target/api cargo +"$API_NIGHTLY" public-api --color never -ss -p "$crate" ${target:+--target "$target"} \
    > "$fresh" \
    || die "cargo public-api failed for $crate"
  if $check; then
    diff -u "api/$crate.txt" "$fresh" || changed+=("$crate")
  else
    cp "$fresh" "api/$crate.txt"
    echo "api-snapshot: wrote api/$crate.txt ($(wc -l < "$fresh") lines)"
  fi
done
if ((${#changed[@]})); then
  echo "api-snapshot: the public API of ${changed[*]} changed: run scripts/api-snapshot.sh and commit api/ with the change" >&2
  exit 1
fi
