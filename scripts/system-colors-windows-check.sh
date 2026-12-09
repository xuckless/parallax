#!/usr/bin/env bash
# Live system colours on Windows (docs/system-colors.md): examples/widgets is launched, the OS accent is changed
# while it runs, and the demo must log a new snapshot carrying the new accent (UISettings::ColorValuesChanged) and
# draw its "Accent" chip in that colour (the chip is decorative: no UI Automation node, so its pixels are read from
# touch-inject's screenshot, as scripts/system-colors-checks.sh does on Linux).
#
# The accent changes as Settings > Personalization > Colors does: the Explorer\Accent registry values (the palette
# UISettings reads), then WM_SETTINGCHANGE "ImmersiveColorSet" to every window. The runner is a throwaway VM, so the
# accent is not put back.
#
# Usage: scripts/system-colors-windows-check.sh
# Needs: Git Bash on Windows with a desktop session and python3 (as CI's windows runners have).
# Output: target/system-colors-checks-windows/: the app's log, before.raw, accent.raw (touch-inject's raw RGBA).
set -euo pipefail

repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
out=$repo/target/system-colors-checks-windows
bin=$repo/target/debug
mkdir -p "$out"
cargo build --quiet -p widgets -p touch-inject

pid=
stop() { [[ -z $pid ]] || taskkill //F //PID "$pid" >/dev/null 2>&1 || true; }
trap stop EXIT
"$bin/touch-inject.exe" park
"$bin/touch-inject.exe" launch "$(cygpath -w "$bin/widgets.exe")" "$(cygpath -w "$out/widgets.log")" >"$out/pid"
pid=$(<"$out/pid")
inject() { MSYS2_ARG_CONV_EXCL='*' "$bin/touch-inject.exe" "$pid" "$@"; }
inject raise
inject place 420 760

# Waits until the demo has logged $1 snapshots (the observer logs each), then screenshots the window to $2.
expect_snapshot() {
  for _ in $(seq 100); do
    (($(grep -c 'widgets: system colours' "$out/widgets.log") >= $1)) && break
    sleep 0.2
  done
  (($(grep -c 'widgets: system colours' "$out/widgets.log") >= $1)) ||
    { echo "FAIL: no snapshot $1, see $out/widgets.log" >&2; exit 1; }
  sleep 0.5 # the frame after the snapshot
  inject screenshot "$(cygpath -w "$out/$2")"
}
# The accent chip's colour on screen: present (200 px or more) or absent (no row or column of 20 px: ClearType
# fringes dark text with blue pixels close to Windows' default accent, about 240 on this page, so a plain count
# sees the old accent where nothing draws it).
has_colour() {
  local count box
  count=$(python3 -I "$repo/scripts/pixels.py" "$out/$1" count "$2")
  box=$(python3 -I "$repo/scripts/pixels.py" "$out/$1" bbox "$2" 2>/dev/null) || box=
  echo "  $1: $count px of #$2${box:+, a surface at $box}"
  (($3 ? count >= 200 : ${#box} == 0)) || { echo "FAIL: $1 #$2 expected $3" >&2; exit 1; }
}
accent_in_log() { grep 'widgets: system colours' "$out/widgets.log" | tail -1 | sed -n 's/.*Accent #\([0-9A-Fa-f]\{6\}\).*/\1/p'; }

expect_snapshot 1 before.raw
before=$(accent_in_log)
# The demo logs more than one snapshot at startup: wait for one past those, not for the second overall.
snapshots=$(grep -c 'widgets: system colours' "$out/widgets.log")
echo "accent before: #$before"
# Dark red (#c42b1c), unless that is what it already is: the palette's eight entries (R, G, B, 255 each; UISettings
# reads Accent from the fourth) and AccentColorMenu (ABGR).
new=c42b1c
[[ ${before,,} != "$new" ]] || new=2b6cc4
palette=$(python3 -I -c "import sys; print((sys.argv[1] + 'ff') * 8)" "$new")
abgr=$(python3 -I -c "import sys; c = sys.argv[1]; print(int('ff' + c[4:6] + c[2:4] + c[0:2], 16))" "$new")
key='HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Accent'
MSYS2_ARG_CONV_EXCL='*' reg add "$key" /v AccentPalette /t REG_BINARY /d "$palette" /f
MSYS2_ARG_CONV_EXCL='*' reg add "$key" /v AccentColorMenu /t REG_DWORD /d "$abgr" /f
MSYS2_ARG_CONV_EXCL='*' reg add 'HKCU\SOFTWARE\Microsoft\Windows\DWM' /v AccentColor /t REG_DWORD /d "$abgr" /f
# The broadcast runs from a .ps1 file: inline, Git Bash's argument quoting turned the C# string's quotes into
# PowerShell parse errors (CI run 47261206645: "A positional parameter cannot be found").
cat >"$out/broadcast.ps1" <<'PS1'
Add-Type -Namespace W -Name N -MemberDefinition '[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, string l, uint f, uint t, out IntPtr r);'
$r = [IntPtr]::Zero
[W.N]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [IntPtr]::Zero, "ImmersiveColorSet", 2, 5000, [ref]$r) | Out-Null
PS1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$out/broadcast.ps1")"

expect_snapshot $((snapshots + 1)) accent.raw
now=$(accent_in_log)
echo "accent after: #$now"
[[ ${now,,} == "$new" ]] || { echo "FAIL: the snapshot carries #$now, not #$new" >&2; exit 1; }
has_colour accent.raw "$new" 1
has_colour accent.raw "$before" 0
echo "pass [system colours/windows/the accent changes live]"
