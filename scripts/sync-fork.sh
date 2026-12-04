#!/usr/bin/env bash
# Rebuild the `parallax` branch of our Zed fork: the Zed commit in upstream/UPSTREAM plus one commit per
# patches/*.patch (translated with patch-paths.sh to-zed --fork, plus its hand-written Zed manifest change
# from patches/zed/<name>.manifest.patch when it has a */Cargo.toml section), then force-push that one branch.
# Run after each sync.
# Usage: scripts/sync-fork.sh [--no-push] [DIR]    (DIR: scratch Zed checkout, default build/zed-fork; reused)
#   --no-push builds the branch in DIR and stops: the check that every patch translates and applies to Zed.
# Idempotent: commit dates are pinned to the base commit's, so an unchanged input rebuilds the same SHAs.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
zed_url="https://github.com/zed-industries/zed.git"
fork_url="https://github.com/xuckless/zed.git"
branch="parallax"
push=yes
if [[ ${1:-} == --no-push ]]; then push=no; shift; fi
dir="$(realpath -m "${1:-$root/build/zed-fork}")"

die() { echo "sync-fork: $*" >&2; exit 1; }

base="$(sed -n 's/^Zed commit: *\([0-9a-f]\{40\}\).*/\1/p' "$root/upstream/UPSTREAM")"
[[ -n $base ]] || die "no Zed commit in upstream/UPSTREAM"

# Zed is huge: shallow, blobless fetch of the one base commit; sparse checkout pulls blobs only for files we touch.
[[ -d $dir/.git ]] || git init -q "$dir"
git -C "$dir" remote remove zed 2> /dev/null || true
git -C "$dir" remote add zed "$zed_url"
git -C "$dir" fetch -q --depth=1 --filter=blob:none zed "$base" || die "cannot fetch zed $base"

shopt -s nullglob
patches=("$root"/patches/*.patch)
translated="$dir.patches"
rm -rf "$translated"
mkdir -p "$translated"
paths=('/crates/gpui*/')
for patch in "${patches[@]}"; do
    name="$(basename "$patch" .patch)"
    out="$translated/$name.patch"
    "$root/scripts/patch-paths.sh" to-zed --fork "$patch" > "$out" || die "cannot translate $patch"
    # A manifest section has no mechanical Zed equivalent: its Zed change is hand-written (docs/patch-translation.md).
    manifest="$root/patches/zed/$name.manifest.patch"
    if grep -q '^diff --git a/[^ ]*/Cargo\.toml ' "$patch"; then
        [[ -f $manifest ]] || die "$name.patch changes a Cargo.toml: write its Zed change in patches/zed/$name.manifest.patch"
        sed -n '/^diff --git /,$p' "$manifest" >> "$out"
    fi
    mapfile -t -O "${#paths[@]}" paths < <(sed -n 's|^+++ b/|/|p' "$out")
done

git -C "$dir" sparse-checkout set --no-cone "${paths[@]}"
git -C "$dir" checkout -q --force -B "$branch" "$base"
git -C "$dir" clean -qfdx

# Pin dates so a rerun on the same inputs yields the same commits and the push is a no-op.
GIT_AUTHOR_DATE="$(git -C "$dir" log -1 --format=%cI "$base")"
GIT_COMMITTER_DATE="$GIT_AUTHOR_DATE"
export GIT_AUTHOR_DATE GIT_COMMITTER_DATE

for patch in "${patches[@]}"; do
    out="$translated/$(basename "$patch")"
    # A patch with only a manifest change Zed already has translates to nothing; it still gets its (empty) commit.
    if grep -q '^diff --git ' "$out"; then
        # A hunk beside one of gpui-pre's own edits (`// Modified for gpui-pre`) differs in its outer context line
        # only (0152: build.rs's `vendor/gpui`); two lines of context still place it (docs/patch-translation.md).
        context=()
        git -C "$dir" apply --check "$out" 2> /dev/null || context=(-C2)
        git -C "$dir" apply --check "${context[@]}" "$out" || die "$(basename "$patch") does not apply to zed $base"
        git -C "$dir" apply --index "${context[@]}" "$out"
    fi
    # Subject = first header line, body = the rest of the header (everything above the first `diff --git`).
    header="$(sed '/^diff --git /,$d' "$patch")"
    git -C "$dir" commit -q --allow-empty -m "$(head -n 1 <<< "$header")" -m "$(tail -n +2 <<< "$header")"
done

if [[ $push == no ]]; then
    echo "built $branch in $dir at $(git -C "$dir" rev-parse HEAD) (zed $base + ${#patches[@]} patches); not pushed"
    exit 0
fi
git -C "$dir" push -q --force "$fork_url" "refs/heads/$branch:refs/heads/$branch" || die "push to $fork_url failed"
echo "pushed $fork_url $branch at $(git -C "$dir" rev-parse HEAD) (zed $base + ${#patches[@]} patches)"
