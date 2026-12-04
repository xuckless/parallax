#!/usr/bin/env python3
"""Gate 10's screenshot checks on one target (docs/presets-checks.md): examples/widgets' Gallery shot by the rows of
examples/widgets/a11y/gallery.json, each widget cropped by its accessibility bounds and measured with shot-diff
(pixelmatch, CIEDE2000, SSIM). presets-checks.sh sets the target up through widgets-checks.sh and runs this with the
same backends (widgets_checks.py's `BACKENDS`, its `shot` step).

Usage: presets-checks.py [--runs N] [--ref <refapp>] [--look <name>] [--appearance <light|dark>] <backend>
       presets-checks.py --test       (the self-test rows: no device)
  --runs: shoot each app N times (default 1); runs 2… are compared with run 1 per crop: the noise floor.
  --ref: also shoot that reference app (a REFAPPS row: compose, swiftui, winui, gtk; it must stand for --look and run
         on the backend) and compare its crops with ours: parity; colour numbers also with the text masked.
Output: $WIDGETS_OUT/presets/<app>-<appearance>-<run>-<shot>.png (never committed: a reference app's are OS
renders), report-<appearance>.json with every number, a summary table on stdout. Exits 1 when a shot or crop is missing.
"""
import argparse
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import widgets_checks as wc  # the engine and the backends (the command line is widgets-checks.py)

GALLERY = os.path.join(REPO, "examples", "widgets", "a11y", "gallery.json")
SHOT_DIFF = os.environ.get("SHOT_DIFF", os.path.join(REPO, "target", "debug", "shot-diff"))

# Reference apps (refapps/, docs/refapps.md): name -> the looks it stands for (`neutral` runs against any) and, per
# backend it runs on, how the backend finds it (environment overrides for the run; "$NAME" is read from this process's
# environment, which presets-checks.sh sets to the built binary) and its launch arguments. To add one: a row, and its
# build in presets-checks.sh. `page` gives a catalogue page's launch arguments (a reference app without it shows the
# Gallery only, and gallery.json's catalogue rows name the apps that have them in `refs`).
REFAPPS = {
    "compose": {
        "looks": ["matter"],
        "on": {"android": {
            "env": {"WIDGETS_COMPONENT": "io.github.xuckless.parallax.refapp/.GalleryActivity"},
            "args": lambda look, appearance: ["--es", "appearance", appearance],
            "page": lambda page: ["--es", "page", page],
        }},
    },
    # One SwiftUI app, two targets: its iOS build on the simulator, its macOS build as a process.
    "swiftui": {
        "looks": ["liquid27", "laptop-liquid27"],
        "on": {
            "idb": {"env": {"WIDGETS_BUNDLE": "io.github.xuckless.parallax.refapp.swiftui"},
                    "args": lambda look, appearance: ["-appearance", appearance]},
            "ax": {"env": {"WIDGETS_BIN": "$REFAPP_BIN"},
                   "args": lambda look, appearance: ["-appearance", appearance]},
        },
    },
    "winui": {
        "looks": ["doors11"],
        "on": {"uia": {"env": {"WIDGETS_BIN": "$REFAPP_BIN"},
                       "args": lambda look, appearance: ["--appearance", appearance]}},
    },
    "gtk": {
        "looks": ["donux"],
        "on": {"atspi": {"env": {"WIDGETS_BIN": "$REFAPP_BIN"},
                         "args": lambda look, appearance: ["--appearance", appearance]}},
    },
}


def desktop_args(look, appearance):
    return ["--look", look, "--appearance", appearance]


