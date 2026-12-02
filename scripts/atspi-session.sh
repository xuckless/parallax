# Sourced, never run: the private AT-SPI session a11y-checks.sh and widgets-checks.sh run Wayland and X11 checks in
# (docs/desktop-a11y.md#running-it). The caller sets $repo.

# Runs the calling script again inside a private D-Bus session with a private runtime directory (as
# linux-run-check.sh), so the services the app starts (portals, the bus) never touch the user's session, and exits
# with its status. The script sees `--session` as its first argument there. Usage: atspi_private_session "$0" args…
atspi_private_session() {
  local script=$1 run status=0
  shift
  run=$(mktemp -d /tmp/a11y-checks-XXXXXX)
  chmod 700 "$run"
  XDG_RUNTIME_DIR=$run env -u DBUS_SESSION_BUS_ADDRESS -u AT_SPI_BUS_ADDRESS -u WAYLAND_DISPLAY -u DISPLAY \
    dbus-run-session -- "$script" --session "$@" || status=$?
  for m in "$run"/doc "$run"/gvfs; do fusermount3 -u "$m" 2>/dev/null || true; done
  rm -rf "$run" 2>/dev/null
  exit $status
}

# Starts the AT-SPI bus switched on (--a11y=1 sets org.a11y.Status.IsEnabled, so accesskit_unix activates) and its
# registry, by hand: some distributions start them through systemd, which a private session lacks. Their logs go to
# directory $1. They run as jobs of the calling shell, which stops them.
atspi_start_bus() {
  /usr/libexec/at-spi-bus-launcher --launch-immediately --a11y=1 >"$1/bus.log" 2>&1 &
  sleep 1
  /usr/libexec/at-spi2-registryd >"$1/registry.log" 2>&1 &
  sleep 1
}
