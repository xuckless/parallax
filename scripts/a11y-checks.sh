#!/usr/bin/env bash
# Live accessibility checks on the desktop (docs/desktop-a11y.md): runs an example, reads its accessibility tree the
# way a screen reader does (AT-SPI on Linux, UI Automation on Windows, the AX API on macOS), compares it with an
# expected table, performs actions through the same API and compares again. Wayland and X11 run in Weston's headless
# backend (as record-traces.sh does) inside a private D-Bus session with its own AT-SPI bus, switched on
# (org.a11y.Status.IsEnabled), so nothing reaches the desktop the script runs on.
#
# Usage: scripts/a11y-checks.sh [--record] <wayland|x11|windows|macos> [check…]   (default: every row of `checks`)
#   --record writes each table from what the platform shows instead of comparing: review the diff before committing.
# Needs: wayland, x11: what record-traces.sh wayland needs (WESTON_RUN too), dbus-run-session, at-spi2-core
#        (at-spi-bus-launcher, at-spi2-registryd) and pyatspi. windows: Git Bash and Windows PowerShell, as
#        windows-touch-checks.sh. macos: swift and Accessibility access for the terminal (System Settings → Privacy &
#        Security → Accessibility), so it runs on the owner's Mac, not over ssh.
# Tables: scripts/a11y-expected/<api>/<table>.txt; a failed comparison leaves what the platform showed beside the
# log in target/a11y-checks/<platform>/.
set -euo pipefail
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

# Wayland and X11 run inside a private D-Bus session, with a private runtime directory (as linux-run-check.sh), so the
# services the app starts (portals, the bus) never touch the user's session: the script runs itself again inside one,
# marked by --session. WESTON_RUN tools that need the user's runtime directory (podman) name it themselves
# (docs/desktop-a11y.md#running-it).
session=false
[[ ${1:-} == --session ]] && { session=true; shift; }
record=false
[[ ${1:-} == --record ]] && { record=true; shift; }
platform=${1:?usage: a11y-checks.sh [--record] <wayland|x11|windows|macos> [check…]}
shift

if [[ $platform == wayland || $platform == x11 ]] && ! $session; then
  args=("$platform" "$@")
  $record && args=(--record "${args[@]}")
  run=$(mktemp -d /tmp/a11y-checks-XXXXXX)
  chmod 700 "$run"
  status=0
  XDG_RUNTIME_DIR=$run env -u DBUS_SESSION_BUS_ADDRESS -u AT_SPI_BUS_ADDRESS -u WAYLAND_DISPLAY -u DISPLAY \
    dbus-run-session -- "$0" --session "${args[@]}" || status=$?
  for m in "$run"/doc "$run"/gvfs; do fusermount3 -u "$m" 2>/dev/null || true; done
  rm -rf "$run" 2>/dev/null
  exit $status
fi

# The checks: name | example (an `example_cmd` row) | platforms (`*`: all) | steps, `;` apart. A step is
# `expect,<table>` (the tree must match the table within 10 s), `do,<node name>,<verb>` (the verbs of the platform's
# tool: click, focus, set-value=N, …) or `heard,<text>` (the app announced <text> since it started, within 10 s: a
# live region or `Window::announce`, through the platform's event, `<api>_listen`). Examples: `upstream` is upstream
# GPUI's examples/a11y.rs (a11y-upstream-example.sh builds it), `hello` is examples/hello, `native-view` examples/native-view
# (macOS: its NSView, read in place, patch 0093), `native-view-graft` the same with `--graft`, the shared grafted page
# (docs/examples-native-view.md#accessibility), whose button signs in. The counter takes only Increment / Decrement,
# so `set-value` steps it once (patch 0092). Windows skips hello-live: its UIA listener (a11y-uia.ps1) hears no
# LiveRegionChanged on CI yet (docs/a11y-checks.md#limits). To add a check, add a row and record its tables.
checks=(
  "upstream-a11y|upstream|*|expect,upstream-a11y;do,Enable feature,click;expect,upstream-a11y-switched;do,Reset counter,click;expect,upstream-a11y-reset"
  "upstream-a11y-counter|upstream|*|do,Counter: 0,click;expect,upstream-a11y-counted"
  "upstream-a11y-set-value|upstream|*|do,Counter: 0,set-value=5;expect,upstream-a11y-set"
  "upstream-a11y-focus|upstream|*|do,Reset counter,focus;expect,upstream-a11y-focus"
  "hello|hello|*|expect,hello"
  "hello-live|hello|wayland x11 macos|do,Accessibility,click;do,Add one,click;heard,Count: 1"
  "native-view-graft|native-view-graft|wayland|expect,native-view-graft;do,Sign in,click;expect,native-view-graft-signed-in"
  "native-view-stitched|native-view|macos|expect,native-view-stitched"
)
# Which accessibility API each platform reads, and so which tables it compares with. To add a platform, add a row
# and its functions below (<platform>_prepare, _start, _end, and its API's _dump and _do;
# record-traces.sh, which Wayland and X11 source, owns the names <platform>_setup, _launch and _stop). A `case`, not
# an associative array: macOS ships bash 3.2.
case $platform in
  wayland | x11) api=atspi ;;
  windows) api=uia ;;
  macos) api=ax ;;
  *) echo "a11y-checks: unknown platform $platform" >&2; exit 2 ;;
