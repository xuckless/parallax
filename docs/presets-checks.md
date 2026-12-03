# Gate 10 screenshot checks

How Parallax checks a look against its OS (Gate 10, [ROADMAP.md](../ROADMAP.md) Phase 10): examples/widgets'
**Gallery** ([gallery.rs](../examples/widgets/src/gallery.rs): every widget in its static states, nothing focused)
is shot by the rows of [gallery.json](../examples/widgets/a11y/gallery.json) (`shots`: steps ending in a `shot`;
`crops`: the widget ids measured) and measured per widget with [shot-diff](shot-diff.md). Reference renders come
from our own apps ([refapps.md](refapps.md)); no OS screenshot is ever committed.

| Level | Command | Where |
|---|---|---|
| 2 goldens | `scripts/presets-checks.sh host` ([goldens.rs](../examples/widgets/src/goldens.rs)): the Gallery rendered headless (wgpu, Noto Sans only) per look × appearance against [goldens/](../examples/widgets/goldens/), Playwright's comparator (pixelmatch 0.1, ≤ 0.1 % of pixels); `--bless` takes new renders | CI `essentials-linux` |
| 3 parity | `scripts/presets-checks.sh [--device id] [--port base] <wayland\|android\|web> [--runs N] [--ref compose] [--appearance dark]` ([presets-checks.py](../scripts/presets-checks.py) on widgets-checks.sh's setup and backends): `--runs` gives the noise floor (run 1 against the others), `--ref` ours against the reference app, per crop | CI `presets` (nightly, main, tags) |

A `shot` is shot-diff's stable capture (Playwright's rule) of the backend's screen, then the nodes' bounds; crops are
the nodes' bounds in shot pixels (Android device px, Weston at scale 1, Chromium at scale 1; idb and UIA need a
scale and are refused until they have one). Our demo takes `--look`/`--appearance` ([examples-widgets.md](examples-widgets.md#launch-options));
on Android the run taps the theme switch. Numbers land in `target/widgets-checks/<target>/presets/report-*.json`.

## Noise floor (Wave 22, 10 runs per target and app, worst crop)

| Target | App | diff px | mean ΔE00 | max ΔE00 | SSIM | bounds |
|---|---|---|---|---|---|---|
| host, wgpu headless, light and dark | ours | 0 (renders bit-identical) | 0 | 0 | 1 | — |
| host, NVIDIA against lavapipe | ours | 0 | ≤ 0.0012 | 0.75 | ≥ 0.999998 | — |
| Android API 35 emulator (`-gpu host`), light and dark | ours, Compose | 0 | 0 | 0 | 1 | 0 |
| Chromium headless (web), light and dark | ours | 0 | 0 | 0 | 1 | 0 |
| Weston headless (pixman), light and dark | ours | 0 | 0 | 0 | 1 | 0 |

Every capture stood still within three tries (two on the web and for Compose). Cost:
Android about 11.5 s per shot of ours, 6.7 s of Compose (1080 × 4200
display), web 4 s; 17 crops compare in well under a second each.

## Pilot: neutral Button against Compose's Button (Android, run 1)

| Crop (ours ↔ Compose) | diff % light / dark | mean ΔE00 light / dark | p95 ΔE00 light | SSIM light / dark | width Δ pt |
|---|---|---|---|---|---|
| Primary ↔ `Button` | 74.3 / 76.2 | 31.3 / 24.8 | 52.3 | 0.40 / 0.70 | 9.9 |
| Secondary ↔ `FilledTonalButton` | 74.0 / 76.4 | 12.3 / 16.4 | 15.1 | 0.89 / 0.65 | 9.9 |
| Outline ↔ `OutlinedButton` | 6.5 / 6.5 | 7.3 / 7.0 | 14.4 | 0.73 / 0.55 | 10.3 |
| Ghost ↔ `TextButton` | 2.5 / 2.5 | 7.2 / 6.2 | 21.8 | 0.97 / 0.73 | 14.1 |
| Danger ↔ error `Button` | 73.8 / 75.8 | 17.2 / 20.4 | 54.0 | 0.72 / 0.71 | 9.5 |
| Disabled ↔ disabled `Button` | 12.1 / 12.2 | 7.4 / 9.1 | 16.9 | 0.81 / 0.71 | 8.8 |

Heights match (48 dp touch targets). The neutral look is not Material, and every row fails the plan's thresholds,
as it should: the harness tells a different look apart. The other 11 crops (switches, check boxes, radios, slider,
bar) are in the report; radio rows differ by 300 pt in width (ours span the row, Compose's hug their label).

## Proposed thresholds

The floor is zero on every target, so thresholds hold only the difference two toolkits may keep, not noise:

- **Level 2**: keep pixelmatch 0.1 and ≤ 0.1 % of pixels (driver change: 0 pixels today; the margin absorbs a Mesa
  update). Any noise above 0 between two renders of one build is a bug.
- **Level 3**: keep the plan's geometry (bounds within ±1 pt, radius ±1 px @1x) and colour (mean ΔE00 ≤ 2.0 over
  non-text pixels, key points ≤ 1.5, SSIM ≥ 0.92 grayscale with text masked; glass 4.0 / 0.85). Add a validity rule:
  a run whose own floor exceeds mean ΔE00 0.5 or a diff of 0.1 % on any crop is void, not failed.
- **Text first**: the Ghost row (mostly label) shows mean ΔE00 7.2 from glyph shapes alone; colour and SSIM
  thresholds apply only once text is masked (shot-diff's `--mask`; the label's bounds are Wave 23's).

## Limits

iOS (idb points), Windows (UIA screen px) and macOS (`screencapture` needs Screen Recording) have no crops yet;
Android takes no launch options, so only the first look runs there until the Activity passes extras.
