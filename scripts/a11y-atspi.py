#!/usr/bin/env python3
"""The AT-SPI side of scripts/a11y-checks.sh on Linux (docs/desktop-a11y.md): what Orca reads from an app, through
pyatspi, the library Orca itself uses.

Usage (inside the check's private D-Bus session):
  a11y-atspi.py dump <pid>              print the app's tree, one node a line (format below)
  a11y-atspi.py do <pid> <name> <verb>  perform <verb> (a VERBS row) on the first node named <name> (or whose
                                        accessible id is <name>)
  a11y-atspi.py nodes <pid>             print the app's nodes as one JSON list, for widgets-checks.py: per node its
                                        accessible id, role, name, text or value, checked, focused and bounds
                                        (window coordinates)
  a11y-atspi.py listen <pid> <seconds>  print the app's announcements for <seconds>, one a line (format below)

Dump line: two spaces of indent per depth, then `role "name" [states] {actions} value=… @ x,y wxh`, with only the
parts a node has. Bounds come last, after ` @ `, in window coordinates: a11y-checks.sh compares the text before it
(fonts move bounds between machines) and the dump marks a node whose bounds are empty or leave its window with
`BAD-BOUNDS` before the ` @ `, so a wrong rectangle still fails the comparison.

Event line: `announcement <politeness> "text"`: AT-SPI's `object:announcement`, which Orca speaks, raised by
accesskit_unix for a live region whose text changed and for `Window::announce` (patch 0074).
"""
import sys

import pyatspi
# The states a dump shows, in this order: the ones a screen reader speaks or acts on. To show another, add a row.
STATES = [
    (pyatspi.STATE_FOCUSABLE, "focusable"),
    (pyatspi.STATE_FOCUSED, "focused"),
    (pyatspi.STATE_CHECKABLE, "checkable"),
    (pyatspi.STATE_CHECKED, "checked"),
    (pyatspi.STATE_INDETERMINATE, "mixed"),
    (pyatspi.STATE_PRESSED, "pressed"),
    (pyatspi.STATE_SELECTABLE, "selectable"),
    (pyatspi.STATE_SELECTED, "selected"),
    (pyatspi.STATE_EXPANDABLE, "expandable"),
    (pyatspi.STATE_EXPANDED, "expanded"),
    (pyatspi.STATE_EDITABLE, "editable"),
    (pyatspi.STATE_READ_ONLY, "read-only"),
    (pyatspi.STATE_REQUIRED, "required"),
    (pyatspi.STATE_MODAL, "modal"),
]

# The object attributes a dump shows, in this order: the ones Orca speaks (heading level, "3 of 5"). To show another,
# add a row.
ATTRIBUTES = ["level", "posinset", "setsize", "placeholder-text"]


def states(node):
    have = node.getState()
    names = [name for state, name in STATES if have.contains(state)]
    if not have.contains(pyatspi.STATE_ENABLED):
        names.append("disabled")
    return names


def actions(node):
    try:
        action = node.queryAction()
    except NotImplementedError:
        return []
    return [action.getName(i) for i in range(action.nActions)]


# The roles whose text a dump shows (Text interface): the editable ones, where a password must read masked, and an
# editable combo box (AccessKit gives it the Text interface; a select's combo box has none, so its value comes from
# "valuetext"). To show another, add a row.
TEXT_ROLES = ["password text", "entry", "combo box"]


def text(node):
    if node.getRoleName() not in TEXT_ROLES:
        return None
    try:
        t = node.queryText()
    except NotImplementedError:
        return None
    return t.getText(0, t.characterCount)


def value(node):
    try:
        v = node.queryValue()
    except NotImplementedError:
        return None
    return f"{v.currentValue:g} [{v.minimumValue:g}..{v.maximumValue:g}]"


def extents(node):
    try:
        return node.queryComponent().getExtents(pyatspi.WINDOW_COORDS)
    except NotImplementedError:
        return None


def attrs(node):
    return dict(a.split(":", 1) for a in node.getAttributes() if ":" in a)


def line(node, window):
    parts = [node.getRoleName()]
    if node.name:
        parts.append(f'"{node.name}"')
    if node.description:
        parts.append(f'desc="{node.description}"')
    have = attrs(node)
    parts += [f"{name}={have[name]}" for name in ATTRIBUTES if name in have]
    if s := states(node):
        parts.append("[" + " ".join(s) + "]")
    if a := actions(node):
        parts.append("{" + " ".join(a) + "}")
    if (t := text(node)) is not None:
        parts.append(f'text="{t}"')
    if (v := value(node)) is not None:
        parts.append(f"value={v}")
    box = extents(node)
    if box is not None:
        # A frame without extents is flagged itself; its nodes are then checked for size only.
        inside = window is None or window.width <= 0 or (
            box.x >= window.x and box.y >= window.y
            and box.x + box.width <= window.x + window.width and box.y + box.height <= window.y + window.height)
        if box.width <= 0 or box.height <= 0 or not inside:
            parts.append("BAD-BOUNDS")
        parts.append(f"@ {box.x},{box.y} {box.width}x{box.height}")
    return " ".join(parts)


