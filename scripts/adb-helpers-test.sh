#!/usr/bin/env bash
# Rows for adb-helpers.sh's run_online (a device dropping off adb mid-step) against a fake adb that records its calls:
# which commands run again, and that the shared adb server is never restarted. No device needed; CI's android-smoke
# job runs it before its emulator (docs/android-smoke.md).
# Usage: scripts/adb-helpers-test.sh
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The fake adb: `-s <serial> <command…>`. $work/state is what get-state prints; each `reconnect` counts down
# $work/back_after and, at zero, brings the device back (-1: never).
mkdir -p "$work/sdk/platform-tools"
cat >"$work/sdk/platform-tools/adb" <<'FAKE'
#!/usr/bin/env bash
work=$(dirname "$(dirname "$(dirname "$0")")")
echo "$*" >>"$work/calls"
[[ $1 == -s ]] && shift 2
state=$(cat "$work/state")
case $* in
  get-state) [[ $state == device ]] && echo device || { echo "error: device $state" >&2; exit 1; } ;;
  reconnect)
    left=$(cat "$work/back_after")
    if ((left > 0)); then echo $((left - 1)) >"$work/back_after"; fi
    if ((left == 1)); then echo device >"$work/state"; fi ;;
  wait-for-device) [[ $state == device ]] ;;
  "shell echo ping") [[ $state == device ]] && echo ping ;;
  *) exit 1 ;;
esac
FAKE
chmod +x "$work/sdk/platform-tools/adb"
export ANDROID_HOME=$work/sdk
# shellcheck source=adb-helpers.sh
source "$repo/scripts/adb-helpers.sh"
serial=emulator-5554
reconnect_seconds=3

# The step's command: counts its runs; $work/drops says whether this run drops the device and fails.
step_command() {
  echo run >>"$work/runs"
  [[ $(cat "$work/drops") == yes ]] || return 0
  echo no >"$work/drops"
  echo offline >"$work/state"
  return 1
}

failed=0
# (row name, kind, the first run drops the device: yes / fails online: fail, reconnects until it is back (-1 never),
#  run_online's status, how many times the command ran)
rows=(
  "idempotent, back after a reconnect: runs again|idempotent|yes|1|0|2"
  "once, back after a reconnect: not sent twice|once|yes|1|0|1"
  "fails while online: no reconnect, fails|idempotent|fail|1|1|1"
  "never back: fails within reconnect_seconds|idempotent|yes|-1|1|1"
  "unknown kind: refused, not run|twice|yes|1|2|0"
)
for row in "${rows[@]}"; do
  IFS='|' read -r name kind drops back_after want_status want_runs <<<"$row"
  : >"$work/calls"
  : >"$work/runs"
  echo device >"$work/state"
  echo "$back_after" >"$work/back_after"
  if [[ $drops == fail ]]; then
    echo no >"$work/drops"
    command='step_command && false'
  else
    echo "$drops" >"$work/drops"
    command=step_command
  fi
  status=0
  run_online "$kind" "$command" 2>/dev/null || status=$?
  runs=$(wc -l <"$work/runs")
  if [[ $status != "$want_status" || $runs != "$want_runs" ]]; then
    echo "FAIL $name: status $status (want $want_status), ran $runs times (want $want_runs)" >&2
    failed=1
  fi
  # Never a server restart nor a reconnect of every offline device: other emulators share the adb server.
  if grep -Eq 'kill-server|start-server|reconnect offline' "$work/calls" || grep -E 'reconnect' "$work/calls" | grep -vq "^-s $serial "; then
    echo "FAIL $name: touched the shared adb server: $(tr '\n' ';' <"$work/calls")" >&2
    failed=1
  fi
done
((failed == 0)) && echo "adb-helpers-test: ${#rows[@]} rows passed"
exit "$failed"