# Backend -> the launch arguments that give our demo its `--look` and `--appearance` (examples/widgets options.rs):
# the command line, the page's query (the web backend turns them into one), the Activity's intent extras on Android
# (`am start --es look ... --es appearance ...`, ParallaxActivity.LAUNCH_EXTRAS). To add a backend: a row.
OPTION_ARGS = {
    "android": lambda look, appearance: ["--es", "look", look, "--es", "appearance", appearance],
    "atspi": desktop_args, "ax": desktop_args, "idb": desktop_args, "uia": desktop_args, "web": desktop_args,
}
# Where a backend's node bounds are, to read them in screenshot pixels: "px" the screenshot's own (Android's device
# px, Weston at scale 1, Chromium at device scale factor 1); "scaled" the backend's `scale` pixels per bound unit from
# the shot's top-left (UIA: logical px of the client area); "root" points relative to the ROOT_ROLES node, which the
# shot shows whole (a simulator screen, a macOS window shot): the shot's width over the node's gives the scale.
BOUNDS_IN = {"android": "px", "atspi": "px", "web": "px", "uia": "scaled", "idb": "root", "ax": "root"}
ROOT_ROLES = {"idb": "Application", "ax": "AXWindow"}
# The role each API gives a node of plain text (a label inside a control): those inside a crop are masked from the
# colour and SSIM numbers (shot-diff --mask). To add an API: a row.
TEXT_ROLES = {"android": "android.widget.TextView", "atspi": "label", "uia": "Text", "idb": "StaticText",
              "ax": "AXStaticText", "web": "text"}


def density(backend):
    """Device pixels per point (the plan's geometry rule is in points, "@1x"): Android's from `wm density`."""
    if backend.api != "android":
        return 1.0
    out = backend.adb("shell", "wm", "density")
    return int(out.split()[-1]) / 160


# `ro.hardware` of virtual Android devices, read from crates/android/src/backend.rs's EMULATOR_HARDWARE (the one
# source): there our renderer takes GL first, whose surface is RGB 565 (docs/known-gaps.md), so the reference is
# compared as that depth shows it. To add a device, add it there.
def emulator_hardware(source):
    """The quoted values of `const EMULATOR_HARDWARE: [&str; N] = [...]` in Rust `source`."""
    found = re.search(r"const EMULATOR_HARDWARE: \[&str; \d+\] = \[(.*?)\];", source, re.S)
    if found is None:
        raise RuntimeError("crates/android/src/backend.rs: no EMULATOR_HARDWARE array")
    return set(re.findall(r'"([^"]+)"', found.group(1)))


with open(os.path.join(REPO, "crates", "android", "src", "backend.rs")) as backend_rs:
    EMULATOR_HARDWARE = emulator_hardware(backend_rs.read())


def depth(backend):
    """The bits per channel our renderer shows on this device, when narrower than the screenshot's 8: "5,6,5" on an
    Android emulator, else None."""
    if backend.api != "android":
        return None
    hardware = backend.adb("shell", "getprop", "ro.hardware").strip()
    return "5,6,5" if hardware in EMULATOR_HARDWARE else None


def png_width(path):
    """A PNG's width in pixels, from its IHDR chunk."""
    with open(path, "rb") as f:
        return int.from_bytes(f.read(24)[16:20], "big")


def pixel_frame(api, nodes, width, scale, per_point):
    """How a shot's bounds become its pixels: (scale, (x, y) offset in pixels, pixels per point). `width` is the
    shot's, `scale` the backend's own (UIA), `per_point` its density (Android)."""
    unit = BOUNDS_IN[api]
    if unit == "px":
        return 1.0, (0.0, 0.0), per_point
    if unit == "scaled":
        return scale, (0.0, 0.0), scale
    root = next((n for n in nodes if n.get("role") == ROOT_ROLES[api] and n.get("bounds") and n["bounds"][2] > 0), None)
    if root is None:
        raise RuntimeError(f"{api}: no {ROOT_ROLES[api]} node to scale the crops by")
    factor = width / root["bounds"][2]
    return factor, (-root["bounds"][0] * factor, -root["bounds"][1] * factor), factor


def pixels(bounds, frame):
    """Bounds [x, y, w, h] in the backend's units as shot pixels."""
    scale, (ox, oy), _ = frame
    x, y, w, h = bounds
    return [round(x * scale + ox), round(y * scale + oy), round(w * scale), round(h * scale)]


