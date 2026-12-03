#!/usr/bin/env python3
"""Gate 10's screenshot checks on one target (docs/presets-checks.md): examples/widgets' Gallery shot by the rows of
examples/widgets/a11y/gallery.json, each widget cropped by its accessibility bounds and measured with shot-diff
(pixelmatch, CIEDE2000, SSIM). presets-checks.sh sets the target up through widgets-checks.sh and runs this with the
same backends (widgets-checks.py's `BACKENDS`, its `shot` step).

Usage: presets-checks.py [--runs N] [--ref <refapp>] [--look <name>] [--appearance <light|dark>] <backend>
  --runs: shoot each app N times (default 1); runs 2… are compared with run 1 per crop: the noise floor.
  --ref: also shoot that reference app (a REFAPPS row) and compare its crops with ours: parity.
Output: $WIDGETS_OUT/presets/<app>-<appearance>-<run>-<shot>.png (never committed: a reference app's are OS
renders), report-<appearance>.json with every number, a summary table on stdout. Exits 1 when a shot or crop is missing.
"""
import argparse
import importlib.util
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
_spec = importlib.util.spec_from_file_location("widgets_checks", os.path.join(HERE, "widgets-checks.py"))
wc = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(wc)

GALLERY = os.path.join(REPO, "examples", "widgets", "a11y", "gallery.json")
SHOT_DIFF = os.environ.get("SHOT_DIFF", os.path.join(REPO, "target", "debug", "shot-diff"))

# Reference apps (refapps/, docs/refapps.md): name → the backend it runs on, how the backend finds it (environment
# overrides for the run) and its launch arguments per appearance. To add one: a row, and its build in
# presets-checks.sh.
REFAPPS = {
    "compose": {
        "backend": "android",
        "env": {"WIDGETS_COMPONENT": "io.github.xuckless.parallax.refapp/.GalleryActivity"},
        "args": lambda look, appearance: ["--es", "appearance", appearance],
        "screen": None,  # the Gallery is its only screen
    },
}

# Backends whose launch gives our demo its `--look` and `--appearance` (examples/widgets options.rs). The others
# pass none (Android's Activity, touch-inject's launch): there the run flips the "Dark theme" switch, and only the
# first look (neutral) can be shot.
TAKES_OPTIONS = {"atspi", "ax", "idb", "web"}
# Backends whose node bounds are in the screenshot's pixels (crops need no scaling): Android's device px, Weston at
# scale 1, Chromium at device scale factor 1. idb's are points on a 2x or 3x screen and UIA's are screen px around a
# client-area shot: to add one, scale its bounds first.
PIXEL_BOUNDS = {"android", "atspi", "web"}
# The steps that turn our demo dark where it takes no arguments.
DARK_STEPS = [["tap", "theme"], ["settle"]]


def density(backend):
    """Device pixels per point (the plan's geometry rule is in points, "@1x"): Android's from `wm density`."""
    if backend.api != "android":
        return 1.0
    out = backend.adb("shell", "wm", "density")
    return int(out.split()[-1]) / 160


def shoot(backend, table, app, appearance, run, screen, launch_steps):
    """One fresh app showing its Gallery (our demo: its tab opened; a reference app: its only screen), the launch
    steps and every shot row played: {shot name: {path, nodes}}."""
    checks = wc.Run(backend, {"nodes": [], "checks": []})
    backend.stop()
    backend.launch()
    first = screen or table["crops"][0]["id"]
    if checks.settle([{"id": first}], seconds=30):
        raise RuntimeError(f"{app}: no {first} after launch")
    for step in ([[backend.open_verb, screen]] if screen else []) + launch_steps:
        checks.perform(step)
    shots = {}
    for row in table["shots"]:
        for step in row["steps"]:
            name = None
            if step[0] == "shot":
                name, step = step[1], ["shot", f"presets/{app}-{appearance}-{run}-{step[1]}"]
            checks.perform(step)
            if name:
                shots[name] = checks.shots[step[1]]
    backend.stop()
    return shots


def rect(node):
    return ",".join(str(int(round(v))) for v in node["bounds"])


def compare(a, b, crop, per_point, diff=None):
    """shot-diff's metrics for one crop of two shots (bounds in the shots' pixels), or None when either lacks the
    node; `per_point` converts the geometry deltas to points."""
    def find(shot):
        return next((n for n in shot["nodes"] if n.get("id") == crop["id"] and n.get("bounds")), None)
    na, nb = find(a), find(b)
    if na is None or nb is None:
        return None
    command = [SHOT_DIFF, "compare", a["path"], b["path"], "--rect", rect(na), "--rect-b", rect(nb)]
    if diff:
        command += ["--diff", diff]
    done = subprocess.run(command, capture_output=True, text=True)
    if done.returncode != 0:
        raise RuntimeError(f"shot-diff compare {crop['id']}: {done.stderr.strip()}")
    metrics = json.loads(done.stdout)
    metrics["size_delta"] = [abs(na["bounds"][i] - nb["bounds"][i]) / per_point for i in (2, 3)]
    metrics["origin_delta"] = [abs(na["bounds"][i] - nb["bounds"][i]) / per_point for i in (0, 1)]
    return metrics


