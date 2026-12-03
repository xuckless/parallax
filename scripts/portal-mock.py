#!/usr/bin/env python3
"""A stand-in desktop portal for parallax-native-ui's Linux checks (docs/native-ui-checks.md): owns
org.freedesktop.portal.Desktop on the session bus and answers FileChooser.OpenFile / SaveFile and Email.ComposeEmail
as xdg-desktop-portal would, so a check sees the request GPUI sent (title, options, filters) and decides its answer.
Written for Parallax: xdg-desktop-portal's own test backend is LGPL (reference only, AGENTS.md porting rule 11).

Usage: portal-mock.py <dir>    runs until killed, in the session bus of DBUS_SESSION_BUS_ADDRESS
  <dir>/requests.jsonl   one JSON line per request: {"method", "title", "options"} (filters as [name, [patterns]])
  <dir>/answer           a check writes `accept` or `dismiss`; the newest waiting request is answered and the file
                         removed (older waiting requests are dropped). accept answers <dir>/picked.txt (OpenFile) or <dir>/saved.txt (SaveFile).
Never run on the owner's desktop session: widgets-checks.sh starts it inside its private bus.
"""
import json
import os
import sys

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

PATH = "/org/freedesktop/portal/desktop"
# The portal interfaces answered, as xdg-desktop-portal's introspection data has them. To answer another: its
# <interface> here and a METHODS row.
XML = """<node>
  <interface name="org.freedesktop.portal.FileChooser">
    <method name="OpenFile"><arg type="s" direction="in"/><arg type="s" direction="in"/>
      <arg type="a{sv}" direction="in"/><arg type="o" direction="out"/></method>
    <method name="SaveFile"><arg type="s" direction="in"/><arg type="s" direction="in"/>
      <arg type="a{sv}" direction="in"/><arg type="o" direction="out"/></method>
    <property name="version" type="u" access="read"/>
  </interface>
  <interface name="org.freedesktop.portal.Email">
    <method name="ComposeEmail"><arg type="s" direction="in"/><arg type="a{sv}" direction="in"/>
      <arg type="o" direction="out"/></method>
    <property name="version" type="u" access="read"/>
  </interface>
</node>"""
# Method → (where its title argument is, or None; the file an accepted request answers, or None).
METHODS = {
    "OpenFile": (1, "picked.txt"),
    "SaveFile": (1, "saved.txt"),
    "ComposeEmail": (None, None),
}
VERSION = 4


def plain(value):
    """A GLib variant's value as JSON: filters become [name, [patterns]] lists, file descriptors their index."""
    if isinstance(value, GLib.Variant):
        value = value.unpack()
    if isinstance(value, (list, tuple)):
        return [plain(v) for v in value]
    if isinstance(value, dict):
        return {k: plain(v) for k, v in value.items()}
    if isinstance(value, bytes):
        return value.rstrip(b"\0").decode(errors="replace")
    return value


class Mock:
    def __init__(self, folder):
        self.folder, self.waiting = folder, []
        for name in ("picked.txt",):
            with open(os.path.join(folder, name), "w") as f:
                f.write("picked by the portal mock\n")

    def call(self, connection, sender, _path, _interface, method, parameters, invocation):
        title_at, answer_file = METHODS[method]
        args = parameters.unpack()
        options = args[-1]
        token = options.get("handle_token", "t")
        # The handle xdg-desktop-portal returns: the sender's unique name without ':' and with '.' as '_'.
        handle = f"{PATH}/request/{sender[1:].replace('.', '_')}/{token}"
        request = {"method": method, "title": args[title_at] if title_at is not None else None,
                   "options": {k: plain(v) for k, v in options.items()}}
        with open(os.path.join(self.folder, "requests.jsonl"), "a") as log:
            log.write(json.dumps(request) + "\n")
        self.waiting.append((connection, sender, handle, answer_file))
        invocation.return_value(GLib.Variant("(o)", (handle,)))

    def property(self, *_):
        return GLib.Variant("u", VERSION)

    def poll(self):
        answer = os.path.join(self.folder, "answer")
        if self.waiting and os.path.exists(answer):
            with open(answer) as f:
                verdict = f.read().strip()
            os.remove(answer)
            # The newest request: an older one belongs to a check that already failed.
            connection, sender, handle, answer_file = self.waiting.pop()
            self.waiting.clear()
            results = {}
            if verdict == "accept" and answer_file:
                uri = "file://" + os.path.join(self.folder, answer_file)
                results["uris"] = GLib.Variant("as", [uri])
            code = 0 if verdict == "accept" else 1
            connection.emit_signal(sender, handle, "org.freedesktop.portal.Request", "Response",
                                   GLib.Variant("(ua{sv})", (code, results)))
        return True


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    mock = Mock(sys.argv[1])
    info = Gio.DBusNodeInfo.new_for_xml(XML)

    def acquired(connection, _name):
        for interface in info.interfaces:
            connection.register_object(PATH, interface, mock.call, mock.property, None)

    Gio.bus_own_name(Gio.BusType.SESSION, "org.freedesktop.portal.Desktop", Gio.BusNameOwnerFlags.NONE,
                     acquired, lambda *_: print("portal-mock: ready", flush=True),
                     lambda *_: sys.exit("portal-mock: the name is taken (a real portal runs on this bus)"))
    GLib.timeout_add(100, mock.poll)
    GLib.MainLoop().run()


if __name__ == "__main__":
    main()
