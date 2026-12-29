# Widget check

Up: [widget harness](widget-harness.md) · See also: [widgets](widgets.md), [motion](motion.md), [code style](rules/code-style.md)

`widget-harness --check` opens a widget alone, offscreen, in every state, theme, scale and size, moves it on a virtual
clock and judges what was drawn, so a person or a model can prove a change by numbers and pictures. It opens no window:
it uses GPUI's headless platform, and starts itself again without `DISPLAY` and `WAYLAND_DISPLAY` when they are set. It
needs a GPU (or a software Vulkan driver) and, for the videos, `ffmpeg`. Linux only.

| Command (`target/debug/widget-harness …`) | Does |
|---|---|
| `--list`, `--rules` | names every widget, form and state; every rule, its limit and its reason |
| `--check button` or `--check button/themed` | checks all forms of a widget, or one |
| `… --out DIR --against EARLIER_DIR` | where to write; an earlier check for the before-and-after page |
| `… --stills` | leaves the motions out: a few seconds |
| `--all --out DIR` | every widget, one process at a time (about 11 minutes), `index.html`, `summary.json` |
| `--clip x.mp4 --photos light.png dark.png` | a film of the glass widgets at work, at true speed, 1920 x 1080 (photos of that size, ffmpeg with an NVIDIA encoder); with `--time 4.3` and a `.png`, one picture of it |
| `--icon-morphs x.png` (or `.mp4`, or `cost`) | [icons on their way to others](icon-morph.md): sheets of pairs (`--dark`), a film, what they cost |
| `--plate menu/themed --state open --time 0.08 --out x.png` | one picture; also `--dark --finger --scale 1.5 --reduced --paper text`, a person's settings `--text-size 2 --rtl --contrast --opaque --window 420x220`, and `--items` for the raw shapes |

It exits 0 when nothing fails, 1 when something does, 2 when it could not run. One widget takes 2 to 30 s and 300 to
1300 MB.

## What it writes

- `FORM-still.png` (states at scale 2, one pixel a device pixel), `FORM-zoom.png` (corner, edge and words at 8 times; "ONE
  FLAT COLOUR" marks a cut that shows nothing), `FORM-motion-N-NAME.png` (twelve pictures over the curves, a dashed line at
  every input) and the same motion as a video. No sheet is larger than 1540 x 784, so no model shrinks it.
- `report.json`: every fault once, with its worst value, how often and where it was seen; the material tier each picture
  was drawn at (below Full its glass would be a fallback: `draw.tier` fails); time and memory.
- `review.html`: for the owner. Before beside after, videos at full and quarter speed, what was fixed and what is new.

## How it judges

[rules.rs](../crates/widget-harness/src/check/rules.rs) holds every rule and limit in one table; [motion.rs](../crates/widget-harness/src/check/motion.rs)
and [glass.rs](../crates/widget-harness/src/check/glass.rs) measure theirs. FAIL is a fault, WARN needs a look, notes stay in the report.
Sources: the recorded scene (exact rectangles, radii, colours, clips), the picture, and curves at 240 samples a second.

- Scripts of a generic widget are read from its own parts, real inputs from what the frames drew. Parts that share a name
  (days, rows) cannot be followed, so they are left out: read their filmstrip.
- Glass is measured over ramps of one level a pixel, which tell where each pixel's light came from. `glass-probe` is a pane
  bent by hand that proves those rules can pass.
- Speed at an interruption is read over 9 and over 5 samples and the kinder counts: a spring of 120 ms that keeps its speed
  passes, a tween begun again does not. An exit is the time the panel itself moves: a tooltip's grace is no motion.
- `motion.reduced` plays every input, a subject's scripts too, on a running clock with reduced motion on. A wait may stay, a
  dragging pointer is left out.
- `centre.y` reads a capital at scale 4, for mouse and finger: half a px off fails. Words without a capital, and capitals
  under 8.6 px (text of about 11 px, as in a badge), are not measured: look at them.
- `centre.ink` reads the picture: one sign alone in a square or round box must have its middle between the middle of its ink's box
  and the middle of its weight, so an arrow or a play mark may lean the way its drawing does. `circle.true` wants that box as wide as
  tall and on whole pixels, `line.shared` the words of equal controls side by side on one line. All at scale 1 to 3.
- [plates.rs](../crates/widget-harness/src/check/plates.rs) has one row per widget and form: how to build it, its states, its inputs, what it
  is (`Trait`), and `excused` findings with their reason. Add a row for a new widget, a line in `glass::KINDS` for a new glass.

**It cannot judge** beauty, softness, whether a spring feels right, odd icons' optical balance, a whole page together, real
frame rates, other renderers (Metal, WebGL) or a phone in the hand. The owner does.

## No focus outline: the owner's decision

The neutral look draws no outline round a focused widget (`theme.parts.ring.visible` is off). **Do not bring it back**, not
for WCAG either. `focus.outline` fails when one shows; `focus.visible`, `focus.contrast` and the ring's radius count only in a
theme that shows the ring. `focus.reach` stays: Tab must get there. What the arrow keys go over (rows, days, tabs, segments,
cells) shows a fill: `focus.item`.

## For an agent that fixes a widget

1. **Start every run with `env -u WAYLAND_DISPLAY -u DISPLAY`**, whatever you run: a window on the owner's screen is a fault.
2. Read the widget's file, its subject in [subjects/](../crates/widget-harness/src/subjects), and its findings.
3. Build `cargo build -p widget-harness`, one build at a time. Before you change anything:
   `--check WIDGET --out DIR/before`.
4. Change one thing. Sizes are fields derived from a base: never type a number in to pass a rule.
5. Build, then `--check WIDGET --out DIR/after --against DIR/before`.
6. Fix every FAIL you were given or caused. Never loosen a limit, never excuse a finding: if a rule looks wrong, report it
   with its number and the picture.
7. Look at the sheets, zoom first, then stills, then motion. Say what looks wrong before what is right, and quote the report
   for sizes: do not measure by eye.
8. Shared code (theme tokens, [overlays.rs](../crates/widgets/src/overlays.rs), [part_draw.rs](../crates/widgets/src/part_draw.rs), a shader)? Check at least button, card, menu,
   dialog and switch too.
9. After five rounds that still fail, stop: report the numbers and what you tried.
10. Leave nothing running.

Report: files changed, failures before and after, what you saw in the pictures, what the owner must judge, and the path of
`review.html`.

---
*Last updated: 2026-12-29 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
