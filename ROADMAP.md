# ROADMAP

Parallax runs one GPUI app on Android, iOS, the web and touch-capable desktops, with each platform's touch, scroll,
text-input and accessibility behaviour ported from Flutter and other proven code, on our patched GPUI fork
(`parallax-gpui*`). It has its own Android backend, desktop touch, native views, accessibility adapters, a motion
library, stylable widgets and the `cargo parallax` tool. Rules and settled decisions: [AGENTS.md](AGENTS.md). Each
phase ends with a gate; the next starts only after it passes. Tick a box only when its work is merged and verified.

## Done

| Phase | Gate evidence | Release |
|---|---|---|
| 0. Foundation: vendored `gpui-pre`, patch scripts, six-target CI, gap audit, Flutter oracle inventory | [gap-audit.md](docs/audits/gap-audit.md), [oracle-inventory.md](docs/audits/oracle-inventory.md), [ci.md](docs/ci.md) | — |
| 1. Android on Flutter's ported embedding: surface, touch, keys, fonts, emoji, text input, autofill, mouse | [gate-1.md](docs/gate-1.md) | 0.1.1 skeleton, 0.1.4 = Gate 1 |
| 2. Gestures, physics and the platform behaviour table, ported from Flutter; pinch, overscroll, haptics, traces | [traces.md](docs/traces.md) | 0.1.7 = Gate 2 |
| 3. Desktop touch and pen on Windows, Wayland, X11 and macOS, from winit | [traces-desktop.md](docs/traces-desktop.md) | 0.1.8 = Gate 3 |
| 4. Text input oracle and selection: Flutter's iOS and web tables, selection engine, OS settings, clipboard | [gate-4.md](docs/gate-4.md) | 0.1.9 = Gate 4 |
| NativeView: OS-native views under GPUI with zero GPUI frames, on every target but X11 | [native-view-gate.md](docs/native-view-gate.md) | 0.1.10 |
| 5. Tooling and docs: `cargo parallax` run and build on every target, release signing, getting started | [gate-5.md](docs/gate-5.md) | 0.1.11 = Gate 5 |
| Upstream sync to Zed `ec7624f` (Rust 1.100) | [upstream.md](docs/upstream.md) | 0.1.12 |
| 6. Accessibility: AccessKit adapters on every target, web semantics DOM, native views in the tree, text scale | [gate-6.md](docs/gate-6.md) | 0.2.0 = Gate 6 |
| 7. Motion library `parallax-motion`: curves, retargetable values, drivers, chains, navigator, page transitions | [gate-7.md](docs/gate-7.md) | 0.3.0 = Gate 7 |

Gates were checked on emulators, simulators, headless browsers and CI; the owner's device and screen-reader runs are
recorded as owed in each gate doc. What these phases left open on purpose: [known-gaps.md](docs/known-gaps.md).
Upstream facts they found: [upstream-notes.md](docs/upstream-notes.md).

## Finishing now: Phase 8, stylable widgets (0.3.1 = Gate 8)

`parallax-widgets`: everyday widgets with no fixed look, ported from GPUI Kit's `gpui-base` (Apache-2.0), keyboard
behaviour from the WAI-ARIA Authoring Practices, built on Phases 4, 6 and 7 ([widgets.md](docs/widgets.md)). Every
batch and the completeness round (122 gaps against GPUI Kit, WAI-ARIA, Flutter, React Aria, Radix and React Native
libraries) are merged on `wave-19`, with each widget's parity table in its doc. macOS notarization
(`cargo parallax build macos --notarize`) landed with it.

