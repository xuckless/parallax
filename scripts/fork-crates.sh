#!/usr/bin/env bash
# Turn build/gpui-patched/ (upstream + patches) into the publishable parallax-gpui* fork crates in build/parallax-gpui/,
# and build/accesskit-patched/ (third_party/accesskit/upstream + its patches) into the parallax-accesskit-* fork crates
# beside them, plus a workspace manifest there so publish-fork.sh can package them together. apply-patches.sh runs this
# last; run it alone after editing build/gpui-patched/ while making a patch (docs/patches.md). build/ is generated:
# never edit it. Each crate keeps upstream's code, [lib] name, licence and metadata; only its name, version,
# inter-crate deps, description, repository and README change, plus the licence of a crate patches port code into
# (`ported` below). Version: scripts/fork-version.sh. See docs/gpui-fork-crates.md and docs/accesskit-fork-crates.md.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
in="build/gpui-patched"
accesskit_in="build/accesskit-patched"
out="build/parallax-gpui"
cd "$root"
source scripts/fork-version.sh

die() { echo "fork-crates: $*" >&2; exit 1; }

# The naming rules: gpui-pre → parallax-gpui, gpui-pre-<x> → parallax-gpui-<x>; accesskit_<x> → parallax-accesskit-<x>.
fork_name() { echo "parallax-gpui${1#gpui-pre}"; }
accesskit_fork_name() { local x="${1#accesskit_}"; echo "parallax-accesskit-${x//_/-}"; }

# Code our patches port into vendored crates, one row per source, fields split by "|": the crates it lands in, the
# term their licence gains (none when it is Apache-2.0, as GPUI's), the licence file each ships (source:name, none if
# none) and the credit each README gets. A patch that ports a listed source into another crate adds the crate to its
# row; one that ports a new source adds a row (and a NOTICE credit, AGENTS.md porting rule 5).
ported=(
    "gpui-pre gpui-pre-apple gpui-pre-ios gpui-pre-web gpui-pre-windows gpui-pre-macos|BSD-3-Clause|third_party/flutter/LICENSE:LICENSE-FLUTTER|Some patches port code from [Flutter](https://github.com/flutter/flutter) (Copyright 2014 The Flutter Authors), under the BSD 3-Clause License (see LICENSE-FLUTTER); each ported file names its source. Parallax is not affiliated with or endorsed by Google or the Flutter project."
    "gpui-pre-ios|MIT|third_party/react-native/LICENSE:LICENSE-REACT-NATIVE|Some patches port code from [React Native](https://github.com/facebook/react-native) (Copyright Meta Platforms, Inc. and affiliates), under the MIT License (see LICENSE-REACT-NATIVE); each ported file names its source."
    "gpui-pre-windows gpui-pre-linux|||Some patches port code from [winit](https://github.com/rust-windowing/winit) (Copyright the winit contributors), under the Apache License 2.0; each ported file names its source."
    "gpui-pre-linux gpui-pre-windows|BSD-3-Clause|third_party/chromium/LICENSE:LICENSE-CHROMIUM|Some patches port or adapt code from [Chromium](https://chromium.googlesource.com/chromium/src) (Copyright The Chromium Authors), under the BSD 3-Clause License (see LICENSE-CHROMIUM); each such file names its source."
    "gpui-pre gpui-pre-linux|||Some patches port code from [AccessKit](https://github.com/AccessKit/accesskit) (Copyright The AccessKit Authors), under the Apache License 2.0 (AccessKit is MIT OR Apache-2.0); each ported file names its source."
    "gpui-pre-apple gpui-pre-ios|MIT|third_party/expo/LICENSE:LICENSE-EXPO|Some patches port code from [Expo](https://github.com/expo/expo) (Copyright (c) 2015-present 650 Industries, Inc. (aka Expo)), under the MIT License (see LICENSE-EXPO); each ported file names its source."
    "gpui-pre-ios|||Some patches port code from [Tauri](https://github.com/tauri-apps/plugins-workspace) (Copyright the Tauri Programme within The Commons Conservancy), under the Apache License 2.0 (Tauri is Apache-2.0 OR MIT); each ported file names its source."
    "gpui-pre-windows|MIT|third_party/winui/LICENSE:LICENSE-WINUI|Some patches take values from [microsoft-ui-xaml](https://github.com/microsoft/microsoft-ui-xaml) (Copyright (c) Microsoft Corporation), under the MIT License (see LICENSE-WINUI); each such file names its source."
    "gpui-pre-windows|||Some patches port code from [wgpu](https://github.com/gfx-rs/wgpu) (Copyright The gfx-rs developers), under the Apache License 2.0 (wgpu is MIT OR Apache-2.0); each ported file names its source."
    "gpui-pre-web|||Some patches port code from [page-lifecycle](https://github.com/GoogleChromeLabs/page-lifecycle) (Copyright 2018 Google Inc.), under the Apache License 2.0; each ported file names its source."
)