def text_bounds(shot, node, api):
    """Bounds (backend units) of the text nodes whose centre lies in `node`'s bounds: what a mask leaves out."""
    x, y, w, h = node["bounds"]
    out = []
    for n in shot["nodes"]:
        if n is node or n.get("role") != TEXT_ROLES[api] or not n.get("bounds"):
            continue
        nx, ny, nw, nh = n["bounds"]
        if x <= nx + nw / 2 <= x + w and y <= ny + nh / 2 <= y + h and nw > 0 and nh > 0:
            out.append(n["bounds"])
    return out


def shoot(backend, rows, app, appearance, run, page_args, per_point=1.0):
    """Every shot row, each in a fresh app: {shot name: {path, nodes}}. Ours (`page_args` None) settles on the row's
    tab, opens it and plays the row's steps (a catalogue row clicks its page button); a reference app is launched on
    the row's page (`page_args(page)` added to its launch arguments, nothing for the Gallery) and only shoots."""
    checks = wc.Run(backend, {"nodes": [], "checks": []})
    base = list(backend.args)
    shots = {}
    try:
        for row in rows:
            page = row.get("page", "gallery")
            ours = page_args is None
            backend.args = base + ([] if ours or page == "gallery" else page_args(page))
            backend.stop()
            backend.launch()
            # A reference app settles on the row's first crop (a dialog page's root sits under the dialog's window).
            first = row["screen"] if ours else row["settle"]
            if checks.settle([{"id": first}], seconds=30):
                raise RuntimeError(f"{app}: no {first} after launch")
            steps = ([[backend.open_verb, row["screen"]]] + row["steps"]) if ours else \
                [step for step in row["steps"] if step[0] == "shot"]
            for step in steps:
                name = None
                if step[0] == "shot":
                    name, step = step[1], ["shot", f"presets/{app}-{appearance}-{run}-{step[1]}"]
                checks.perform(step)
                if name:
                    shots[name] = checks.shots[step[1]]
    finally:
        backend.stop()
        backend.args = base
    for shot in shots.values():
        shot["api"] = backend.api
        shot["frame"] = pixel_frame(backend.api, shot["nodes"], png_width(shot["path"]),
                                    getattr(backend, "scale", 1.0), per_point)
    return shots


def rows_for(table, ref):
    """The shot rows a run plays and the crops they hold: a row naming `refs` (the catalogue's pages, which only those
    reference apps show) runs only against one of them. A crop's shot is its `shot` (the Gallery's `rest` when
    absent)."""
    rows = [row for row in table["shots"] if ref in row.get("refs", [ref])]
    names = {row["name"] for row in rows}
    crops = [{**crop, "shot": crop.get("shot", "rest")} for crop in table["crops"]]
    crops = [crop for crop in crops if crop["shot"] in names]

    def settle(row):
        first = next((c["id"] for c in crops if c["shot"] == row["name"]), None)
        if first is None:
            raise RuntimeError(f"gallery.json: shot row {row['name']!r} has no crops (a crop names it in `shot`)")
        return first
    return [{**row, "settle": settle(row)} for row in rows], crops


def mask_rects(a, na, ra, b, nb, rb):
    """The text nodes inside the crop of each shot as mask rects in a's pixels (b's moved by the crops' centres),
    as shot-diff takes them: --mask x,y,w,h."""
    dx = (ra[0] + ra[2] / 2) - (rb[0] + rb[2] / 2)
    dy = (ra[1] + ra[3] / 2) - (rb[1] + rb[3] / 2)
    own = [pixels(t, a["frame"]) for t in text_bounds(a, na, a["api"])]
    other = [pixels(t, b["frame"]) for t in text_bounds(b, nb, b["api"])]
    moved = [[x + round(dx), y + round(dy), w, h] for x, y, w, h in other]
    # A moved rect may start left of or above the image (crops far apart): clip it, drop it when nothing is left.
    clipped = [[max(x, 0), max(y, 0), w + min(x, 0), h + min(y, 0)] for x, y, w, h in own + moved]
    return [r for r in clipped if r[2] > 0 and r[3] > 0]


