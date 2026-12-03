#!/usr/bin/env python3
"""Which CI tiers a change runs (docs/ci-tiers.md): the changed paths on stdin, one per line; prints GitHub step
outputs (`core=true`, `essentials=…`, `docs=…`, `plugins=<JSON list of plugin rows>`, `devices=…`).

Usage: git diff --name-only BASE HEAD | scripts/ci-tiers.py --event EVENT --ref REF
       scripts/ci-tiers.py --all --event EVENT --ref REF    every tier (no usable base to diff against)
       scripts/ci-tiers.py --test                           run the rows of TESTS below
"""

import argparse
import fnmatch
import json
import sys

# Plugin crates in this repository: name → directory. A plugin's own job runs when its directory changes, and every
# plugin's when core or essentials change. To add a plugin, add one row; its directory holds a Cargo package
# (a workspace member) and may hold `ci.sh` for its native checks (docs/ci-tiers.md#plugins).
PLUGINS = {
    # "native-ui": "plugins/native-ui",
}

# Path → tier, first match wins (fnmatch globs, `*` crosses `/`). Pristine third-party copies come before the docs
# rows: their Markdown changes only at a sync. Anything no row names is core, so an unknown path runs everything.
# To move a path between tiers, add or move a row here and in docs/ci-tiers.md.
PATHS = [
    ("upstream/*", "core"),
    ("third_party/accesskit/*", "core"),
    *[(f"{path}/*", f"plugin:{name}") for name, path in PLUGINS.items()],
    ("docs/*", "docs"),
    ("*.md", "docs"),
    ("scripts/ci-docs-check.py", "docs"),
    ("api/*", "essentials"),
    ("crates/motion/*", "essentials"),
    ("crates/widgets/*", "essentials"),
    ("examples/motion/*", "essentials"),
    ("examples/widgets/*", "essentials"),
    ("scripts/widgets-*", "essentials"),
    ("scripts/motion-idle-check*", "essentials"),
    ("scripts/web-back-check.mjs", "essentials"),
    ("scripts/semver-check.sh", "essentials"),
    ("scripts/api-snapshot.sh", "essentials"),
    ("*", "core"),
]

# Tier → the tiers it runs: what depends on it is tested with it. `plugins` stands for every plugin's row.
CASCADE = {
    "core": {"core", "essentials", "plugins", "devices"},
    "essentials": {"essentials", "plugins", "devices"},
    "docs": {"docs"},
}

# Refs and events that always run every tier: where merges and releases are decided.
FULL_REFS = ["refs/heads/main", "refs/heads/release/*", "refs/tags/*"]
FULL_EVENTS = {"workflow_dispatch"}
# The device, desktop and Gate 5 jobs (emulators, compositors, clean builds) skip plain branch pushes; they run on
# pull requests and on the full refs above (`gh workflow run ci.yml --ref <branch>` starts them on a branch).
DEVICE_EVENTS = {"pull_request", "workflow_dispatch"}


def tier_of(path):
    return next(tier for pattern, tier in PATHS if fnmatch.fnmatchcase(path, pattern))


def tiers(paths, event, ref, everything=False):
    full_ref = event in FULL_EVENTS or any(fnmatch.fnmatchcase(ref, r) for r in FULL_REFS)
    full = everything or full_ref or not paths
    hit = {"core"} if full else {tier_of(p) for p in paths}
    run = set()
    for tier in hit:
        run |= CASCADE.get(tier, {tier})
    plugins = sorted(PLUGINS) if "plugins" in run else sorted(t[len("plugin:"):] for t in run if t.startswith("plugin:"))
    return {
        "core": "core" in run,
        "essentials": "essentials" in run,
        "docs": "docs" in run or full,
        "plugins": [{"name": name, "path": PLUGINS[name]} for name in plugins],
        # Devices run with their tier only off plain branch pushes.
        "devices": "devices" in run and (full_ref or event in DEVICE_EVENTS),
    }


def outputs(result):
    return "\n".join(f"{k}={json.dumps(v) if k == 'plugins' else str(v).lower()}" for k, v in result.items())


