#!/usr/bin/env python3
"""Compare `idb ui describe-all` / `describe-point` output with hello's expected accessibility tree.

Used by ios-a11y-checks.sh (docs/ios-a11y-checks.md). Subcommands:
  center <dump.json> <id>                     print the centre "x y" of the element with that identifier
  check <expected.json> <dump.json> [<id>]    compare every `nodes` row (or, with <id>, the `expect` rows of that
                                              `actions` row) with the dump; exit 1 on a mismatch
  points <dump.json> <id>                     print probe points ("x y" lines) down that element's frame
  rows <expected.json> <points.jsonl> <id>    check the elements describe-point found there are <id>'s children,
                                              in order, as `nodes` gives them
"""
import json
import sys

# AccessKit role -> the element type idb reports for VoiceOver's element. iOS has no switch or status type: a switch
# reads as a toggle button (as UISwitch does), a status as a plain element, and a labelled leaf with no other trait (a
# list row) as static text (Flutter's rule, parallax-ios node.rs). Add a row per new role in expected.json.
ROLE_TYPE = {
    "Button": "Button",
    "CheckBox": "CheckBox",
    "Heading": "Heading",
    "Image": "Image",
    "List": "Group",
    "ListItem": "StaticText",
    "Slider": "Slider",
    "Status": "GenericElement",
    "Switch": "CheckBox",
    "TextInput": "TextField",
}
# Roles that are containers, not elements: VoiceOver walks into them, so idb lists their elements instead.
CONTAINERS = {"ScrollView"}


def expected_value(row):
    """What VoiceOver reads as the node's value (parallax-ios node.rs `value`)."""
    states = row.get("states", {})
    if states.get("toggled") is not None:
        return {"False": "0"}.get(states["toggled"], "1")
    if states.get("numeric_value") is not None:
        return str(states["numeric_value"])
    return row.get("value")


def by_id(dump):
    return {element.get("AXUniqueId"): element for element in dump if element.get("AXUniqueId")}


def compare(row, element):
    """Mismatches between one expected row (all its keys, or the keys an `expect` row names) and an idb element."""
    problems = []
    if "role" in row and element.get("type") != ROLE_TYPE.get(row["role"], row["role"]):
        problems.append(f"type {element.get('type')!r}, expected {ROLE_TYPE.get(row['role'])!r} ({row['role']})")
    if "name" in row and element.get("AXLabel") != row["name"]:
        problems.append(f"label {element.get('AXLabel')!r}, expected {row['name']!r}")
    if "states" in row or "value" in row:
        want = expected_value(row)
        if element.get("AXValue") != want:
            problems.append(f"value {element.get('AXValue')!r}, expected {want!r}")
    if element.get("AXFrame") in (None, "{{0, 0}, {0, 0}}"):
        problems.append("empty frame")
    return problems


def check(expected, dump, action=None):
    rows = expected["nodes"]
    if action is not None:
        rows = next(row["expect"] for row in expected["actions"] if row["id"] == action and not row["given"])
    elements = by_id(dump)
    failures = 0
    for row in rows:
        if row.get("role") in CONTAINERS or row.get("parent") == "a11y-list":
            continue  # containers are walked, not read; list rows are probed (`rows`)
        element = elements.get(row["id"])
        present = row.get("present", True)
        if element is None or not present:
            if present == (element is not None):
                print(f"ok   {row['id']}{'' if present else ' (absent)'}")
                continue
            print(f"FAIL {row['id']}: {'missing' if present else 'present, expected absent'}")
            failures += 1
            continue
        problems = compare(row, element)
        print(("FAIL " if problems else "ok   ") + row["id"] + (": " + "; ".join(problems) if problems else ""))
        failures += bool(problems)
    return failures


def frame(element):
    f = element["frame"]
    return f["x"], f["y"], f["width"], f["height"]


def main(argv):
    command = argv[1]
    if command == "center":
        x, y, w, h = frame(by_id(json.load(open(argv[2])))[argv[3]])
        print(f"{x + w / 2:.0f} {y + h / 2:.0f}")
    elif command == "check":
        expected, dump = json.load(open(argv[2])), json.load(open(argv[3]))
        sys.exit(1 if check(expected, dump, argv[4] if len(argv) > 4 else None) else 0)
    elif command == "points":
        x, y, w, h = frame(by_id(json.load(open(argv[2])))[argv[3]])
        for step in range(int(h // 20)):
            print(f"{x + w / 2:.0f} {y + 10 + step * 20:.0f}")
    elif command == "rows":
        expected = json.load(open(argv[2]))
        found = []
        for line in open(argv[3]):
            line = line.strip()
            element = json.loads(line) if line.startswith("{") else None
            if element and element.get("AXUniqueId") and element["AXUniqueId"] not in [e["AXUniqueId"] for e in found]:
                found.append(element)
        children = [row for row in expected["nodes"] if row.get("parent") == argv[4]]
        if not found:
            print(f"FAIL {argv[4]}: no rows under its frame")
            sys.exit(1)
        failures = 0
        for row, element in zip(children, found):
            problems = ([] if element["AXUniqueId"] == row["id"] else [f"id {element['AXUniqueId']!r}"]) + compare(
                row, element)
            print(("FAIL " if problems else "ok   ") + row["id"] + (": " + "; ".join(problems) if problems else ""))
            failures += bool(problems)
        sys.exit(1 if failures else 0)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv)