def shot_diff(a, b, ra, rb, masks, label, diff=None, bits=None):
    command = [SHOT_DIFF, "compare", a["path"], b["path"], "--rect", ",".join(map(str, ra)),
               "--rect-b", ",".join(map(str, rb))] + (["--depth", bits] if bits else [])
    for m in masks:
        command += ["--mask", ",".join(map(str, m))]
    if diff:
        command += ["--diff", diff]
    done = subprocess.run(command, capture_output=True, text=True)
    if done.returncode != 0:
        raise RuntimeError(f"shot-diff compare {label}: {done.stderr.strip()}")
    return json.loads(done.stdout)


def compare(a, b, crop, diff=None, bits=None):
    """shot-diff's metrics for one crop of two shots, or None when either lacks the node or draws it empty (no pixels
    to compare): geometry deltas in points,
    and under "masked" the colour and SSIM numbers with the text nodes of both crops left out (when there are any).
    `bits`: both shown at that depth (`depth`)."""
    def find(shot):
        return next((n for n in shot["nodes"] if n.get("id") == crop["id"] and n.get("bounds")
                     and min(pixels(n["bounds"], shot["frame"])[2:]) > 0), None)
    na, nb = find(a), find(b)
    if na is None or nb is None:
        return None
    ra, rb = pixels(na["bounds"], a["frame"]), pixels(nb["bounds"], b["frame"])
    metrics = shot_diff(a, b, ra, rb, [], crop["id"], diff, bits)
    per_point = a["frame"][2]
    metrics["size_delta"] = [abs(ra[i] - rb[i]) / per_point for i in (2, 3)]
    metrics["origin_delta"] = [abs(ra[i] - rb[i]) / per_point for i in (0, 1)]
    masks = mask_rects(a, na, ra, b, nb, rb)
    if masks:
        metrics["masked"] = shot_diff(a, b, ra, rb, masks, f"{crop['id']} masked", bits=bits)
    return metrics


def noise(runs, crops):
    """Run 1 against every later run, per crop: the worst of each metric over the runs."""
    out = {}
    for crop in crops:
        shot = crop["shot"]
        seen = [m for run in runs[1:] if (m := compare(runs[0][shot], run[shot], crop))]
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


# docs/presets-checks.md, "Proposed thresholds": look -> (size delta in pt, mean CIEDE2000 over non-text pixels, least
# SSIM with the text masked). Glass looks are looser. To loosen or add a look: a row. A run whose own noise floor
# exceeds NOISE (mean CIEDE2000, diff ratio) on any crop is void.
LIMITS = {"liquid27": (1.0, 4.0, 0.85), "laptop-liquid27": (1.0, 4.0, 0.85)}
DEFAULT_LIMITS = (1.0, 2.0, 0.92)
NOISE = (0.5, 0.001)