- [ ] Close the per-target leftovers in [widgets-checks-results.md](docs/widgets-checks-results.md): X11 rows
      (AccessKit's AT-SPI adapter exposes no value for non-text nodes, active-descendant focus, date rows), Android rows
      (labels in hints, unnamed calendar days and presets, date rows), Firefox locally, Wayland, Windows and iOS from CI.

**Gate 8** (0.3.1): every widget works by keyboard, touch, mouse and screen reader on every target
([widgets-checks.md](docs/widgets-checks.md)). Owner checks: screen readers by ear, real devices, notarization.

## Releases and the API rule

Releases go out on crates.io whenever `main` is green and holds something new; every gate that passes ships one. Every
release: CI green on all six targets, `NOTICE` and `third_party/flutter/PORTED.md` current, crate licence fields
right, no GPL editor code, a `CHANGELOG.md` entry.

From 0.4.0 the **API rule** applies (owner decision, 2026-12-02):

- Apps and plugin crates depend on the facade `parallax` only: one version pins a tested set of the GPUI fork,
  widgets, motion, platform and backends. They never name `parallax-gpui*` or the inner crates.
- **Tier A**, Parallax's own API (widgets, theme, motion, behaviour table, entry points, plugin traits), stays
  source-compatible within a line, checked by `cargo-semver-checks` in CI; it changes through `#[deprecated]` shims
  that live at least two lines.
- **Tier B**, GPUI, is re-exported as `parallax::gpui`, not wrapped.
- Any breaking change, from any source (our crates, fork patches or a GPUI sync), opens the next 0.N line, with a
  migration guide. Patch releases only add or fix. A breaking line opens at most every 6–8 weeks.
- Fixes for the current line ship from a `release/0.N` branch while `main` holds the next breaking work.
- 1.0 waits for a stable upstream `gpui`.

## Next

Each wave starts with its parity audit and freezes its scope (wave rules: [AGENTS.md](AGENTS.md), Workflow).

### Wave 20: API stability and the plugin template (0.4.0)

One facade crate, honest semver underneath, and the plugin template Wave 21 builds on. Plan:
`drafts/plans/w20-api-stability.md`.

- [ ] Gate 8's leftovers above, so 0.4.0 also closes Gate 8.
- [ ] Facade: `parallax::gpui` and short module names (`widgets`, `motion`, `platform`, `ext`), a prelude,
      `test-support` pass-through and target-gated backend re-exports; examples depend on `parallax` only; a CI check
      that no app or plugin depends on `parallax-gpui*` directly.
- [ ] A fork patch so GPUI's macros (`actions!`, `#[derive(IntoElement)]`) also accept `parallax` as their facade path.
- [ ] `cargo-semver-checks` in CI on the facade, widgets, motion, platform and ext (backends on their targets);
      `sync-upstream.sh` prints whether a GPUI sync is a patch release or the next line.
- [ ] Public-API snapshots (`api/*.txt`) reviewed with every change.
- [ ] Surface audit: `#[non_exhaustive]` plus constructors where variants or fields will grow, internals hidden.
- [ ] Policy docs: API stability (tiers, versioning, deprecation), a compatibility table (line → fork version, Zed
      commit, toolchain, minimum OS), a migration-guide template.
- [ ] Plugin template: `cargo parallax new --plugin` (lib, example app, CI on every target with semver checks), plugin
      native code (Java, Swift, manifest and plist fragments) declared in `[package.metadata.parallax]`,
      `docs/plugins.md`.
- [ ] Optional: `cargo parallax migrate` with a rename table per line.

**API gate** (0.4.0): semver checks run in CI, every example and the plugin template build against `parallax` alone,
and a breaking change fails CI unless it opens the next line.

### Wave 21: Phase 9, real OS UI as the plugin crate `parallax-native-ui` (0.4.x)

The first plugin crate, built on Wave 20's template: UI the OS draws itself, one async call per item, the same on
every OS, falling back to the `parallax-widgets` widget where an OS has none. Upstream GPUI's `prompt`,
`prompt_for_paths` and `set_menus` first. Sources: React Native core (`RCTAlertController.mm`,
`RCTActionSheetManager.mm`, `DialogModule.kt`, `ShareModule.kt`), `react-native-datetimepicker`, `react-native-menu`,
Expo modules, `react-native-macos` and `react-native-windows` (all MIT); `muda` and `rfd` on desktop;
xdg-desktop-portal through `ashpd` on Linux. Parity table and lanes: `drafts/plans/w21-phase9-parity.md`,
`drafts/plans/w21-phase9-plan.md`.

Owner decisions (2026-12-02): the crate is `parallax-native-ui`; Android shares files through AOSP's `FileProvider`,
ported rather than an androidx dependency; plugin native code is declared in `[package.metadata.parallax]`; share on
Linux and Firefox falls back to Copy plus Email; a basic `ColorPicker` goes into `parallax-widgets` as the Android and
Linux colour fallback.

- [ ] Menus and context menus.
- [ ] Alerts and action sheets.
- [ ] Date and time pickers.
- [ ] Share; file, image and colour pickers.
- [ ] Every item on iOS, Android, macOS 27, Windows 11, Linux and the web.
- [ ] Fork patches: a prompt fallback used only where the platform has no native prompt; file-type filters on path
      prompts; iOS alert, document picker and menu builder.

Later plugins, not this phase: notifications, permissions, biometrics, camera capture, rich clipboard, secure storage,
OAuth sessions, print, mail, in-app review, tray icon.

**Gate 9** (0.4.x): each item opens the OS's own UI, or the fallback widget, on every target.

### Wave 22 onwards: Phase 10, OS style presets

Each OS's look as theme data over the widgets, drawn by GPUI, one or two looks per release: iOS 27, Android (latest
Material), macOS 27, Windows 11, Linux (GNOME libadwaita). Built on `parallax-widgets` and `parallax-motion`, not
from scratch: any gap a preset finds is fixed in those crates (owner decision, 2026-12-02). Crate and preset names stay
neutral (no Apple, Google or Microsoft marks).

