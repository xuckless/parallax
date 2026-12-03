#!/usr/bin/env bash
# Fails when an app or plugin depends on the GPUI fork (parallax-gpui*) or on a crate behind the facade (parallax-widgets,
# parallax-motion, ...) instead of `parallax` alone (docs/facade.md). Reads `cargo metadata`; every dependency kind
# (normal, dev, build) and every target counts.
# Usage: scripts/check-facade-deps.sh [--manifest-path PATH/Cargo.toml]   (default: this workspace)
# Checked: workspace members under examples/ or plugins/, and any member with [package.metadata.parallax] (a plugin)
# outside crates/ (parallax-android declares its own Java that way and sits behind the facade).
# Forbidden: every parallax-* crate the facade itself depends on (so a crate added to the facade is covered without an
# edit here), and every parallax-gpui* crate. Needs jq.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
manifest=("--manifest-path" "$root/Cargo.toml")
[[ ${1:-} == --manifest-path ]] && manifest=("--manifest-path" "${2:?usage: $0 [--manifest-path PATH/Cargo.toml]}")

metadata="$(cargo metadata --format-version 1 "${manifest[@]}")"

# One line per offending dependency: "<package> -> <dependency> (<kind>)".
violations="$(jq -r '
    .workspace_root as $root
    | ([.packages[] | select(.name == "parallax") | .dependencies[].name | select(startswith("parallax-"))]
        | unique) as $inner
    | if ($inner | length) == 0 then error("no parallax facade package in the dependency graph") else . end
    | .workspace_members as $members
    | .packages[]
    | select(.id as $id | $members | index($id))
    | select(.name != "parallax")
    | (.manifest_path | ltrimstr($root + "/")) as $path
    | select(($path | test("^(examples|plugins)/")) or (.metadata.parallax != null and ($path | test("^crates/") | not)))
    | .name as $package
    | .dependencies[]
    | select(.name as $dep | ($inner | index($dep)) or ($dep | startswith("parallax-gpui")))
    | "\($package) -> \(.name) (\(.kind // "normal"))"
' <<<"$metadata")"

if [[ -n $violations ]]; then
    echo "check-facade-deps: apps and plugins depend on \`parallax\` only (docs/facade.md); found:" >&2
    echo "$violations" >&2
    exit 1
fi
echo "check-facade-deps: every app and plugin depends on the facade only"
