#!/usr/bin/env bash
# Fails when an app or plugin depends on the GPUI fork (parallax-gpui*) or on a crate behind the facade (parallax-widgets,
# parallax-motion, ...) instead of `parallax` alone (docs/facade.md). Reads `cargo metadata`; every dependency kind
# (normal, dev, build) and every target counts.
# Usage: scripts/check-facade-deps.sh [--manifest-path PATH/Cargo.toml]   (default: this workspace)
#        scripts/check-facade-deps.sh --test                               run the rows of `tests` below
# Checked: every workspace member except the facade and, in this repository, its own crates under crates/ (they sit
# behind the facade). Another workspace (a plugin's repository: the plugin and its example/ app) is checked whole.
# Forbidden: every parallax-* crate the facade itself depends on (so a crate added to the facade is covered without an
# edit here), the `extra` crates below, and every parallax-gpui* crate. Needs jq.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Inner crates the facade does not depend on by name but apps must not either. To forbid another, add it here.
extra='["parallax-ios"]'

# cargo metadata on stdin → one line per offending dependency: "<package> -> <dependency> (<kind>)".
violations() {
    jq -r --arg own "$root" --argjson extra "$extra" '
        .workspace_root as $workspace
        | ([.packages[] | select(.name == "parallax") | .dependencies[].name | select(startswith("parallax-"))]
            | unique) as $inner
        | if ($inner | length) == 0 then error("no parallax facade package in the dependency graph") else . end
        | .workspace_members as $members
        | .packages[]
        | select(.id as $id | $members | index($id))
        | select(.name != "parallax")
        | (.manifest_path | ltrimstr($workspace + "/")) as $path
        | select($workspace != $own or ($path | test("^crates/") | not))
        | .name as $package
        | .dependencies[]
        | select(.name as $dep | ($inner + $extra | index($dep)) or ($dep | startswith("parallax-gpui")))
        | "\($package) -> \(.name) (\(.kind // "normal"))"
    '
}

# Metadata of a workspace at $1 with the facade and one member at $2 (relative) depending on $3.
fixture() {
    jq -n --arg workspace "$1" --arg path "$2" --arg dep "$3" '{
        workspace_root: $workspace,
        workspace_members: ["member"],
        packages: [
            {id: "facade", name: "parallax", manifest_path: "/registry/parallax/Cargo.toml",
             dependencies: [{name: "parallax-widgets", kind: null}]},
            {id: "member", name: "app", manifest_path: ($workspace + "/" + $path),
             dependencies: [{name: $dep, kind: null}]}
        ]
    }'
}

if [[ ${1:-} == --test ]]; then
    # (name | workspace root | member path | its dependency | expected violations)
    tests=(
        "an example app on an inner crate|$root|examples/x/Cargo.toml|parallax-widgets|app -> parallax-widgets (normal)"
        "an example app on the facade|$root|examples/x/Cargo.toml|parallax|"
        "this repository's own crates|$root|crates/widgets/Cargo.toml|parallax-gpui|"
        "a plugin repository's example/ app|/elsewhere|example/Cargo.toml|parallax-gpui-macros|app -> parallax-gpui-macros (normal)"
        "a plugin repository's crates/ too|/elsewhere|crates/x/Cargo.toml|parallax-widgets|app -> parallax-widgets (normal)"
        "parallax-ios, not behind the facade by name|$root|examples/x/Cargo.toml|parallax-ios|app -> parallax-ios (normal)"
    )
    failed=0
    for row in "${tests[@]}"; do
        IFS='|' read -r name workspace path dep want <<<"$row"
        got="$(fixture "$workspace" "$path" "$dep" | violations)"
        [[ $got == "$want" ]] || { echo "FAIL $name: got '$got', want '$want'"; failed=$((failed + 1)); }
    done
    echo "check-facade-deps: $((${#tests[@]} - failed))/${#tests[@]} rows pass"
    exit $((failed > 0))
fi

manifest=("--manifest-path" "$root/Cargo.toml")
[[ ${1:-} == --manifest-path ]] && manifest=("--manifest-path" "${2:?usage: $0 [--manifest-path PATH/Cargo.toml]}")

found="$(cargo metadata --format-version 1 "${manifest[@]}" | violations)"
if [[ -n $found ]]; then
    echo "check-facade-deps: apps and plugins depend on \`parallax\` only (docs/facade.md); found:" >&2
    echo "$found" >&2
    exit 1
fi
echo "check-facade-deps: every app and plugin depends on the facade only"