def judge(look, parity, crops, floor, thresholds):
    """The failures of a parity run: a crop of ours the reference app lacks, a void run (its noise floor is too high),
    and, when `thresholds` hold (the look is one the reference app stands for; neutral is not), a crop over a limit."""
    failures = [f"{crop}: no such node in the reference app, or empty in one of the two" for crop in crops if crop not in parity]
    for crop, m in floor.items():
        if m["mean_delta_e"] > NOISE[0] or m["diff_ratio"] > NOISE[1]:
            failures.append(f"{crop}: the run is void, its own noise floor is {m['mean_delta_e']:.2f} / "
                            f"{100 * m['diff_ratio']:.3f} %")
    size, delta_e, least_ssim = LIMITS.get(look, DEFAULT_LIMITS)
    for crop, m in parity.items() if thresholds else ():
        colour = m.get("masked", m)
        if max(m["size_delta"]) > size:
            failures.append(f"{crop}: size differs by {max(m['size_delta']):.1f} pt (limit {size})")
        if colour["mean_delta_e"] > delta_e:
            failures.append(f"{crop}: mean CIEDE2000 {colour['mean_delta_e']:.2f} (limit {delta_e})")
        if colour["ssim"] is not None and colour["ssim"] < least_ssim:
            failures.append(f"{crop}: SSIM {colour['ssim']:.3f} (least {least_ssim})")
    return failures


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
    parser.add_argument("--test", action="store_true")
    parser.add_argument("backend", nargs="?", choices=sorted(wc.BACKENDS))
    args = parser.parse_args(argv[1:])
    if args.test:
        sys.exit(selftest())
    if args.backend is None:
        parser.error("a backend (or --test)")
    with open(GALLERY, encoding="utf-8") as f:
        table = json.load(f)
    os.makedirs(os.path.join(wc.OUT, "presets"), exist_ok=True)
    report = {"backend": args.backend, "look": args.look, "appearance": args.appearance, "runs": args.runs}

    backend = wc.BACKENDS[args.backend]()
    if not hasattr(backend, "capture_command"):
        sys.exit(f"presets-checks: no screenshots on {args.backend}")
    if args.backend not in OPTION_ARGS:
        sys.exit(f"presets-checks: {args.backend} cannot give the demo --look {args.look} (an OPTION_ARGS row)")
    backend.args = OPTION_ARGS[args.backend](args.look, args.appearance)
    per_point = density(backend)
    report["depth"] = bits = depth(backend)
    failures = []
    rows, crops = rows_for(table, args.ref)
    ours = [shoot(backend, rows, "ours", args.appearance, run + 1, None, per_point) for run in range(args.runs)]
    report["density"] = per_point
    report["ours_noise"] = noise(ours, crops)
    report["ours_tries"] = tries(ours)
    summary(f"ours against itself, {args.runs} runs (worst per crop); captures stable after at most "
            f"{report['ours_tries']} tries", report["ours_noise"])

    if args.ref:
        app = REFAPPS[args.ref]
        if args.look not in ["neutral", *app["looks"]]:
            sys.exit(f"presets-checks: {args.ref} stands for {', '.join(app['looks'])}, not {args.look}")
        if args.backend not in app["on"]:
            sys.exit(f"presets-checks: {args.ref} runs on {', '.join(app['on'])}, not {args.backend}")
        ref = app["on"][args.backend]
        env = {k: os.environ[v[1:]] if v.startswith("$") else v for k, v in ref["env"].items()}
        saved = {name: os.environ.get(name) for name in env}
        os.environ.update(env)
        backend.args = ref["args"](args.look, args.appearance)
        try:
            refs = [shoot(backend, rows, args.ref, args.appearance, run + 1, ref.get("page", lambda page: []),
                          per_point) for run in range(args.runs)]
        finally:
            for name, value in saved.items():
                os.environ.pop(name, None) if value is None else os.environ.__setitem__(name, value)
        report["ref_noise"] = noise(refs, crops)
        report["ref_tries"] = tries(refs)
        summary(f"{args.ref} against itself, {args.runs} runs (worst per crop); captures stable after at most "
                f"{report['ref_tries']} tries", report["ref_noise"])
        parity = {}
        for crop in crops:
            diff = os.path.join(wc.OUT, "presets", f"diff-{args.ref}-{args.appearance}-{crop['id']}.png")
            shot = crop["shot"]
            m = compare(ours[0][shot], refs[0][shot], crop, diff, bits)
            if m is not None:
                parity[crop["id"]] = m
        report["parity"] = parity
        shown = {node.get("id") for shot in ours[0].values() for node in shot["nodes"]}
        failures += judge(args.look, parity, [c["id"] for c in crops if c["id"] in shown],
                          {**report["ours_noise"], **{f"{args.ref}:{c}": m for c, m in report["ref_noise"].items()}},
                          args.look in app["looks"])
        summary(f"ours against {args.ref} (run 1)", parity)
        masked = {c: {**m, **m["masked"], "size_delta": m["size_delta"]} for c, m in parity.items() if "masked" in m}
        if masked:
            summary(f"ours against {args.ref}, text masked (colour and SSIM thresholds apply here)", masked)

    with open(os.path.join(wc.OUT, "presets", f"report-{args.appearance}.json"), "w") as f:
        json.dump(report, f, indent=1)
    shown = {node.get("id") for shot in ours[0].values() for node in shot["nodes"]}
    missing = [c["id"] for c in crops if c["id"] not in shown]
    if missing:
        print(f"presets-checks: no crop for {', '.join(missing)}")
    if args.ref and args.look not in app["looks"]:
        print(f"presets-checks: thresholds not applied: {args.look} is not the look {args.ref} stands for")
    for failure in failures:
        print(f"presets-checks: FAIL {failure}")
    sys.exit(1 if missing or failures else 0)


