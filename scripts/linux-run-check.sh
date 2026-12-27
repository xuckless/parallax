#!/usr/bin/env bash
# `cargo parallax run linux` for one example inside a private headless GNOME Shell (mutter as a Wayland compositor,
# its own D-Bus session), waiting for the log lines that prove the app ran; nothing shows on a desktop. Gate 5's
# linux job runs it (docs/ci.md); it runs the same locally. With --x11 the app runs on the Shell's Xwayland instead.
#
# Usage: scripts/linux-run-check.sh [--x11] <example> <pattern>… [-- <app args>…]
#   Runs examples/<example> with `cargo parallax run linux [-- <app args>]` through run-check.sh: passes when every
#   <pattern> (a fixed string) shows in its log within run-check.sh's time, then stops it.
#        scripts/linux-run-check.sh [--x11] --exec <command…>
#   Runs <command…> inside that Shell instead, its output untouched (scripts/speed-numbers.sh); its status is the exit.
# Needs: cargo-parallax on PATH (`cargo install --path crates/cli`), gnome-shell (with --headless), dbus-run-session;
# --x11: Xwayland.
# The log and the Shell's log go to target/linux-run-check/<example>/ (<example>-x11/ with --x11).
set -uo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)

if [[ ${1:-} == --session ]]; then
  shift
  work=$1 shell_x11=$2 xwayland=$3 example=$4; shift 4
  command=("$@") patterns=() app=()
  while (($#)); do
    [[ $1 == -- ]] && { shift; app=("$@"); break; }
    patterns+=("$1"); shift
  done
  gnome-shell --headless --unsafe-mode --wayland $shell_x11 --virtual-monitor 1280x800 >"$work/shell.log" 2>&1 &
  shell=$!
  for _ in $(seq 150); do [[ -S $XDG_RUNTIME_DIR/wayland-0 ]] && break; sleep 0.1; done
  [[ -S $XDG_RUNTIME_DIR/wayland-0 ]] || { echo "linux-run-check: gnome-shell --headless did not start"; tail -5 "$work/shell.log"; kill $shell; exit 1; }
  export WAYLAND_DISPLAY=wayland-0
  if [[ $xwayland == yes ]]; then
    # mutter names the display it reserved for Xwayland ("Using public X11 display :N, …"); the app finds X11 only
    # without a Wayland display.
    DISPLAY=$(sed -n 's/.*Using public X11 display \(:[0-9]*\),.*/\1/p' "$work/shell.log" | head -n 1)
    [[ -n $DISPLAY ]] || { echo "linux-run-check: the Shell named no X11 display"; kill $shell; exit 1; }
    # Its cookie, in the private runtime directory.
    XAUTHORITY=$(ls "$XDG_RUNTIME_DIR"/.mutter-Xwaylandauth.* 2>/dev/null | head -n 1)
    export DISPLAY XAUTHORITY
    unset WAYLAND_DISPLAY
  fi
  sleep 2
  if [[ $example == --exec ]]; then
    "${command[@]}"
  else
    "$repo/scripts/run-check.sh" --log "$work/app.log" "$repo/examples/$example" "${patterns[@]}" -- \
      cargo parallax run linux ${app[@]+-- "${app[@]}"}
  fi
  status=$?
  kill $shell
  wait $shell 2>/dev/null
  # Killed, mutter leaves its X11 lock files and sockets behind; remove the ones it made.
  for lock in /tmp/.X*-lock; do
    [[ -f $lock && $(tr -d ' \n' <"$lock") == "$shell" ]] || continue
    number=${lock#/tmp/.X}; number=${number%-lock}
    rm -f "$lock" "/tmp/.X11-unix/X$number"
  done
  exit $status
fi

display=wayland
[[ ${1:-} == --x11 ]] && { display=x11; shift; }
# Per display: the Shell's X11 option (no Xwayland at all, or mutter starts it on demand), the work directory's
# suffix, and whether the app joins the Shell's Xwayland instead of its Wayland display. Add a display: a row.
case $display in
  wayland) shell_x11=--no-x11 suffix=     xwayland=no ;;
  x11)     shell_x11=         suffix=-x11 xwayland=yes ;;
esac
[[ $# -ge 2 ]] || { echo "usage: scripts/linux-run-check.sh [--x11] <example> <pattern>… [-- <app args>…]" >&2; exit 2; }
for tool in cargo-parallax gnome-shell dbus-run-session; do
  command -v "$tool" >/dev/null || { echo "linux-run-check: $tool not found" >&2; exit 2; }
done
work=$repo/target/linux-run-check/${1#--}$suffix
mkdir -p "$work"
# A private runtime directory and settings, so the Shell never touches the user's session.
run=$(mktemp -d /tmp/linux-run-check-XXXXXX); chmod 700 "$run"
XDG_RUNTIME_DIR=$run GSETTINGS_BACKEND=keyfile XDG_CONFIG_HOME=$work/config env -u WAYLAND_DISPLAY -u DISPLAY \
  dbus-run-session -- "$0" --session "$work" "$shell_x11" "$xwayland" "$@"
status=$?
for m in "$run"/doc "$run"/gvfs; do fusermount3 -u "$m" 2>/dev/null || true; done
rm -rf "$run" 2>/dev/null
exit $status