def walk(node, depth, window, out):
    out.append("  " * depth + line(node, window))
    for child in node:
        if child is not None:
            walk(child, depth + 1, window, out)


def app_of(pid):
    for app in pyatspi.Registry.getDesktop(0):
        if app is not None and app.get_process_id() == pid:
            return app
    sys.exit(f"a11y-atspi: no AT-SPI application with pid {pid}")


def dump(pid):
    out = []
    for frame in app_of(pid):
        walk(frame, 0, extents(frame), out)
    print("\n".join(out))


def accessible_id(node):
    try:
        return node.get_accessible_id() or None
    except AttributeError:
        return None


# Role names older libatspi gives a role that newer ones renamed → the newer name, so nodes() reads the same on
# every distribution (Ubuntu 24.04's at-spi2-core 2.52 says "push button"; CI's newer one "button"). To extend: a row.
RENAMED_ROLES = {"push button": "button"}


def nodes(pid):
    import json

    out = []

    def visit(node):
        have = node.getState()
        box = extents(node)
        t = text(node)
        # Text inputs read through the Text interface; non-text controls (combo box, spin button, slider) through the
        # AT-SPI "valuetext" object attribute (AccessKit patch 0022), as Orca does.
        val = t if t is not None else attrs(node).get("valuetext")
        out.append({
            "id": accessible_id(node),
            "role": RENAMED_ROLES.get(node.getRoleName(), node.getRoleName()),
            "name": node.name,
            "value": val,
            "toggled": have.contains(pyatspi.STATE_CHECKED) if have.contains(pyatspi.STATE_CHECKABLE) else None,
            "focused": have.contains(pyatspi.STATE_FOCUSED),
            "bounds": [box.x, box.y, box.width, box.height] if box is not None else None,
        })
        for child in node:
            if child is not None:
                visit(child)

    for frame in app_of(pid):
        visit(frame)
    print(json.dumps(out))


def find(node, name):
    if node.name == name or accessible_id(node) == name:
        return node
    for child in node:
        if child is not None and (hit := find(child, name)):
            return hit
    return None


def click(node):
    action = node.queryAction()
    names = [action.getName(i) for i in range(action.nActions)]
    return "click" in names and action.doAction(names.index("click"))


# The verbs `do` performs, each through the AT-SPI interface a screen reader uses for it. `set-value=N` sets the
# Value interface (Orca's slider keys), `set-text=T` a field's EditableText. To add a verb, add a row.
VERBS = {
    "click": click,
    "focus": lambda node: node.queryComponent().grabFocus(),
    "scroll-into-view": lambda node: node.queryComponent().scrollTo(pyatspi.SCROLL_ANYWHERE),
}


def do(pid, name, verb):
    node = find(app_of(pid), name)
    if node is None:
        sys.exit(f'a11y-atspi: no node named "{name}"')
    if verb.startswith("set-value="):
        node.queryValue().currentValue = float(verb.split("=", 1)[1])
        return
    if verb.startswith("set-text="):
        node.queryEditableText().setTextContents(verb.split("=", 1)[1])
        return
    if verb.startswith("action="):
        # A custom action (patch 0120) is an Action-interface action named by its label.
        action, label = node.queryAction(), verb.split("=", 1)[1]
        names = [action.getName(i) for i in range(action.nActions)]
        if label not in names or not action.doAction(names.index(label)):
            sys.exit(f'a11y-atspi: "{name}" has no action "{label}" (has {names})')
        return
    if verb not in VERBS:
        sys.exit(f"a11y-atspi: unknown verb {verb}; one of {', '.join(VERBS)}, set-value=N, set-text=T or action=LABEL")
    if not VERBS[verb](node):
        sys.exit(f'a11y-atspi: "{name}" refused {verb}')


# AT-SPI's politeness numbers (an announcement's detail1), as event lines name them.
POLITENESS = {0: "none", 1: "polite", 2: "assertive"}


def listen(pid, seconds):
    from gi.repository import GLib

    def heard(event):
        app = event.source.get_application() if event.source else None
        if app is not None and app.get_process_id() == pid:
            politeness = POLITENESS.get(event.detail1, event.detail1)
            print(f'announcement {politeness} "{event.any_data}"', flush=True)

    pyatspi.Registry.registerEventListener(heard, "object:announcement")
    GLib.timeout_add_seconds(seconds, lambda: pyatspi.Registry.stop() or False)
    pyatspi.Registry.start()


COMMANDS = {
    "dump": (1, lambda pid: dump(int(pid))),
    "nodes": (1, lambda pid: nodes(int(pid))),
    "listen": (2, lambda pid, seconds: listen(int(pid), int(seconds))),
    "do": (3, lambda pid, name, verb: do(int(pid), name, verb)),
}

if __name__ == "__main__":
    if len(sys.argv) < 2 or sys.argv[1] not in COMMANDS or len(sys.argv) - 2 != COMMANDS[sys.argv[1]][0]:
        sys.exit(__doc__)
    COMMANDS[sys.argv[1]][1](*sys.argv[2:])