PR = ("pull_request", "refs/pull/1/merge")
PUSH = ("push", "refs/heads/wave-20-ci")
# (name, paths, (event, ref), expected tiers). One row per path class and per full ref.
TESTS = [
    ("docs only", ["docs/ci.md", "ROADMAP.md"], PR, dict(core=False, essentials=False, docs=True, devices=False)),
    ("crate readme is docs", ["crates/widgets/README.md"], PR, dict(core=False, essentials=False, docs=True, devices=False)),
    ("upstream markdown is core", ["upstream/gpui-pre-zlog/README.md"], PR, dict(core=True, essentials=True, docs=False, devices=True)),
    ("accesskit copy is core", ["third_party/accesskit/upstream/accesskit_unix/CHANGELOG.md"], PR, dict(core=True, essentials=True, docs=False, devices=True)),
    ("flutter ledger is docs", ["third_party/flutter/PORTED.md"], PR, dict(core=False, essentials=False, docs=True, devices=False)),
    ("widgets crate", ["crates/widgets/src/list.rs"], PR, dict(core=False, essentials=True, docs=False, devices=True)),
    ("motion example", ["examples/motion/src/main.rs"], PR, dict(core=False, essentials=True, docs=False, devices=True)),
    ("api snapshot", ["api/parallax.txt"], PR, dict(core=False, essentials=True, docs=False, devices=True)),
    ("widget check script", ["scripts/widgets-checks.py"], PR, dict(core=False, essentials=True, docs=False, devices=True)),
    ("essentials push skips devices", ["crates/motion/src/lib.rs"], PUSH, dict(core=False, essentials=True, docs=False, devices=False)),
    ("patch is core", ["patches/0001-x.patch"], PR, dict(core=True, essentials=True, docs=False, devices=True)),
    ("facade is core", ["crates/parallax/src/lib.rs"], PR, dict(core=True, essentials=True, docs=False, devices=True)),
    ("hello is core", ["examples/hello/src/main.rs"], PR, dict(core=True, essentials=True, docs=False, devices=True)),
    ("workflow is core", [".github/workflows/ci.yml"], PR, dict(core=True, essentials=True, docs=False, devices=True)),
    ("lock file is core", ["Cargo.lock"], PR, dict(core=True, essentials=True, docs=False, devices=True)),
    ("core push skips devices", ["patches/0001-x.patch"], PUSH, dict(core=True, essentials=True, docs=False, devices=False)),
    ("docs and essentials", ["docs/ci.md", "crates/widgets/src/a.rs"], PUSH, dict(core=False, essentials=True, docs=True, devices=False)),
    ("main runs all", ["docs/ci.md"], ("push", "refs/heads/main"), dict(core=True, essentials=True, docs=True, devices=True)),
    ("release branch runs all", ["docs/ci.md"], ("push", "refs/heads/release/0.4"), dict(core=True, essentials=True, docs=True, devices=True)),
    ("tag runs all", [], ("push", "refs/tags/v0.4.0"), dict(core=True, essentials=True, docs=True, devices=True)),
    ("manual run runs all", ["docs/ci.md"], ("workflow_dispatch", "refs/heads/x"), dict(core=True, essentials=True, docs=True, devices=True)),
    ("no diff runs all", [], PUSH, dict(core=True, essentials=True, docs=True, devices=False)),
]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--event")
    parser.add_argument("--ref")
    parser.add_argument("--all", action="store_true")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        failed = 0
        for name, paths, (event, ref), want in TESTS:
            got = tiers(paths, event, ref)
            got = {k: got[k] for k in want}
            if got != want:
                failed += 1
                print(f"FAIL {name}: got {got}, want {want}")
        print(f"{len(TESTS) - failed}/{len(TESTS)} rows pass")
        return 1 if failed else 0
    paths = [] if args.all else [line.strip() for line in sys.stdin if line.strip()]
    print(outputs(tiers(paths, args.event, args.ref, everything=args.all)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
