#!/usr/bin/env python3
"""A stand-in desktop portal for parallax-native-ui's Linux checks (docs/native-ui-checks.md): owns
org.freedesktop.portal.Desktop on the session bus and answers FileChooser.OpenFile / SaveFile and Email.ComposeEmail
as xdg-desktop-portal would, so a check sees the request GPUI sent (title, options, filters) and decides its answer.
It also serves Settings (Read, ReadOne, ReadAll, SettingChanged) with org.freedesktop.appearance's color-scheme,
accent-color and contrast, which a check changes live (parallax-platform's system colours, docs/system-colors.md).
Written for Parallax: xdg-desktop-portal's own test backend is LGPL (reference only, AGENTS.md porting rule 11).

Usage: portal-mock.py <dir>    runs until killed, in the session bus of DBUS_SESSION_BUS_ADDRESS
  <dir>/requests.jsonl   one JSON line per request: {"method", "title", "options"} (filters as [name, [patterns]])
  <dir>/answer           a check writes `accept` or `dismiss`; the newest waiting request is answered and the file
                         removed (older waiting requests are dropped). accept answers <dir>/picked.txt (OpenFile) or <dir>/saved.txt (SaveFile).
  <dir>/setting          a check writes {"namespace", "key", "signature", "value"} (JSON); the setting is stored, the
                         file removed and SettingChanged emitted, as the portal does when the desktop's setting moves.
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
  <interface name="org.freedesktop.portal.Settings">
    <method name="Read"><arg type="s" direction="in"/><arg type="s" direction="in"/>
      <arg type="v" direction="out"/></method>
    <method name="ReadOne"><arg type="s" direction="in"/><arg type="s" direction="in"/>
      <arg type="v" direction="out"/></method>
    <method name="ReadAll"><arg type="as" direction="in"/><arg type="a{sa{sv}}" direction="out"/></method>
    <signal name="SettingChanged"><arg type="s"/><arg type="s"/><arg type="v"/></signal>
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
SETTINGS = "org.freedesktop.portal.Settings"
SETTINGS_VERSION = 2
# The settings served at start, as GNOME's defaults: (namespace, key) → (signature, value). To serve another key: a row.
DEFAULT_SETTINGS = {
    ("org.freedesktop.appearance", "color-scheme"): ("u", 0),
    ("org.freedesktop.appearance", "accent-color"): ("(ddd)", (0.208, 0.518, 0.894)),
    ("org.freedesktop.appearance", "contrast"): ("u", 0),
}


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
        self.settings = {k: GLib.Variant(*v) for k, v in DEFAULT_SETTINGS.items()}
        self.connection = None
        for name in ("picked.txt",):
            with open(os.path.join(folder, name), "w") as f:
                f.write("picked by the portal mock\n")

    def call(self, connection, sender, _path, interface, method, parameters, invocation):
        if interface == SETTINGS:
            return self.setting(method, parameters.unpack(), invocation)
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

    def setting(self, method, args, invocation):
        """Settings.Read / ReadOne (one value; Read's is wrapped once more, as the deprecated method's is) and
        ReadAll (every served key in the namespaces asked, all when none is)."""
        if method == "ReadAll":
            namespaces = args[0]
            found = {}
            for (namespace, key), value in self.settings.items():
                if not namespaces or namespace in namespaces:
                    found.setdefault(namespace, {})[key] = value
            return invocation.return_value(GLib.Variant("(a{sa{sv}})", (found,)))
        value = self.settings.get(tuple(args))
        if value is None:
            return invocation.return_dbus_error("org.freedesktop.portal.Error.NotFound", "Requested setting not found")
        if method == "Read":
            value = GLib.Variant("v", value)
        invocation.return_value(GLib.Variant("(v)", (value,)))

    def property(self, _connection, _sender, _path, interface, _name):
        return GLib.Variant("u", SETTINGS_VERSION if interface == SETTINGS else VERSION)

    def poll(self):
        self.poll_setting()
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

    def poll_setting(self):
        path = os.path.join(self.folder, "setting")
        if not (self.connection and os.path.exists(path)):
            return
        with open(path) as f:
            change = json.load(f)
        os.remove(path)
        value = change["value"]
        value = GLib.Variant(change["signature"], tuple(value) if isinstance(value, list) else value)
        self.settings[(change["namespace"], change["key"])] = value
        self.connection.emit_signal(None, PATH, SETTINGS, "SettingChanged",
                                    GLib.Variant("(ssv)", (change["namespace"], change["key"], value)))


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    mock = Mock(sys.argv[1])
    info = Gio.DBusNodeInfo.new_for_xml(XML)

    def acquired(connection, _name):
        mock.connection = connection
        for interface in info.interfaces:
            connection.register_object(PATH, interface, mock.call, mock.property, None)

    Gio.bus_own_name(Gio.BusType.SESSION, "org.freedesktop.portal.Desktop", Gio.BusNameOwnerFlags.NONE,
                     acquired, lambda *_: print("portal-mock: ready", flush=True),
                     lambda *_: sys.exit("portal-mock: the name is taken (a real portal runs on this bus)"))
    GLib.timeout_add(100, mock.poll)
    GLib.MainLoop().run()


if __name__ == "__main__":
    main()