def selftest():
    """The pure rules above, one row each: 0 when all hold. Run by CI's presets job before any device."""
    failed = []

    def check(name, got, want):
        if got != want:
            failed.append(f"{name}: got {got!r}, wanted {want!r}")

    nodes = [{"role": "Application", "bounds": [0, 0, 400, 800]}, {"role": "AXWindow", "bounds": [100, 50, 400, 800]}]
    for name, api, width, scale, per_point, want in [
        ("android px", "android", 1080, 1.0, 2.625, (1.0, (0.0, 0.0), 2.625)),
        ("web px", "web", 800, 1.0, 1.0, (1.0, (0.0, 0.0), 1.0)),
        ("uia logical px at 150%", "uia", 900, 1.5, 1.0, (1.5, (0.0, 0.0), 1.5)),
        ("idb points at 3x", "idb", 1200, 1.0, 1.0, (3.0, (-0.0, -0.0), 3.0)),
        ("ax window at 2x", "ax", 800, 1.0, 1.0, (2.0, (-200.0, -100.0), 2.0)),
    ]:
        check(f"pixel_frame {name}", pixel_frame(api, nodes, width, scale, per_point), want)
    for name, bounds, frame, want in [
        ("android", [10, 20, 30, 40], (1.0, (0.0, 0.0), 2.625), [10, 20, 30, 40]),
        ("idb 3x", [10, 20, 30, 40], (3.0, (0.0, 0.0), 3.0), [30, 60, 90, 120]),
        ("ax window origin", [110, 70, 30, 40], (2.0, (-200.0, -100.0), 2.0), [20, 40, 60, 80]),
    ]:
        check(f"pixels {name}", pixels(bounds, frame), want)
    crop = {"id": "c", "bounds": [0, 0, 100, 40]}
    label = {"role": TEXT_ROLES["android"], "bounds": [30, 10, 40, 20]}
    outside = {"role": TEXT_ROLES["android"], "bounds": [200, 10, 40, 20]}
    other = {"role": "android.widget.Button", "bounds": [30, 10, 40, 20]}
    check("text_bounds inside only", text_bounds({"nodes": [crop, label, outside, other]}, crop, "android"),
          [label["bounds"]])
    ours = {"frame": (1.0, (0.0, 0.0), 1.0), "api": "android", "nodes": [crop, label]}
    ref_crop = {"id": "c", "bounds": [10, 100, 100, 40]}
    ref_label = {"role": TEXT_ROLES["android"], "bounds": [42, 112, 40, 20]}
    theirs = {"frame": (1.0, (0.0, 0.0), 1.0), "api": "android", "nodes": [ref_crop, ref_label]}
    check("mask_rects both, b moved onto a", mask_rects(ours, crop, [0, 0, 100, 40], theirs, ref_crop,
                                                       [10, 100, 100, 40]), [[30, 10, 40, 20], [32, 12, 40, 20]])
    far = {**theirs, "nodes": [{"id": "c", "bounds": [300, 0, 100, 40]}, {**ref_label, "bounds": [305, 10, 40, 20]},
                               {**ref_label, "bounds": [295, 10, 20, 20]}]}
    check("mask_rects clips a rect moved past the image's left edge",
          mask_rects(ours, crop, [0, 0, 100, 40], far, far["nodes"][0], [300, 0, 100, 40]),
          [[30, 10, 40, 20], [5, 10, 40, 20], [0, 10, 15, 20]])
    empty = {**ours, "nodes": [{"id": "c", "bounds": [0, 0, 100, 0]}]}
    check("compare skips a crop drawn empty", compare(ours, empty, crop), None)
    steady = {"diff_ratio": 0., "mean_delta_e": 0.}
    close = {"size_delta": [0.5, 0.5], "mean_delta_e": 1., "ssim": 0.95, "diff_ratio": 0.}
    for name, look, parity, floor, thresholds, want in [
        ("within every limit", "matter", {"a": close}, {"a": steady}, True, []),
        ("crop missing from the reference", "matter", {}, {}, False, ["a: no such node in the reference app, or empty in one of the two"]),
        ("size over", "matter", {"a": {**close, "size_delta": [0.5, 3.]}}, {}, True, ["a: size differs by 3.0 pt (limit 1.0)"]),
        ("colour over, masked numbers", "matter", {"a": {**close, "mean_delta_e": 9., "masked": {"mean_delta_e": 1.9, "ssim": 0.95}}}, {}, True, []),
        ("colour over", "matter", {"a": {**close, "mean_delta_e": 2.5}}, {}, True, ["a: mean CIEDE2000 2.50 (limit 2.0)"]),
        ("glass looks are looser", "liquid27", {"a": {**close, "mean_delta_e": 3.5, "ssim": 0.9}}, {}, True, []),
        ("ssim under", "matter", {"a": {**close, "ssim": 0.8}}, {}, True, ["a: SSIM 0.800 (least 0.92)"]),
        ("neutral is not judged", "neutral", {"a": {**close, "mean_delta_e": 50.}}, {}, False, []),
        ("a noisy run is void", "matter", {"a": close}, {"a": {"diff_ratio": 0., "mean_delta_e": 0.7}}, True,
         ["a: the run is void, its own noise floor is 0.70 / 0.000 %"]),
    ]:
        check(f"judge {name}", judge(look, parity, ["a"] if "missing" in name else list(parity), floor, thresholds), want)
    table = {"shots": [{"name": "rest"}, {"name": "actions", "refs": ["compose"]}],
             "crops": [{"id": "g"}, {"id": "fab", "shot": "actions"}]}
    for name, ref, want in [("compose plays the catalogue", "compose", (["rest", "actions"], ["g", "fab"])),
                            ("swiftui the Gallery only", "swiftui", (["rest"], ["g"])),
                            ("no reference app: the Gallery only", None, (["rest"], ["g"]))]:
        rows, crops = rows_for(table, ref)
        check(f"rows_for {name}", ([r["name"] for r in rows], [c["id"] for c in crops]), want)
    check("rows_for gives every crop its shot", [c["shot"] for c in rows_for(table, "compose")[1]], ["rest", "actions"])
    try:
        rows_for({"shots": [{"name": "rest"}, {"name": "bare"}], "crops": [{"id": "g"}]}, None)
        check("rows_for a shot row with no crops", "no error", "an error")
    except RuntimeError as error:
        check("rows_for a shot row with no crops", "'bare' has no crops" in str(error), True)
    check("emulator_hardware reads the Rust array",
          emulator_hardware('const EMULATOR_HARDWARE: [&str; 2] = [\n    "ranchu", // emulator\n    "vbox86",\n];'),
          {"ranchu", "vbox86"})
    check("EMULATOR_HARDWARE read from backend.rs", "ranchu" in EMULATOR_HARDWARE, True)
    check("OPTION_ARGS android", OPTION_ARGS["android"]("matter", "dark"),
          ["--es", "look", "matter", "--es", "appearance", "dark"])
    check("OPTION_ARGS idb", OPTION_ARGS["idb"]("liquid27", "light"), ["--look", "liquid27", "--appearance", "light"])
    check("every backend with options has bounds rules", sorted(OPTION_ARGS), sorted(BOUNDS_IN))
    check("every backend has a text role", sorted(TEXT_ROLES), sorted(BOUNDS_IN))
    check("every backend with a root role", sorted(ROOT_ROLES), sorted(k for k, v in BOUNDS_IN.items() if v == "root"))
    for look in ("matter", "liquid27", "laptop-liquid27", "doors11", "donux"):
        owners = [name for name, app in REFAPPS.items() if look in app["looks"]]
        check(f"one reference app for {look}", len(owners), 1)
    for name, app in REFAPPS.items():
        for backend in app["on"]:
            check(f"{name} on {backend}: a backend", backend in wc.BACKENDS, True)
    print("\n".join(failed) or "presets-checks: self-test ok")
    return 1 if failed else 0


if __name__ == "__main__":
    main(sys.argv)
