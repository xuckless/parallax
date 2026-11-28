#!/usr/bin/env bash
# Runs one command (a `cargo parallax run …`) in a directory with its output in a log, and waits for the log lines
# that prove it ran. Passes when every <pattern> (a fixed string, not a regex) shows in the log; fails when the time
# runs out first or the command exits with a failure. Then it stops the command and every process under it, or with
# --detach leaves it running once the lines show (a server a later step uses). Gate 5's desktop, iOS and web jobs use
# it, and linux-run-check.sh inside its private GNOME Shell; it runs the same locally (docs/ci-gate5.md).
#
# Usage: scripts/run-check.sh [--log <file>] [--timeout <seconds>] [--detach] <dir> <pattern>… -- <command…>
#   --log      where the command's output goes (default: target/run-check/<dir's name>.log)
#   --timeout  how long the lines may take (default 900: a clean checkout's first run builds GPUI)
# Needs: bash, grep, and pgrep (Linux, macOS) or Git Bash's /proc/<pid>/winpid and taskkill (Windows).
set -uo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)

usage() {
  echo "usage: scripts/run-check.sh [--log <file>] [--timeout <seconds>] [--detach] <dir> <pattern>… -- <command…>" >&2
  exit 2
}
log='' timeout=900 detach=false
while (($#)); do
  case $1 in
    --log) (($# >= 2)) || usage; log=$2; shift 2 ;;
    --timeout) (($# >= 2)) || usage; timeout=$2; shift 2 ;;
    --detach) detach=true; shift ;;
    *) break ;;
  esac
done
(($# >= 1)) || usage
dir=$1; shift
patterns=()
while (($#)) && [[ $1 != -- ]]; do patterns+=("$1"); shift; done
((${#patterns[@]} && $# >= 2)) || usage
shift
log=${log:-$repo/target/run-check/$(basename "$dir").log}
mkdir -p "$(dirname "$log")"

(cd "$dir" && exec "$@") >"$log" 2>&1 &
run=$!

# Every process under $1, children before grandchildren.
descendants() {
  local child
  for child in $(pgrep -P "$1" 2>/dev/null); do echo "$child"; descendants "$child"; done
}
# The command and everything it started (cargo, the app, simctl's console). Git Bash: Windows' own process tree.
# Disowned first, so bash prints no "Terminated" notice for the job it was.
stop() {
  disown "$run" 2>/dev/null
  if [[ -r /proc/$run/winpid ]]; then
    taskkill //T //F //PID "$(cat "/proc/$run/winpid")" >/dev/null 2>&1
  else
    local pids
    pids="$run $(descendants "$run")"
    # shellcheck disable=SC2086 # one pid per word
    kill $pids 2>/dev/null; sleep 1; kill -9 $pids 2>/dev/null
  fi
}
seen() {
  local pattern
  for pattern in "${patterns[@]}"; do grep -qF -- "$pattern" "$log" || return 1; done
}

# The outcome, one of: seen (every line showed), exited (the command ended first), timeout.
outcome=timeout
deadline=$((SECONDS + timeout))
while ((SECONDS < deadline)); do
  if seen; then outcome=seen; break; fi
  if ! kill -0 "$run" 2>/dev/null; then outcome=exited; break; fi
  sleep 1
done

failed=0
case $outcome in
  exited)
    wait "$run"; status=$?
    if ((status)); then echo "FAIL $dir: the command exited with status $status"; failed=1; fi ;;
  timeout) echo "FAIL $dir: not every line within ${timeout}s"; failed=1 ;;
  seen) ;;
esac
for pattern in "${patterns[@]}"; do
  if grep -qF -- "$pattern" "$log"; then echo "ok $dir: \"$pattern\""; else echo "FAIL $dir: no \"$pattern\" in $log"; failed=1; fi
done
if ((failed)); then
  tail -n 40 "$log"
  [[ $outcome == exited ]] || stop
  exit 1
fi
if [[ $outcome == seen && $detach == true ]]; then
  echo "run-check: left running (pid $run), output in $log"
  exit 0
fi
[[ $outcome == exited ]] || stop
exit 0