- [ ] One material shader for glass, frosted and blur looks: read what is behind, shrink and blur (dual Kawase), raise
      saturation and tint, add grain, optionally bend the edges and add a rim highlight. Each OS look is a row of
      parameters, not its own shader. Written once per GPUI shader language (Metal, WGSL, HLSL) in one backdrop
      renderer patch. Source: the owner's own unified glass shader, translated to Rust and GPUI's shader languages
      (owner, 2026-12-02); KWin's blur is GPL, reference only; `expo-blur` and `callstack/liquid-glass` (MIT) give
      each OS's blur values.
- [ ] A user shader and material hook in the same renderer patch, so apps apply their own shaders to a widget's parts
      (GPUI has no per-element shader hook).
- [ ] Fallback tiers (full glass, blur only, solid tint), chosen by GPU tier and the OS reduce-transparency setting.
- [ ] Window backdrops stay with the OS (upstream `WindowBackgroundAppearance::Blurred`, `MicaBackdrop`,
      `MicaAltBackdrop`).
- [ ] Live system colours and dark mode, from React Native's `PlatformColor` / `DynamicColorIOS`
      (`ColorPropConverter.kt`, `RCTConvert`) and `RCTAppearance.mm` / `AppearanceModule.kt`.
- [ ] HDR: float16 surfaces with EDR on Apple, extended sRGB / HDR10 on wgpu and Windows, HDR images and colours
      beyond white; NativeView stays the route for HDR video (owner decision, 2026-12-02).
- [ ] Presets: iOS 27, Android, macOS 27, Windows 11, Linux.

**Gate 10:** each preset matches its OS's reference screenshots for the widgets in light and dark mode.

### Phase 11: add-on UI crates

Larger ready-made UI as separate, optional plugin crates on the facade, one or two per release, each built on
`parallax-widgets`' theme, styling and accessibility. `parallax-widgets` stays the everyday building blocks. Port
before write: GPUI Kit's `crates/component` has most of them (Apache-2.0); Zed's editor is GPL and never copied.

- [ ] Rich text and markdown: rendering, links, selection; HTML subset.
- [ ] Code editor: syntax highlighting, gutter, multiple cursors, find and replace (from GPUI Kit's input editor).
- [ ] Charts: line, bar, area, pie, with axes, hover and screen-reader data tables.
- [ ] Data table: sorting, column resize, virtualized rows, selection, keyboard grid navigation.
- [ ] Dockable, resizable panels: splits, tabs, drag to dock, saved layouts.
- [ ] Full colour picker.
- [ ] Command palette: fuzzy search over actions, recent items, key hints.

**Gate 11:** each crate works by keyboard, touch, mouse and screen reader on every target, like Gate 8.

### After Gate 10: maintenance mode

The core takes bug fixes, upstream syncs, new OS releases and hooks a plugin provably can't do without (owner
direction, 2026-12-02). New features ship as plugin crates on the facade.

## Open questions

- [ ] Is a touchscreen laptop available for desktop traces? Still none; synthetic injection only. macOS touch comes
      from the owner's iPad through Sidecar.
- [ ] Which patches to file upstream first (when upstreaming resumes).
- [ ] When `zed-industries/gpui` holds code, move `upstream/` to it. Same code as `gpui-pre`, so only the source changes.
- [ ] `gpui-pre` is published by one person. If its snapshots stop, fall back to vendoring Zed `crates/gpui*` with a
      generated manifest ([vendor-zed.md](docs/vendor-zed.md)).
- [ ] Will Zed accept patches whose code is BSD-3 (Flutter-derived) into an Apache-2.0 crate? Paused with
      upstreaming; notes in `drafts/upstream/` (git-ignored).

## Upstream notes

Facts about upstream GPUI and Flutter that shaped this plan, and that every sync reads, live in
[docs/upstream-notes.md](docs/upstream-notes.md). Add a row there when upstream surprises you.