# The licence files every AccessKit fork crate ships (source:name): AccessKit's own, Chromium's for the code
# AccessKit derived from Chromium (its node.rs files say so).
accesskit_licences=(
    third_party/accesskit/LICENSE-MIT:LICENSE-MIT
    third_party/accesskit/LICENSE-APACHE:LICENSE-APACHE
    third_party/accesskit/LICENSE.chromium:LICENSE.chromium
)

fork_check
upstream_version="$(fork_upstream_version)"
version="$(fork_version)"
zed_rev="$(sed -n 's/^Zed commit: *\([0-9a-f]\{40\}\).*/\1/p' upstream/UPSTREAM)"
[[ -n $zed_rev ]] || die "no Zed commit in upstream/UPSTREAM"
[[ -d $in && -d $accesskit_in ]] || die "no $in or $accesskit_in; run scripts/apply-patches.sh"

# The AccessKit fork crates, one "crate vendored-version" line each (from its UPSTREAM file; lines, not an associative
# array: macOS ships bash 3.2), and the "fork name=fork version;" pins rewrite_manifest gives GPUI's deps on them.
accesskit_crates="$(sed -n -E 's/^(accesskit_[a-z_]+) +([^ ]+) .*$/\1 \2/p' third_party/accesskit/upstream/UPSTREAM)"
[[ -n $accesskit_crates ]] || die "no crates in third_party/accesskit/upstream/UPSTREAM"
accesskit_pins=""
while read -r crate crate_version; do
    accesskit_pins+="$(accesskit_fork_name "$crate")=$(fork_accesskit_version "$crate_version");"
done <<<"$accesskit_crates"

# The workspace pins the fork exactly; a stale pin would build one version and publish another.
stale="$(grep 'package = "parallax-gpui' Cargo.toml | grep -v "version = \"=$version\"" || true)"
[[ -z $stale ]] || die "Cargo.toml must pin every parallax-gpui* crate to =$version (scripts/fork-version.sh bump
rewrites both):
$stale"

