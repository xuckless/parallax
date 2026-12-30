#!/usr/bin/env bash
# cargo-semver-checks against the last published version (docs/api-checks.md). Both sides are rustdoc JSON built
# here with the pinned nightly: the current crate inside the workspace (its [patch] to build/ applies), the baseline
# in a scratch crate that depends on the published version from crates.io.
#
# Usage: scripts/semver-check.sh          each API_CRATES row (api/tools.env; `crate@target`: for that target) against
#                                         its newest published version at or below the workspace's; fails on a break the version number does not
#                                         allow (a break opens the next 0.N line). A crate never published is skipped.
#        scripts/semver-check.sh --release-type minor   the same, and any break fails: on a new 0.N line the plain call
#                                         allows them all and so reads nothing.
#        scripts/semver-check.sh --fork   parallax-gpui in build/ (scripts/apply-patches.sh) against the newest
#                                         published fork: the sync verdict, `patch` (exit 0) or `line` (exit 1, the
#                                         broken items listed above it). sync-upstream.sh runs it.
# Needs: the API_NIGHTLY toolchain and cargo-semver-checks CARGO_SEMVER_CHECKS on PATH (api/tools.env), network
# (the crates.io index and the baseline's sources). Exit 2: it could not check (a tool missing, a build failed).
# Work dir: target/api/.
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo"
. api/tools.env
work=target/api
mkdir -p "$work/json"

die() { echo "semver-check: $*" >&2; exit 2; }
command -v cargo-semver-checks > /dev/null \
  || die "cargo-semver-checks not on PATH: cargo install --locked cargo-semver-checks --version $CARGO_SEMVER_CHECKS"
rustup run "$API_NIGHTLY" rustc --version > /dev/null 2>&1 \
  || die "no $API_NIGHTLY toolchain: rustup toolchain install $API_NIGHTLY --profile minimal"

# A crate's published versions, oldest first, yanked ones left out (crates.io's sparse index: one JSON line each).
# Nothing for a crate never published.
published() {
  local name=$1 prefix code
  case ${#name} in 1 | 2) prefix=${#name} ;; 3) prefix=3/${name:0:1} ;; *) prefix=${name:0:2}/${name:2:2} ;; esac
  code=$(curl -sS -o "$work/index-$name" -w '%{http_code}' "https://index.crates.io/$prefix/$name") \
    || die "cannot reach the crates.io index"
  case $code in
    200) python3 -c 'import json,sys; [print(v["vers"]) for v in map(json.loads, sys.stdin) if not v["yanked"]]' < "$work/index-$name" ;;
    404) ;;
    *) die "crates.io index answered $code for $name" ;;
  esac
}

# The newest of the versions on stdin at or below $1 (x.y.z order; the Tier A crates publish no pre-releases).
at_or_below() {
  python3 -c 'import sys
key = lambda v: tuple(int(n) for n in v.split("-")[0].split("."))
vs = [v for v in sys.stdin.read().split() if key(v) <= key(sys.argv[1])]
print(max(vs, key=key) if vs else "")' "$1"
}

# rustdoc JSON of package $2 in the workspace at manifest $1, moved to $3; for target $4 when given, else the host.
# Only the package itself is documented, so the one JSON file in doc/ is its own.
rustdoc_json() {
  local doc=$work${4:+/$4}/doc
  rm -f "$doc"/*.json
  cargo +"$API_NIGHTLY" rustdoc --quiet --manifest-path "$1" -p "$2" --lib --target-dir "$work" ${4:+--target "$4"} \
    -- -Zunstable-options --output-format json --cap-lints allow || die "rustdoc failed for $2"
  mv "$doc"/*.json "$3"
}

# rustdoc JSON of the published $1 version $2, from a scratch crate depending on exactly it, moved to $3; target $4.
baseline_json() {
  local dir=$work/baseline/$1-$2
  mkdir -p "$dir/src"
  touch "$dir/src/lib.rs"
  printf '[package]\nname = "baseline"\nversion = "0.0.0"\nedition = "2024"\n\n[workspace]\n\n[dependencies]\n%s = "=%s"\n' \
    "$1" "$2" > "$dir/Cargo.toml"
  rustdoc_json "$dir/Cargo.toml" "$1@$2" "$3" "${4:-}"
}

# cargo-semver-checks on two rustdoc JSON files ($2, $3) of package $1, extra flags after: exit 0 when nothing broke,
# 1 when it reports breaks the versions do not allow (its own exit code for that is not documented, so its summary
# line decides), and the script stops on any other failure.
semver() {
  local log=$work/semver-$1.log status=0
  cargo semver-checks -p "$1" --baseline-rustdoc "$2" --current-rustdoc "$3" "${@:4}" 2>&1 | tee "$log" || status=$?
  ((status == 0)) && return 0
  grep -q "Summary semver requires new" "$log" && return 1
  die "cargo-semver-checks failed on $1 (exit $status)"
}

if [[ ${1:-} == --fork ]]; then
  [[ -f build/parallax-gpui/Cargo.toml ]] || die "no build/parallax-gpui: run scripts/apply-patches.sh"
  baseline=$(published parallax-gpui | tail -n 1)
  [[ -n $baseline ]] || die "parallax-gpui was never published"
  echo "semver-check: parallax-gpui in build/ against $baseline"
  baseline_json parallax-gpui "$baseline" "$work/json/fork-baseline.json"
  rustdoc_json build/parallax-gpui/Cargo.toml parallax-gpui "$work/json/fork-current.json"
  # --release-type minor asks "does this sync break nothing?"; the fork's pre-release versions say nothing about it.
  status=0
  semver parallax-gpui "$work/json/fork-baseline.json" "$work/json/fork-current.json" \
    --manifest-path build/parallax-gpui/Cargo.toml --release-type minor || status=$?
  verdicts=(
    "patch (no fork API break: ships as the current line's next 0.N.x)"
    "line (the breaks above wait for the next 0.N line and its migration guide)"
  )
  echo "semver-check: sync verdict: ${verdicts[status]}"
  exit "$status"
fi

failed=()
IFS=, read -ra crates <<< "$API_CRATES"
for row in "${crates[@]}"; do
  crate=${row%@*} target=${row#*@}
  [[ $target != "$row" ]] || target=
  current=$(cargo metadata --format-version 1 --no-deps \
    | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == sys.argv[1]))' "$crate")
  baseline=$(published "$crate" | at_or_below "$current")
  if [[ -z $baseline ]]; then
    echo "semver-check: $crate $current: no published version at or below it, skipped"
    continue
  fi
  echo "semver-check: $crate $current against $baseline"
  baseline_json "$crate" "$baseline" "$work/json/$crate-baseline.json" "$target"
  rustdoc_json Cargo.toml "$crate" "$work/json/$crate-current.json" "$target"
  semver "$crate" "$work/json/$crate-baseline.json" "$work/json/$crate-current.json" "$@" || failed+=("$crate")
done
if ((${#failed[@]})); then
  echo "semver-check: breaking changes in ${failed[*]} need the next 0.N line: bump [workspace.package] version (docs/api-checks.md)" >&2
  exit 1
fi
echo "semver-check: no break the versions do not allow"
