#!/usr/bin/env python3
"""Reads scripts/gtk-ref.sh's output (target/gtk-ref/) and prints the measured rows behind docs/presets-donux.md.

  measure: per id'd widget, light and dark: its bounds, the sRGB fill sampled inside its box, its corner radius (from
           the box's top row, where the fill reaches half coverage r - sqrt(r^2 - (r - 0.5)^2) in) and, for its
           labels, the font and colour. Sizes are logical pixels (the JSON's `scale` maps them to the PNG's). Usage: gtk-ref-measure.py measure [page…] [--nodes] (--nodes: every CSS node).
  record:  per recorded page, the moving edge of a tracked node per frame and its half-way and 90 % times (the
           Motion table). Usage: gtk-ref-measure.py record <page> <x0> <y0> <x1> <y1>: the box the edge moves in.

Only numbers leave this script; the PNGs stay in target/ (docs/refapps.md).
"""

import json
import math
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent / "target" / "gtk-ref"


def hexc(p):
    return "%02x%02x%02x" % p[:3]


def background(img, x, y, w, h):
    """The colour just outside the box's top-left corner (what the widget is drawn on)."""
    return img.getpixel((max(0, int(x) - 2), max(0, int(y) - 2)))


def diff(a, b):
    return sum(abs(int(i) - int(j)) for i, j in zip(a[:3], b[:3]))


def radius(img, x, y, w, h):
    """The top-left corner's radius: on the box's first row, where coverage of the fill (sampled at the left edge's
    middle) over the page reaches half; a corner of radius r reaches it r - sqrt(r^2 - (r - 0.5)^2) in."""
    x, y = int(round(x)), int(round(y))
    bg = background(img, x, y, w, h)
    fill = img.getpixel((x + 2, y + int(h) // 2))
    span = diff(fill, bg)
    if span < 12:
        return None
    for t in range(0, int(min(w, h) // 2) + 1):
        if diff(img.getpixel((x + t, y)), bg) >= span / 2:
            # Invert the inset for r (it grows with r): the smallest r whose inset reaches t.
            r = 0.5
            while r < min(w, h) / 2 and r - math.sqrt(max(0.0, r * r - (r - 0.5) ** 2)) < t:
                r += 0.25
            return r
    return None


def measure(pages, all_nodes):
    files = sorted((ROOT / "measure").glob("*.json"))
    if not files:
        sys.exit(f"gtk-ref-measure: no JSON in {ROOT / 'measure'}: run scripts/gtk-ref.sh measure first")
    for f in files:
        stem = f.stem
        page = stem.rsplit("-", 1)[0]
        if pages and page not in pages:
            continue
        data = json.loads(f.read_text())
        png = f.with_suffix(".png")
        img = Image.open(png).convert("RGB") if png.exists() else None
        print(f"== {stem} window {data['window']} scale {data['scale']}")
        # Bounds are in logical pixels, the PNG in device pixels: sample at bounds x scale, print logical sizes.
        scale = data["scale"]
        for n in data["nodes"]:
            if not n["id"] and not all_nodes:
                continue
            x, y, w, h = (n[k] * scale for k in "xywh")
            row = f"{n['id'] or '  .' + n['css']:34} {n['type']:24} " + " ".join(f"{n[k]:6.1f}" for k in "xywh")
            if img and w > 2 and h > 2 and x >= 0 and y >= 0 and x + w <= img.width and y + h <= img.height:
                inside = img.getpixel((int(x + 2), int(y + h / 2)))
                r = radius(img, x, y, w, h)
                row += f"  fill {hexc(inside)} on {hexc(background(img, x, y, w, h))} r {r and r / scale}"
            if "font" in n:
                row += f"  font {n['font']!r} text {n.get('text')!r} logical {n['logical'][2]}x{n['logical'][3]}"
            print(row)


def record(page, box):
    """The moving edge: per frame, the first column (or row) inside `box` that differs from the first frame's."""
    x0, y0, x1, y1 = box
    for d in sorted((ROOT / "record").glob(f"{page}-*")):
        frames = sorted(d.glob("*.png"))
        if not frames:
            continue
        first = Image.open(frames[0]).convert("RGB").crop(box)
        last = Image.open(frames[-1]).convert("RGB").crop(box)
        # The edge's position is the centroid of the pixels that changed between first and last, per frame: a
        # sliding knob's centroid moves with it, a fading surface's coverage rises with it.
        changed = [(i, j) for j in range(first.height) for i in range(first.width)
                   if diff(first.getpixel((i, j)), last.getpixel((i, j))) > 30]
        if not changed:
            print(f"== {d.name}: nothing moved in {box}")
            continue
        series = []
        for f in frames:
            img = Image.open(f).convert("RGB").crop(box)
            done = 0.0
            for (i, j) in changed:
                a, b, c = first.getpixel((i, j)), last.getpixel((i, j)), img.getpixel((i, j))
                total = diff(a, b)
                done += min(1.0, diff(a, c) / total) if total else 0
            series.append((int(f.stem) / 1000, done / len(changed)))
        # Time from the first frame that moved.
        start = next((t for t, p in series if p > 0.01), series[0][0])
        prev = series[0][0]
        half = next((t - start for t, p in series if p >= 0.5), None)
        ninety = next((t - start for t, p in series if p >= 0.9), None)
        peak = max(p for _, p in series)
        print(f"== {d.name}: start {start - prev:.0f} ms after the call, half-way {half} ms, 90 % {ninety} ms, peak {peak:.3f}")
        print("   " + " ".join(f"{t - start:.0f}:{p:.2f}" for t, p in series if t >= start)[:900])


def main():
    args = sys.argv[1:]
    if not args:
        sys.exit(__doc__)
    if args[0] == "measure":
        rest = [a for a in args[1:] if not a.startswith("--")]
        measure(rest, "--nodes" in args)
    elif args[0] == "record":
        if len(args) != 6:
            sys.exit(__doc__)
        page, *box = args[1:6]
        record(page, tuple(int(v) for v in box))
    else:
        sys.exit(__doc__)


main()
