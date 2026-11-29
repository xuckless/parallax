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
