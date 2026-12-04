# Widget harness

Dev-only desktop app ([examples/widget-harness](../examples/widget-harness)) where the owner judges a generic widget
by eye: the widget on a blueprint canvas, measuring tools, a motion timeline and notes. Linux desktop for now.

Run: `cargo run -p widget-harness` (flags: `--report` runs every scripted motion's alignment report and prints it,
`--script NAME --frame F` opens a replay at a frame, `--shot` sends a note at start).

- **Clock.** The elastic slider ([elastic.rs](../crates/widgets/src/slider/elastic.rs)) is a pure model advanced in
  fixed 0.25 ms steps to a clock time; the harness records its inputs and replays them at any time, so it can scrub
  quarter frames and graph every part. No GPUI change.
- **Parts.** `ElasticSlider::on_parts` reports every drawn rectangle in device pixels, exactly as GPUI rasterizes it
  (GPUI rounds each quad edge to a device pixel, so the slider places every edge on whole pixels and centres parts
  with even sizes). [timeline.rs](../examples/widget-harness/src/timeline.rs) `check` holds the alignment rules.
- **Pixels.** The Wayland window has no readback, so [twin.rs](../examples/widget-harness/src/twin.rs) renders the
  same view through the wgpu headless renderer for the loupe and `shot.png`.
- **Notes** land in `drafts/harness-notes/<widget>/<timestamp>/` (`notes.json`, `shot.png`); the marks on the canvas
  persist in `drafts/harness-notes/<widget>/canvas.json`.