def noise(runs, crops, per_point):
    """Run 1 against every later run, per crop: the worst of each metric over the runs."""
    out = {}
    for crop in crops:
        seen = [m for run in runs[1:] for shot in run if (m := compare(runs[0][shot], run[shot], crop, per_point))]
        ssims = [m["ssim"] for m in seen if m["ssim"] is not None]
        if seen:
            out[crop["id"]] = {
                "diff_ratio": max(m["diff_ratio"] for m in seen),
                "mean_delta_e": max(m["mean_delta_e"] for m in seen),
                "p95_delta_e": max(m["p95_delta_e"] for m in seen),
                "max_delta_e": max(m["max_delta_e"] for m in seen),
                "ssim": min(ssims) if ssims else None,
                "size_delta": [max(m["size_delta"][i] for m in seen) for i in (0, 1)],
                "origin_delta": [max(m["origin_delta"][i] for m in seen) for i in (0, 1)],
                "runs": len(seen),
            }
    return out


def tries(runs):
    """The most tries any capture of these runs needed to stand still (shot-diff's stable rule)."""
    return max(shot["tries"] or 0 for run in runs for shot in run.values())


def summary(title, rows):
    print(f"\n{title}")
    print(f"{'crop':28} {'diff%':>7} {'meanΔE':>7} {'p95ΔE':>7} {'maxΔE':>7} {'SSIM':>7} {'size Δpt':>10}")
    for crop, m in rows.items():
        ssim = "-" if m["ssim"] is None else f"{m['ssim']:.4f}"
        size = "x".join(f"{d:.1f}" for d in m["size_delta"])
        print(f"{crop:28} {100 * m['diff_ratio']:7.3f} {m['mean_delta_e']:7.3f} {m['p95_delta_e']:7.3f} "
              f"{m['max_delta_e']:7.2f} {ssim:>7} {size:>10}")


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--runs", type=int, default=1)
    parser.add_argument("--ref")
    parser.add_argument("--look", default="neutral")
    parser.add_argument("--appearance", default="light", choices=["light", "dark"])
    parser.add_argument("backend", choices=sorted(wc.BACKENDS))
    args = parser.parse_args(argv[1:])
    with open(GALLERY, encoding="utf-8") as f:
        table = json.load(f)
    os.makedirs(os.path.join(wc.OUT, "presets"), exist_ok=True)
    report = {"backend": args.backend, "look": args.look, "appearance": args.appearance, "runs": args.runs}

    backend = wc.BACKENDS[args.backend]()
    if not hasattr(backend, "capture_command"):
        sys.exit(f"presets-checks: no screenshots on {args.backend}")
    if args.backend not in PIXEL_BOUNDS:
        sys.exit(f"presets-checks: {args.backend}'s bounds are not in screenshot pixels yet (docs/presets-checks.md)")
    takes = args.backend in TAKES_OPTIONS
    if not takes and args.look != "neutral":
        sys.exit(f"presets-checks: {args.backend} cannot give the demo --look {args.look}")
    backend.args = ["--look", args.look, "--appearance", args.appearance] if takes else []
    launch_steps = DARK_STEPS if not takes and args.appearance == "dark" else []
    ours = [shoot(backend, table, "ours", args.appearance, run + 1, "tab-gallery", launch_steps)
            for run in range(args.runs)]
    report["density"] = per_point = density(backend)
    report["ours_noise"] = noise(ours, table["crops"], per_point)
    report["ours_tries"] = tries(ours)
    summary(f"ours against itself, {args.runs} runs (worst per crop); captures stable after at most "
            f"{report['ours_tries']} tries", report["ours_noise"])

    if args.ref:
        ref = REFAPPS[args.ref]
        if ref["backend"] != args.backend:
            sys.exit(f"presets-checks: {args.ref} runs on {ref['backend']}, not {args.backend}")
        saved = {name: os.environ.get(name) for name in ref["env"]}
        os.environ.update(ref["env"])
        backend.args = ref["args"](args.look, args.appearance)
        try:
            refs = [shoot(backend, table, args.ref, args.appearance, run + 1, ref["screen"], [])
                    for run in range(args.runs)]
        finally:
            for name, value in saved.items():
                os.environ.pop(name, None) if value is None else os.environ.__setitem__(name, value)
        report["ref_noise"] = noise(refs, table["crops"], per_point)
        report["ref_tries"] = tries(refs)
        summary(f"{args.ref} against itself, {args.runs} runs (worst per crop); captures stable after at most "
                f"{report['ref_tries']} tries", report["ref_noise"])
        parity = {}
        for crop in table["crops"]:
            diff = os.path.join(wc.OUT, "presets", f"diff-{args.ref}-{args.appearance}-{crop['id']}.png")
            m = compare(ours[0]["rest"], refs[0]["rest"], crop, per_point, diff)
            if m is not None:
                parity[crop["id"]] = m
        report["parity"] = parity
        summary(f"ours against {args.ref} (run 1)", parity)

    with open(os.path.join(wc.OUT, "presets", f"report-{args.appearance}.json"), "w") as f:
        json.dump(report, f, indent=1)
    shown = {node.get("id") for shot in ours[0].values() for node in shot["nodes"]}
    missing = [c["id"] for c in table["crops"] if c["id"] not in shown]
    if missing:
        print(f"presets-checks: no crop for {', '.join(missing)}")
    sys.exit(1 if missing else 0)


if __name__ == "__main__":
    main(sys.argv)