# Writes manifest $1 as fork crate $3's manifest $2: version $4, licence $5 (empty: unchanged), description $6.
# Manifests are crates.io-normalized: one key per line, every dep on a fork crate its own table holding `package`.
# Per table: in [package] set name, version, description, repository, readme; in a gpui-pre dep table, or one naming
# a parallax-accesskit-* crate (patch 0090), set the package name, the exact fork version and a path to the sibling
# fork crate (cargo drops the path on publish; it is what links the crates locally and orders `cargo package
# --workspace`). Every other line passes through.
rewrite_manifest() {
    local src=$1 dest=$2 fork=$3 crate_version=$4 license=$5 description=$6
    awk -v fork="$fork" -v version="$crate_version" -v gpui_version="$version" -v license="$license" \
        -v description="$description" -v accesskit_pins="$accesskit_pins" '
        BEGIN {
            # Fork name → version of each AccessKit fork crate.
            n_pins = split(accesskit_pins, pins, ";")
            for (i = 1; i <= n_pins; i++) if (split(pins[i], pin, "=") == 2) accesskit[pin[1]] = pin[2]
            # [package] keys we set (key → value); to change another key, add a row.
            package["name"] = fork
            package["version"] = version
            package["description"] = description
            package["repository"] = "https://github.com/xuckless/parallax"
            package["readme"] = "README.md"
            if (license != "") package["license"] = license
        }
        function flush(   i, pin, line, key, dep) {
            # The fork version this table pins its dep to, or "" when it is no dep on a fork crate.
            pin = ""
            for (i = 1; i <= n; i++) {
                dep = lines[i]
                gsub(/^package = "|"$/, "", dep)
                if (lines[i] ~ /^package = "gpui-pre(-[a-z-]+)?"$/) pin = gpui_version
                else if (lines[i] ~ /^package = "parallax-accesskit-[a-z-]+"$/) {
                    if (!(dep in accesskit)) { print "no AccessKit fork crate " dep > "/dev/stderr"; exit 1 }
                    pin = accesskit[dep]
                }
            }
            for (i = 1; i <= n; i++) {
                line = lines[i]
                key = line
                sub(/ = .*/, "", key)
                # The exact pin in a fork dep table becomes the fork version, whatever version a patch hunk names.
                if (table == "[package]" && key in package) line = key " = \"" package[key] "\""
                else if (pin != "" && line ~ /^version = "=[^"]*"$/) line = "version = \"=" pin "\""
                else if (pin != "" && line ~ /^package = /) {
                    sub(/"gpui-pre/, "\"parallax-gpui", line)
                    dep = line
                    gsub(/^package = "|"$/, "", dep)
                    line = line "\npath = \"../" dep "\""
                }
                print line
            }
            n = 0
        }
        /^\[/ { flush(); table = $0 }
        { lines[++n] = $0 }
        END { flush() }
    ' "$src" > "$dest"
    [[ $(grep -c "^version = \"$crate_version\"$" "$dest") == 1 ]] || die "$fork/Cargo.toml: package version not set"
    [[ -z $license || $(grep -c "^license = \"$license\"$" "$dest") == 1 ]] || die "$fork/Cargo.toml: licence not set"
}

# Patch list for a README: file name and first header line of each patch in directory $1.
shopt -s nullglob
patch_list() {
    local list patch
    list="$(for patch in "$1"/*.patch; do printf -- '- `%s`: %s\n' "$(basename "$patch")" "$(head -n1 "$patch")"; done)"
    echo "${list:-(none)}"
}
gpui_patches="$(patch_list patches)"
accesskit_patches="$(patch_list third_party/accesskit/patches)"

rm -rf "$out"
mkdir -p "$out"
members=()
for dir in "$in"/gpui-pre*/; do
    crate="$(basename "$dir")"
    fork="$(fork_name "$crate")"
    dest="$out/$fork"
    cp -a "$dir" "$dest"
    # Packaging leftovers of the gpui-pre tarball (and the .git a patch session leaves); cargo regenerates them.
    rm -rf "$dest/.cargo-checksum.json" "$dest/Cargo.toml.orig" "$dest/Cargo.lock" "$dest/.git"
    [[ -f $dest/LICENSE-APACHE ]] || die "$crate has no LICENSE-APACHE"
    zed_crate="$(sed -n 's/^zed-crate = "\(.*\)"$/\1/p' "$dest/Cargo.toml")"
    [[ -n $zed_crate ]] || die "$crate has no [package.metadata.gpui-pre] zed-crate"
    # The rows of `ported` this crate is in: its licence terms, licence files and README credits.
    terms="" credits=""
    for row in "${ported[@]}"; do
        IFS='|' read -r crates term licence_file credit <<<"$row"
        [[ " $crates " == *" $crate "* ]] || continue
        # A term two sources share (Flutter's and Chromium's BSD-3-Clause) is named once.
        [[ -z $term || $terms == *" AND $term"* ]] || terms+=" AND $term"
        [[ -z $licence_file ]] || cp "${licence_file%%:*}" "$dest/${licence_file##*:}"
        credits+=$'\n'"$credit"
    done
    license="${terms:+Apache-2.0$terms}"

    rewrite_manifest "$dir/Cargo.toml" "$dest/Cargo.toml" "$fork" "$version" "$license" \
        "Parallax's build of GPUI $zed_crate: upstream gpui-pre $upstream_version (Zed ${zed_rev:0:7}) + Parallax patches"

    # Anything still naming gpui-pre (outside the description and the gpui-pre metadata table) was missed.
    leftover="$(grep -n 'gpui-pre' "$dest/Cargo.toml" | grep -v '^[0-9]*:description = \|^[0-9]*:\[package.metadata.gpui-pre\]$' || true)"
    [[ -z $leftover ]] || die "$fork/Cargo.toml still names gpui-pre:
$leftover"

    cat > "$dest/README.md" <<README
# $fork

Parallax's build of GPUI's \`$zed_crate\` crate, published so [Parallax](https://github.com/xuckless/parallax) crates
can ship its patches. The code is upstream \`$crate\` $upstream_version (on crates.io for a gpui-pre release, vendored from
Zed's tree by [vendor-zed.py](https://github.com/xuckless/parallax/blob/main/docs/vendor-zed.md) for a \`-zed.\` snapshot),
a snapshot of [zed-industries/zed@${zed_rev:0:7}](https://github.com/zed-industries/zed/tree/$zed_rev), plus these
Parallax patches:

$gpui_patches

The library name is upstream's, so code uses it unchanged. Version $version: the upstream version, then the patch
revision ([version scheme](https://github.com/xuckless/parallax/blob/main/docs/gpui-fork-versions.md)). Generated by [fork-crates.sh](https://github.com/xuckless/parallax/blob/main/scripts/fork-crates.sh).

GPUI is by Zed Industries, Apache-2.0 (see LICENSE-APACHE). Parallax is not affiliated with or endorsed by Zed Industries.$credits
README
    members+=("$fork")
done
[[ ${#members[@]} -gt 0 ]] || die "no gpui-pre* crates in $in"

# The AccessKit adapters GPUI's desktop backends use, with our hooks (docs/accesskit-fork-crates.md). They
# keep AccessKit's licence (MIT OR Apache-2.0) and ship its licence files.
while read -r crate vendored; do
    dir="$accesskit_in/$crate"
    [[ -d $dir ]] || die "$crate is in third_party/accesskit/upstream/UPSTREAM but not vendored"
    fork="$(accesskit_fork_name "$crate")"
    crate_version="$(fork_accesskit_version "$vendored")"
    dest="$out/$fork"
    cp -a "$dir" "$dest"
    # Packaging leftovers of the crates.io tarball (and the .git a patch session leaves); cargo regenerates them.
    rm -rf "$dest/.cargo_vcs_info.json" "$dest/Cargo.toml.orig" "$dest/Cargo.lock" "$dest/.git"
    for licence_file in "${accesskit_licences[@]}"; do cp "${licence_file%%:*}" "$dest/${licence_file##*:}"; done
    grep -q '^license = "MIT OR Apache-2.0"$' "$dir/Cargo.toml" || die "$crate's licence is no longer MIT OR Apache-2.0"
    rewrite_manifest "$dir/Cargo.toml" "$dest/Cargo.toml" "$fork" "$crate_version" "" \
        "Parallax's build of AccessKit's $crate $vendored, with Parallax's hooks for GPUI"

    cat > "$dest/README.md" <<README
# $fork

Parallax's build of [AccessKit](https://github.com/AccessKit/accesskit)'s \`$crate\` crate, published so
[Parallax](https://github.com/xuckless/parallax)'s GPUI fork (\`parallax-gpui*\`) can use the hooks it needs (native
views in the accessibility tree, and fixes AccessKit does not have yet). The code is \`$crate\`
$vendored from crates.io, plus these Parallax patches:

$accesskit_patches

The library name is upstream's, so code uses it unchanged. Version $crate_version: AccessKit's version, then the
\`parallax-gpui\` version it is built with ([AccessKit fork crates](https://github.com/xuckless/parallax/blob/main/docs/accesskit-fork-crates.md)).
Generated by [fork-crates.sh](https://github.com/xuckless/parallax/blob/main/scripts/fork-crates.sh).

AccessKit is by The AccessKit Authors, under the MIT License or the Apache License 2.0, at your option (see
LICENSE-MIT, LICENSE-APACHE); Parallax's patches are under the same terms. Parts are derived from Chromium (Copyright
The Chromium Authors), under the BSD 3-Clause License (see LICENSE.chromium). Parallax is not affiliated with or
endorsed by the AccessKit project.
README
    members+=("$fork")
done <<<"$accesskit_crates"

# Every fork crate a manifest depends on (optional ones too) must be one we build, or its publish cannot resolve.
missing="$(sed -n -E 's/^package = "(parallax-(gpui|accesskit)[a-z-]*)"$/\1/p' "$out"/*/Cargo.toml | sort -u \
    | comm -23 - <(printf '%s\n' "${members[@]}" | sort))"
[[ -z $missing ]] || die "these are depended on but not vendored (add a vendor root in sync-upstream.sh, or a crate to
third_party/accesskit/upstream/):
$missing"

# The fork crates as one workspace, so `cargo package --workspace` verifies each crate against the just-packaged
# others before any is on crates.io. resolver 2, as upstream's manifests.
{
    printf '# Generated by scripts/fork-crates.sh. Never edit.\n[workspace]\nresolver = "2"\nmembers = [\n'
    printf '    "%s",\n' "${members[@]}"
    printf ']\n'
} > "$out/Cargo.toml"
echo "built $out: ${#members[@]} crates at $version"
