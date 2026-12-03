#!/usr/bin/env bash
# VoiceOver's view of hello on an iOS simulator (docs/ios-a11y-checks.md): runs hello, opens its Accessibility screen,
# reads the elements UIKit gives VoiceOver through idb (`idb ui describe-all`, `describe-point` for the list's rows)
# and compares them with examples/hello/a11y/expected.json, then taps three controls and compares again.
#
# Usage: scripts/ios-a11y-checks.sh [<simulator name or udid>]   (default: the first available iPhone; macOS only)
# Needs: what `cargo parallax run ios` needs (docs/cli-ios.md), cargo-parallax installed, and idb: the `idb` client
# (pip install fb-idb) and `idb_companion` (brew install facebook/fb/idb-companion); IDB and IDB_COMPANION_BIN name
# them when they are not on PATH (not IDB_COMPANION: the idb client reads that as an address).
# Output: target/ios-a11y-checks/ (hello's log, each dump). Exits non-zero on a mismatch.
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
out=$repo/target/ios-a11y-checks
expected=$repo/examples/hello/a11y/expected.json
compare=(python3 "$repo/scripts/ios-a11y-compare.py")
idb=${IDB:-idb}
companion=${IDB_COMPANION_BIN:-idb_companion}
port=10882
mkdir -p "$out"

simulator=${1:-$(xcrun simctl list devices available --json | python3 -c 'import json,sys; print(next(d["udid"] for ds in json.load(sys.stdin)["devices"].values() for d in ds if d["name"].startswith("iPhone")))')}
udid=$(xcrun simctl list devices available --json | python3 -c '
import json, sys
want = sys.argv[1]
print(next(d["udid"] for ds in json.load(sys.stdin)["devices"].values() for d in ds if want in (d["name"], d["udid"])))' "$simulator")

companion_pid='' run_pid=''
# Ending the app ends `cargo parallax run`'s log stream, and so the run.
cleanup() {
  xcrun simctl terminate "$udid" io.github.xuckless.parallax.hello 2>/dev/null || true
  for pid in $companion_pid $run_pid; do kill "$pid" 2>/dev/null || true; done
}
trap cleanup EXIT

"$repo/scripts/run-check.sh" --detach --log "$out/hello.log" examples/hello "window open" -- \
  cargo parallax run ios --simulator "$udid" | tee "$out/run-check.txt"
run_pid=$(sed -n 's/.*left running (pid \([0-9]*\)).*/\1/p' "$out/run-check.txt")
"$companion" --udid "$udid" --grpc-port "$port" > "$out/companion.log" 2>&1 &
companion_pid=$!
for _ in $(seq 1 30); do nc -z localhost "$port" 2>/dev/null && break; sleep 1; done
"$idb" connect localhost "$port" > /dev/null

# Right after launch the simulator's accessibility service can miss idb's frontmost request ("retry the read") or
# answer with the bare application, and on a slow runner a tap can take a minute to reach the app (CI run
# 47006500686: the dump after tapping Accessibility still showed the first screen): retry until the node <id> shows,
# for up to 90 s.
dump() {
  for _ in $(seq 1 45); do
    "$idb" ui describe-all --udid "$udid" > "$out/$1.json" 2> "$out/$1.err" &&
      grep -q "\"AXUniqueId\":\"$2\"" "$out/$1.json" && return 0
    sleep 2
  done
  echo "FAIL $1: no $2 within 90 s" >&2
  cat "$out/$1.err" >&2
  return 1
}
tap() { read -r x y < <("${compare[@]}" center "$out/$1.json" "$2"); "$idb" ui tap --udid "$udid" "$x" "$y"; sleep 1; }

failed=0
dump main a11y-open
tap main a11y-open
dump screen a11y-back
echo "== nodes"
"${compare[@]}" check "$expected" "$out/screen.json" || failed=1
# idb lists the list as one group, not its rows (it does not walk semantic containers): probe down its frame.
echo "== rows of a11y-list"
: > "$out/rows.jsonl"
while read -r x y; do
  "$idb" ui describe-point --udid "$udid" "$x" "$y" >> "$out/rows.jsonl" 2> /dev/null || true
  echo >> "$out/rows.jsonl"
done < <("${compare[@]}" points "$out/screen.json" a11y-list)
"${compare[@]}" rows "$expected" "$out/rows.jsonl" a11y-list || failed=1
# Each tap is an `actions` row of expected.json; a touch, not VoiceOver's action, but VoiceOver reads the result.
for id in a11y-increment a11y-checkbox a11y-switch; do
  echo "== after tapping $id"
  tap screen "$id"
  # The tap may reach the app late (see dump): read again until the expected values show, for up to 90 s.
  for _ in $(seq 1 45); do
    dump "after-$id" "$id"
    "${compare[@]}" check "$expected" "$out/after-$id.json" "$id" > /dev/null && break
    sleep 2
  done
  "${compare[@]}" check "$expected" "$out/after-$id.json" "$id" || failed=1
done
exit $failed