esac
tables=$repo/scripts/a11y-expected/$api
# Where cargo builds (the Mac's checkouts set CARGO_TARGET_DIR).
target=${CARGO_TARGET_DIR:-$repo/target}
out=$repo/target/a11y-checks/$platform
mkdir -p "$tables" "$out"

# --- Wayland and X11: Weston from record-traces.sh (its setup builds hello), the bus launcher with --a11y=1 (which
# sets IsEnabled) and the registry, started by hand: some distributions start them through systemd, which a private
# session lacks.
linux_setup() {
  # shellcheck source=record-traces.sh
  source "$repo/scripts/record-traces.sh" "$platform"
  "${platform}_setup"
  cargo build --quiet -p native-view
  /usr/libexec/at-spi-bus-launcher --launch-immediately --a11y=1 >"$out/bus.log" 2>&1 &
  sleep 1
  /usr/libexec/at-spi2-registryd >"$out/registry.log" 2>&1 &
  sleep 1
}
wayland_prepare() { linux_setup; }
x11_prepare() { linux_setup; }
wayland_start() { env -u DISPLAY "${weston_env[@]}" "$@" 2>"$out/app.log" & app_pid=$!; }
x11_start() {
  local display
  # Weston starts Xwayland on the first X client and names its display in its log (record-traces.sh's $work).
  display=$(grep -o 'xserver listening on display :[0-9]*' "$work/weston.log" | grep -o ':[0-9]*$' | tail -1)
  env -u WAYLAND_DISPLAY DISPLAY="${display:?Weston logged no Xwayland display}" "$@" 2>"$out/app.log" &
  app_pid=$!
}
wayland_end() { [[ -z ${app_pid:-} ]] || { kill "$app_pid" 2>/dev/null; wait "$app_pid" 2>/dev/null || true; }; }
x11_end() { wayland_end; }
atspi_dump() { python3 -I "$repo/scripts/a11y-atspi.py" dump "$app_pid" 2>>"$out/tool.log"; }
atspi_do() { python3 -I "$repo/scripts/a11y-atspi.py" do "$app_pid" "$1" "$2" 2>>"$out/tool.log"; }
# The listeners run in the background only: exec, so killing the job stops the tool itself.
atspi_listen() { exec python3 -I "$repo/scripts/a11y-atspi.py" listen "$app_pid" "$1" 2>>"$out/tool.log"; }

# --- Windows: touch-inject launches the app (its Windows pid) and raises it, so it has keyboard focus.
windows_prepare() {
  cargo build --quiet -p hello -p native-view -p touch-inject
}
windows_start() {
  local inject=$repo/target/debug/touch-inject.exe
  "$inject" park
  "$inject" launch "$(cygpath -w "$1")" "$(cygpath -w "$out/app.log")" "${@:2}" >"$out/pid"
  app_pid=$(<"$out/pid")
  MSYS2_ARG_CONV_EXCL='*' "$inject" "$app_pid" raise
}
windows_end() { [[ -z ${app_pid:-} ]] || taskkill //F //PID "$app_pid" >/dev/null 2>&1 || true; }
uia() { powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$repo/scripts/a11y-uia.ps1")" "$@" | tr -d '\r'; }
uia_dump() { uia dump "$app_pid"; }
uia_do() { uia do "$app_pid" "$1" "$2"; }
uia_listen() {
  # -MTA: UIA calls event handlers only in a thread that pumps messages or a multithreaded apartment.
  exec powershell.exe -MTA -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$repo/scripts/a11y-uia.ps1")" \
    listen "$app_pid" "$1" 2>>"$out/tool.log"
}

# --- macOS: the app straight from cargo; the AX API through scripts/a11y-ax.swift, compiled once.
macos_prepare() {
  cargo build --quiet -p hello -p native-view
  swiftc -O -o "$target/a11y-ax" "$repo/scripts/a11y-ax.swift"
}
macos_start() { "$@" 2>"$out/app.log" & app_pid=$!; }
macos_end() { wayland_end; }
ax_dump() { "$target/a11y-ax" dump "$app_pid"; }
ax_do() { "$target/a11y-ax" do "$app_pid" "$1" "$2"; }
ax_listen() { exec "$target/a11y-ax" listen "$app_pid" "$1" 2>>"$out/tool.log"; }

# A cargo-built example's binary (Windows adds .exe).
exe() { local exe=$target/debug/$1; [[ -f $exe ]] || exe=$exe.exe; echo "$exe"; }
# The command line of each example, into `cmd`. To add an example, add a row.
example_cmd() {
  case $1 in
    upstream) cmd=("$upstream_bin") ;;
    hello) cmd=("$(exe hello)") ;;
    native-view) cmd=("$(exe native-view)") ;;
    native-view-graft) cmd=("$(exe native-view)" --graft) ;;
  esac
}

