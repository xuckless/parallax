#!/usr/bin/env bash
# Silent-drift check for a sync: per patch, the files it touches that GPUI changed between two commits, with the size
# of GPUI's change. A patch can apply cleanly yet act on changed code; read GPUI's diff of every file listed.
# Usage: scripts/patch-drift.sh OLD NEW [--diff]   (GPUI commits: the old upstream/UPSTREAM one and the new one)
#        --diff also prints GPUI's diff of each listed file once.
# Keeps a blobless GPUI fetch in build/gpui-drift/ (git-ignored, reused). Needs network (github.com).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
old="${1:?usage: scripts/patch-drift.sh OLD NEW [--diff]}" new="${2:?usage: scripts/patch-drift.sh OLD NEW [--diff]}"
gpui="build/gpui-drift"

[[ -d $gpui/.git ]] || { git init -q "$gpui" && git -C "$gpui" remote add origin "https://github.com/zed-industries/gpui.git"; }
git -C "$gpui" fetch -q --depth=1 --filter=blob:none origin "$old" "$new"
changed="$(git -C "$gpui" diff --name-only "$old" "$new" -- crates)"

shopt -s nullglob
listed=()
for patch in patches/*.patch; do
    hits=""
    # GPUI-layout paths; manifests are left out (hand-written, patches/gpui/).
    for file in $(scripts/patch-paths.sh to-gpui --fork "$patch" 2> /dev/null | sed -n 's|^+++ b/||p'); do
        grep -qxF "$file" <<< "$changed" || continue
        hits+=" ${file#crates/} ($(git -C "$gpui" diff --numstat "$old" "$new" -- "$file" | awk '{ print "+" $1 " -" $2 }'))"
        listed+=("$file")
    done
    echo "$(basename "$patch" .patch):${hits:- none}"
done
# No file listed (OLD = NEW, as right after a sync): no diff to print, and an empty pathspec would make git fail.
if [[ ${3:-} == --diff && ${#listed[@]} -gt 0 ]]; then
    mapfile -t files < <(printf '%s\n' "${listed[@]}" | sort -u)
    git -C "$gpui" diff "$old" "$new" -- "${files[@]}"
fi
