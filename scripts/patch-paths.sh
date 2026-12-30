#!/usr/bin/env bash
# Translate a git-format patch between the vendored layout (paths relative to upstream/, a/gpui_platform_ios/src/x.rs)
# and the GPUI repository's layout (a/crates/gpui_platform_ios/src/x.rs), so one patch applies to both. Writes the
# result to stdout.
# Usage: scripts/patch-paths.sh to-gpui [--fork] <in.patch> | to-vendored <in.patch>
# Only header lines (diff --git, ---, +++, rename/copy from/to) are rewritten; hunk bodies pass through untouched.
# --fork (sync-fork.sh, for our GPUI fork's branch) leaves out every file section the `untranslatable` table marks
# `drop` instead of refusing it: a */Cargo.toml (sync-fork.sh appends the hand-written GPUI manifest change from
# patches/gpui/) (docs/patch-translation.md).
set -euo pipefail

# Vendored crate dir (its package name) → its dir in zed-industries/gpui at the commit in upstream/UPSTREAM (UPSTREAM's
# crate list). To extend: add one row per new upstream/ dir.
crates="
gpui                    crates/gpui
gpui-macros             crates/gpui_macros
gpui_bench_metrics      crates/bench_metrics
gpui_derive_refineable  crates/refineable/derive_refineable
gpui_http_client        crates/http_client
gpui_platform           crates/gpui_platform
gpui_platform_apple     crates/gpui_platform_apple
gpui_platform_ios       crates/gpui_platform_ios
gpui_platform_linux     crates/gpui_platform_linux
gpui_platform_macos     crates/gpui_platform_macos
gpui_platform_web       crates/gpui_platform_web
gpui_platform_windows   crates/gpui_platform_windows
gpui_refineable         crates/refineable
gpui_renderer_d3d11     crates/gpui_renderer_d3d11
gpui_renderer_metal     crates/gpui_renderer_metal
gpui_renderer_wgpu      crates/gpui_renderer_wgpu
gpui_scheduler          crates/gpui_scheduler
gpui_shared_string      crates/gpui_shared_string
gpui_sum_tree           crates/sum_tree
gpui_util               crates/gpui_util
"

# Vendored paths with no faithful counterpart in GPUI's tree (glob → under --fork → reason). The script refuses
# them, but under --fork leaves the `drop` rows' sections out: a patch to nothing else becomes an empty fork commit.
# To extend: add a row when a sync finds a file that crates.io packaging adds or rewrites wholesale.
untranslatable="
*/Cargo.toml                                  drop    normalized on publish; hand-write the GPUI manifest change
*/Cargo.toml.orig                             refuse  crates.io packaging artifact
*/Cargo.lock                                  refuse  crates.io packaging artifact
*/.cargo-checksum.json                        refuse  cargo vendor artifact
"

die() { echo "patch-paths: $*" >&2; exit 1; }

# Arguments → (direction, what to do with a manifest section, patch). To extend: one row per accepted form.
case "$#:${1:-}:${2:-}" in
    "3:to-gpui:--fork") direction=to-gpui mode=fork patch="$3" ;;
    2:to-gpui:* | 2:to-vendored:*) direction="$1" mode=file patch="$2" ;;
    *) die "usage: $0 to-gpui [--fork] <in.patch> | to-vendored <in.patch>" ;;
esac
[[ -f $patch ]] || die "no such patch: $patch"

declare -a vendored=() repo=()
while read -r v z; do
    [[ -n $v ]] && vendored+=("$v") && repo+=("$z")
done <<< "$crates"

# Echo the translated path, or die if it is not in $crates or its vendored side is in $untranslatable.
translate() {
    local path="$1" vpath="" out="" best=-1 i
    [[ $path == /dev/null ]] && { echo "$path"; return; }
    for i in "${!vendored[@]}"; do
        if [[ $direction == to-gpui && $path == "${vendored[$i]}/"* ]]; then
            vpath="$path"
            out="${repo[$i]}/${path#"${vendored[$i]}/"}"
        elif [[ $direction == to-vendored && $path == "${repo[$i]}/"* && ${#repo[$i]} -gt $best ]]; then
            # Longest prefix wins: crates/refineable/derive_refineable sits inside crates/refineable.
            best=${#repo[$i]}
            out="${vendored[$i]}/${path#"${repo[$i]}/"}"
            vpath="$out"
        fi
    done
    [[ -n $out ]] || die "path not in the crate table: $path"
    while read -r glob _ reason; do
        # shellcheck disable=SC2053 # $glob is a pattern on purpose
        [[ -n $glob && $vpath == $glob ]] && die "cannot translate $path: $reason"
    done <<< "$untranslatable"
    echo "$out"
}

# Patch sections: preamble (commit message) → header (per file) → hunk; a new "diff --git" starts a header, or a
# dropped section (a `drop` row's file under --fork), whose lines are left out until the next "diff --git".
section=preamble
result=""
while IFS= read -r line || [[ -n $line ]]; do
    case "$section:$line" in
        *:"diff --git "*)
            section=header
            read -r _ _ a b <<< "$line"
            [[ $a == a/* && $b == b/* ]] || die "unsupported diff line (quoted or spaced path?): $line"
            # Under --fork, a file whose `untranslatable` row says `drop` is left out.
            fork=refuse
            while read -r glob how _; do
                # shellcheck disable=SC2053 # $glob is a pattern on purpose
                [[ -n $glob && ${b#b/} == $glob ]] && { fork=$how; break; }
            done <<< "$untranslatable"
            if [[ $mode == fork && $fork == drop ]]; then
                section=dropped
                continue
            fi
            # Separate assignments: a failing $(translate) exits only when it is the whole assignment.
            from="${b#b/}"
            a="$(translate "${a#a/}")"
            b="$(translate "$from")"
            line="diff --git a/$a b/$b"
            ;;
        header:"@@"*) section=hunk ;;
        header:"--- a/"* | header:"+++ b/"*) path="$(translate "${line:6}")"; line="${line:0:6}$path" ;;
        header:"--- /dev/null" | header:"+++ /dev/null") ;;
        header:"rename from "* | header:"copy from "*) path="$(translate "${line#* from }")"; line="${line%% from *} from $path" ;;
        header:"rename to "* | header:"copy to "*) path="$(translate "${line#* to }")"; line="${line%% to *} to $path" ;;
        dropped:*) continue ;;
        *) ;;
    esac
    result+="$line"$'\n'
done < "$patch"
[[ $section != preamble ]] || die "no 'diff --git' header found: $patch is not a git-format patch"
printf '%s' "$result"