# The tree without bounds (everything from " @ "), which fonts move between machines.
shown() { "${api}_dump" | sed 's/ @ .*//'; }

failures=0
expect() {
  local table=$tables/$1.txt actual=$out/$check-$1.txt tries
  if $record; then
    # Two equal dumps a second apart, after the first frame with accessibility on: the tree has settled.
    sleep 3
    shown >"$actual" || true
    for tries in {1..10}; do
      sleep 1
      shown >"$actual.next" || true
      cmp -s "$actual" "$actual.next" && break
      mv "$actual.next" "$actual"
    done
    mv "$actual" "$table" && rm -f "$actual.next"
    # The table in the log too, where only a CI runner can record it (Windows).
    echo "recorded $table:"
    cat "$table"
    return
  fi
  for tries in {1..20}; do
    shown >"$actual" 2>/dev/null || true
    cmp -s "$table" "$actual" && { rm -f "$actual"; echo "pass [$check]: $1"; return; }
    sleep 0.5
  done
  echo "FAIL [$check]: $1 (diff expected → shown):"
  diff "$table" "$actual" || true
  failures=$((failures + 1))
}

# Waits up to 10 s for an announcement of exactly <text> in the check's event log (the listener's lines end in
# `"<text>"`). Recording has no table for it: it only reports what was heard.
heard() {
  local events=$out/$check-events.txt tries
  for tries in {1..20}; do
    grep -qF "\"$1\"" "$events" 2>/dev/null && { echo "pass [$check]: heard \"$1\""; return; }
    sleep 0.5
  done
  echo "FAIL [$check]: never heard \"$1\"; heard:"
  cat "$events" 2>/dev/null || true
  $record || failures=$((failures + 1))
}

"${platform}_prepare"
upstream_bin=$("$repo/scripts/a11y-upstream-example.sh")
# Stops the app, then Weston, the bus and the registry where they run (the jobs of this shell), and keeps the
# script's own exit status (Git Bash let the cleanup's replace it).
cleanup() {
  local status=$? running
  "${platform}_end"
  running=$(jobs -p)
  [[ -z $running ]] || kill $running 2>/dev/null || true
  [[ -z ${weston_runtime:-} ]] || rm -rf "$weston_runtime"
  exit $status
}
trap cleanup EXIT
wanted=("$@")
for row in "${checks[@]}"; do
  IFS='|' read -r check example platforms steps <<<"$row"
  ((${#wanted[@]} == 0)) || [[ " ${wanted[*]} " == *" $check "* ]] || continue
  [[ $platforms == "*" || " $platforms " == *" $platform "* ]] || continue
  example_cmd "$example"
  "${platform}_start" "${cmd[@]}"
  sleep 3
  # The app's announcements, heard from the start for as long as a check may take.
  "${api}_listen" 120 >"$out/$check-events.txt" &
  listener=$!
  sleep 1
  IFS=';' read -ra list <<<"$steps"
  for step in "${list[@]}"; do
    IFS=',' read -r verb a b <<<"$step"
    case $verb in
      expect) expect "$a" ;;
      do) "${api}_do" "$a" "$b" || { echo "FAIL [$check]: do $a $b"; failures=$((failures + 1)); } ;;
      heard) heard "$a" ;;
    esac
  done
  kill "$listener" 2>/dev/null || true
  wait "$listener" 2>/dev/null || true
  "${platform}_end"
  app_pid=
done
((failures == 0)) || { echo "a11y-checks: $failures failed; logs in $out" >&2; exit 1; }
echo "a11y-checks: all passed on $platform"
