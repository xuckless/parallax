# Sourced, never run: the adb helpers android-smoke.sh, android-a11y.sh and android-native-view-checks.sh share.
# Sets $adb; the caller sets $serial (only_device finds it) before calling on_device or node_centre.

adb="${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}/platform-tools/adb"

# The serial of the only device adb sees. Otherwise fails, saying so as $1 (the calling script) and naming $2, the
# caller's other way to pick a device.
only_device() {
  local devices
  devices=$("$adb" devices | awk 'NR > 1 && $2 == "device" { print $1 }')
  [[ $(wc -w <<<"$devices") == 1 ]] || { echo "$1: need exactly one adb device, or $2; found: ${devices:-none}" >&2; return 1; }
  echo "$devices"
}

on_device() { "$adb" -s "$serial" shell "$@"; }

# A device that drops off adb mid-run. Ported from appium/appium-adb lib/tools/system-calls.ts @ v16.0.9
# (afeb7e91f6e78b59d1dae5d1da9fea7115777059): `reconnect`, `restartAdb` under `suppressKillServer`, `waitForDevice`
# and `ping`, and `adbExec`'s rule of running a command once more after its device came back. Copyright the
# appium-adb contributors. Apache-2.0, see third_party/appium/LICENSE. Ledger: third_party/appium/PORTED.md.
# Parallax changes: always `suppressKillServer` (one adb server serves every emulator on the machine: a restart would
# drop the others); the reconnect names $serial (`adb -s <serial> reconnect`), not every offline device; a command
# runs again only when it is idempotent, never when it may already have acted (a tap, a key, text). Dropped: the
# device list (one serial), `exclusive` commands, the root and timeout options.

# appium's ADB_RETRY_ERROR_PATTERNS, plus `offline`: what `adb get-state` prints for a device that dropped off.
offline_states='offline|not found|still connecting|protocol fault'

# appium's `reconnect`, for $serial only: kicks its connection from the host side.
reconnect_device() { "$adb" -s "$serial" reconnect >/dev/null 2>&1; }

# appium's `waitForDevice`: once a second for up to $1 seconds, `wait-for-device` then `ping` (`echo ping`); a failed
# try reconnects $serial (`restartAdb` is suppressed). Fails when the time runs out.
wait_for_device() {
  local deadline=$((SECONDS + $1)) left
  while left=$((deadline - SECONDS)) && ((left > 0)); do
    timeout "$left" "$adb" -s "$serial" wait-for-device >/dev/null 2>&1 \
      && [[ $("$adb" -s "$serial" shell echo ping 2>/dev/null | tr -d '\r') == ping ]] && return 0
    reconnect_device || true
    sleep 1
  done
  return 1
}

# Runs $2 (trusted, through eval). When it fails while $serial is offline, waits up to $reconnect_seconds (default 30)
# for the device, then runs it once more only when $1 is `idempotent`. A `once` command may have landed before the
# device dropped, so it is not sent twice: run_online returns 0 and the caller's own check (a logcat line) decides.
# How a kind is handled after the device came back; add a kind with its row.
run_online() {
  local kind=$1 command=$2 state
  case $kind in idempotent | once) ;; *) echo "adb: run_online: kind is idempotent or once, not '$kind'" >&2; return 2 ;; esac
  eval "$command" && return 0
  state=$("$adb" -s "$serial" get-state 2>&1)
  [[ $state =~ $offline_states ]] || return 1
  echo "adb: $serial dropped off adb ($state); waiting for it" >&2
  wait_for_device "${reconnect_seconds:-30}" || { echo "adb: $serial did not come back" >&2; return 1; }
  case $kind in
    idempotent) eval "$command" ;;
    once) echo "adb: $serial is back; not sending again a command that may have acted: $command" >&2 ;;
  esac
}

# The centre of the first node whose content description or text is $1, as uiautomator dumps it: "x y" in device
# pixels, nothing when no node has that label. Without a screen reader patch 0094 makes the dump hold the whole tree.
# Parsed with regexes, not as XML: dumped to /dev/tty, the XML is followed by uiautomator's own status line.
node_centre() {
  "$adb" -s "$serial" exec-out uiautomator dump /dev/tty | python3 -I -c '
import re, sys
for node in re.finditer(r"<node [^>]*>", sys.stdin.read()):
    attrs = dict(re.findall(r"([a-z-]+)=\"([^\"]*)\"", node.group(0)))
    if sys.argv[1] in (attrs.get("content-desc"), attrs.get("text")):
        l, t, r, b = map(int, re.findall(r"-?\d+", attrs["bounds"]))
        print((l + r) // 2, (t + b) // 2)
        break
' "$1"
}
