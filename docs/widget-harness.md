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
- **Pages.** The picker (side panel; G cycles) shows the elastic slider, the elastic switch
  ([switch/elastic.rs](../crates/widgets/src/switch/elastic.rs)) and the glass page; `--switch` / `--glass` open on
  one. Digits run the page's scripted motions (switch: tap on, tap off, drag on, drag off, drag and snap back,
  interrupted toggle); X disables the switch; recordings and the report run through one `Model`
  ([subject.rs](../examples/widget-harness/src/subject.rs)).
- **Numbers are fields.** Each elastic widget's sizes and feel are plain structs (`ElasticMetrics` / `ElasticTuning`,
  `SwitchMetrics` / `SwitchTuning`) derived from a base (`ElasticBase`, `SwitchBase`); the theme carries them
  (`theme.parts.elastic_slider`, `theme.parts.elastic_switch`) and an instance's `.metrics(..)` / `.tuning(..)` win.
  The justify panel shows a value set away from its derived default as "override (derived: X)"; the alignment
  rules still check it.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
