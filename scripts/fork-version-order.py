#!/usr/bin/env python3
"""Check the parallax-gpui* version scheme sorts the way docs/gpui-fork-versions.md says (SemVer 2.0.0 §11, which
cargo and crates.io follow), and that each VERSION given is valid SemVer.

Usage: scripts/fork-version-order.py [VERSION...]    e.g. scripts/fork-version-order.py "$(scripts/fork-version.sh)"
CI's patch-tests job runs it on the computed fork version. Exits non-zero on the first failure.
"""

import re
import sys

# Example fork versions, lowest first: each must sort strictly below the next. Keep it in step with the order table
# in docs/gpui-fork-versions.md; to add a version form (fork-version.sh's fork_forms), add its rows where it belongs.
ORDER = [
    "0.3.0-parallax.1",  # fork of the GPUI 0.3.0 release, revision 1
    "0.3.0-parallax.12",  # same base, later revision (numeric, not 12 < 2)
    "0.3.1-parallax.0.gpui.20261209.1.g322df1c",  # snapshot of GPUI main after 0.3.0, revision 1
    "0.3.1-parallax.0.gpui.20261209.2.g322df1c",  # same snapshot, revision 2
    "0.3.1-parallax.0.gpui.20261223.1.g0a1b2c3",  # later snapshot: the date wins over the revision and the rev
    "0.3.1-parallax.1",  # the GPUI 0.3.1 release's fork: above every snapshot on its base (0 < 1)
    "0.3.1-parallax.2",
    "0.3.2-parallax.0.gpui.20270106.1.gfedcba9",  # snapshot after 0.3.1
    "0.3.2",  # a release sorts above its pre-releases (Parallax never publishes one)
]

# SemVer 2.0.0 §2, §9, §10: numeric identifiers without leading zeros, non-empty dot-separated pre-release
# identifiers, build metadata after `+` (ignored for precedence).
NUMBER = r"(0|[1-9][0-9]*)"
IDENT = r"(0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*)"
SEMVER = re.compile(rf"^{NUMBER}\.{NUMBER}\.{NUMBER}(?:-({IDENT}(?:\.{IDENT})*))?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$")


def parse(version):
    m = SEMVER.match(version)
    if not m:
        sys.exit(f"fork-version-order: '{version}' is not valid SemVer 2.0.0")
    return (int(m.group(1)), int(m.group(2)), int(m.group(3))), (m.group(4).split(".") if m.group(4) else None)


def identifier_key(ident):
    # §11.4.1-3: numeric identifiers compare numerically and sort below alphanumeric ones, which compare in ASCII.
    return (0, int(ident), "") if ident.isdigit() else (1, 0, ident)


def less(a, b):
    (core_a, pre_a), (core_b, pre_b) = parse(a), parse(b)
    if core_a != core_b:
        return core_a < core_b  # §11.2
    if pre_a is None or pre_b is None:
        return pre_a is not None and pre_b is None  # §11.3: a pre-release sorts below its release
    for x, y in zip(pre_a, pre_b):
        if x != y:
            return identifier_key(x) < identifier_key(y)
    return len(pre_a) < len(pre_b)  # §11.4.4: a shorter prefix sorts first


for low, high in zip(ORDER, ORDER[1:]):
    if not less(low, high) or less(high, low):
        sys.exit(f"fork-version-order: expected {low} < {high}")
for version in sys.argv[1:]:
    parse(version)
print(f"fork-version-order: {len(ORDER)} versions in order; valid: {' '.join(sys.argv[1:]) or '(none given)'}")
