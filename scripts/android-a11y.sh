#!/usr/bin/env bash
# Accessibility checks of a Parallax app on an Android emulator (docs/android-a11y-checks.md): TalkBack on or off,
# the app's accessibility tree as uiautomator dumps it, compared with an expected table, and TalkBack's
# explore-then-double-tap on one node. The app must already run (`cargo parallax run android`).
#
# Usage: scripts/android-a11y.sh talkback on|off             enable or disable TalkBack (secure settings)
#        scripts/android-a11y.sh dump [table]                 print the app's tree as table rows; with a table, diff
#        scripts/android-a11y.sh activate <label> <log line>  explore the node labelled <label> as a finger would,
#                                                             double tap, wait for the app to log <log line>
# ANDROID_SERIAL picks the emulator (default: the only adb device); APP the package (default: examples/hello's).
# Needs: ANDROID_HOME with platform-tools, python3. `activate` needs an emulator (its console injects the touches:
# TalkBack ignores `adb shell input`, which bypasses its touch explorer).
set -euo pipefail

adb="${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}/platform-tools/adb"
app=${APP:-io.github.xuckless.parallax.hello}
talkback=com.google.android.marvin.talkback/com.google.android.marvin.talkback.TalkBackService

die() { echo "android-a11y: $*" >&2; exit 1; }
serial=${ANDROID_SERIAL:-}
if [[ -z $serial ]]; then
  devices=$("$adb" devices | awk 'NR > 1 && $2 == "device" { print $1 }')
  [[ $(wc -w <<<"$devices") == 1 ]] || die "need exactly one adb device, or ANDROID_SERIAL; found: ${devices:-none}"
  serial=$devices
fi
on_device() { "$adb" -s "$serial" shell "$@"; }

# The app's nodes, one row each in document order: class, content description, text, then the flags that are set
# (checkable, checked, clickable, focusable, focused, password, scrollable, selected), tab-separated. Only nodes of
# `app` count, so the rows are what Parallax's adapter exposes plus Android's own frames above it.
rows() {
  on_device uiautomator dump /sdcard/parallax-a11y.xml >/dev/null
  on_device cat /sdcard/parallax-a11y.xml | python3 -I -c '
import sys, xml.etree.ElementTree as tree
flags = ["checkable", "checked", "clickable", "focusable", "focused", "password", "scrollable", "selected"]
for node in tree.parse(sys.stdin).iter("node"):
    if node.get("package") != sys.argv[1]:
        continue
    set_flags = " ".join(flag for flag in flags if node.get(flag) == "true")
    print("\t".join([node.get("class", ""), node.get("content-desc", ""), node.get("text", ""), set_flags]))
' "$app"
}

# The center of the first node labelled `$1`, in device pixels: "x y".
center_of() {
  on_device uiautomator dump /sdcard/parallax-a11y.xml >/dev/null
  on_device cat /sdcard/parallax-a11y.xml | python3 -I -c '
import re, sys, xml.etree.ElementTree as tree
for node in tree.parse(sys.stdin).iter("node"):
    if node.get("content-desc") == sys.argv[1] or node.get("text") == sys.argv[1]:
        l, t, r, b = map(int, re.findall(r"-?\d+", node.get("bounds")))
        print((l + r) // 2, (t + b) // 2)
        break
' "$1"
}

# One finger on the touchscreen through the emulator console: `touch X Y DOWN` (1) or up (0).
touch() { "$adb" -s "$serial" emu event mouse "$1" "$2" 0 "$3" >/dev/null; }

case ${1:-} in
  talkback)
    case ${2:-} in
      on)
        # Granted first: TalkBack's notification prompt would otherwise cover the app on first start.
        on_device pm grant "${talkback%%/*}" android.permission.POST_NOTIFICATIONS || true
        on_device settings put secure enabled_accessibility_services "$talkback"
        on_device settings put secure accessibility_enabled 1
        ;;
      off) on_device settings put secure enabled_accessibility_services '""' ;;
      *) die "talkback on|off" ;;
    esac
    ;;
  dump)
    if [[ -z ${2:-} ]]; then
      rows
    else
      # A uiautomator dump activates the app's tree; a grafted tree comes a frame later, so without TalkBack it may
      # be missing from the first dump. One retry covers that.
      # rows reads no stdin: adb would take part of the table the pipe feeds diff.
      grep -v '^#' "$2" | diff - <(rows </dev/null) >/dev/null || sleep 1
      grep -v '^#' "$2" | diff -u - <(rows </dev/null) && echo "android-a11y: tree matches $2"
    fi
    ;;
  activate)
    [[ -n ${3:-} ]] || die "activate <label> <log line>"
    read -r x y < <(center_of "$2") || die "no node labelled '$2'"
    on_device logcat -c
    # Held for a second: TalkBack's touch explorer turns it into hover events (the adapter's on_hover_event), and
    # TalkBack puts accessibility focus on the node there.
    touch "$x" "$y" 1; sleep 0.5; touch "$x" $((y + 2)) 1; sleep 0.5; touch "$x" $((y + 2)) 0
    sleep 1
    # A double tap anywhere activates the focused node: TalkBack sends ACTION_CLICK.
    for _ in 1 2; do touch "$x" "$y" 1; touch "$x" "$y" 0; done
    for _ in $(seq 20); do
      if on_device logcat -d | grep -qF -- "$3"; then
        echo "android-a11y: '$2' activated: the app logged '$3'"
        exit 0
      fi
      sleep 0.5
    done
    die "'$2' activated, but the app never logged '$3'"
    ;;
  *) sed -n '2,13p' "$0" >&2; exit 2 ;;
esac
