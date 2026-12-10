# ROADMAP

Parallax runs one GPUI app on Android, iOS, the web and touch-capable desktops, with each platform's touch, scroll,
text-input and accessibility behaviour ported from Flutter and other proven code, on our patched GPUI fork
(`parallax-gpui*`, built from [`zed-industries/gpui`](https://github.com/zed-industries/gpui)). Rules and settled
decisions: [AGENTS.md](AGENTS.md). This file holds what is still open; what shipped is in [CHANGELOG.md](CHANGELOG.md)
and the gate docs below. Tick a box only when its work is merged and verified, then move it to Done.

## Done

| Phase | Gate evidence | Release |
|---|---|---|
| 0. Foundation: vendored upstream GPUI, patch scripts, six-target CI, gap audit, Flutter oracle inventory | [gap-audit.md](docs/audits/gap-audit.md), [oracle-inventory.md](docs/audits/oracle-inventory.md), [ci.md](docs/ci.md) | — |
| 1. Android on Flutter's ported embedding: surface, touch, keys, fonts, emoji, text input, autofill, mouse | [gate-1.md](docs/gate-1.md) | 0.1.1 skeleton, 0.1.4 = Gate 1 |
| 2. Gestures, physics and the platform behaviour table, ported from Flutter; pinch, overscroll, haptics, traces | [traces.md](docs/traces.md) | 0.1.7 = Gate 2 |
| 3. Desktop touch and pen on Windows, Wayland, X11 and macOS, from winit | [traces-desktop.md](docs/traces-desktop.md) | 0.1.8 = Gate 3 |
| 4. Text input oracle and selection: Flutter's iOS and web tables, selection engine, OS settings, clipboard | [gate-4.md](docs/gate-4.md) | 0.1.9 = Gate 4 |
| NativeView: OS-native views under GPUI with zero GPUI frames, on every target but X11 | [native-view-gate.md](docs/native-view-gate.md) | 0.1.10 |
| 5. Tooling and docs: `cargo parallax` run and build on every target, release signing, getting started | [gate-5.md](docs/gate-5.md) | 0.1.11 = Gate 5 |
| Upstream sync to Zed `ec7624f` (Rust 1.100) | [upstream.md](docs/upstream.md) | 0.1.12 |
| 6. Accessibility: AccessKit adapters on every target, web semantics DOM, native views in the tree, text scale | [gate-6.md](docs/gate-6.md) | 0.2.0 = Gate 6 |
| 7. Motion library `parallax-motion`: curves, retargetable values, drivers, chains, navigator, page transitions | [gate-7.md](docs/gate-7.md) | 0.3.0 = Gate 7 |
| 8. Stylable widgets `parallax-widgets` (from GPUI Kit, WAI-ARIA, Flutter, React Aria), checked by keyboard, touch, mouse and screen reader on every target | [gate-8.md](docs/gate-8.md) | 0.4.0 = Gate 8 |
| API stability: one facade crate `parallax`, Tier A semver checks and API snapshots, policy docs, plugin template, tiered CI; GPUI synced to Zed `0ad6d70` | [api-stability.md](docs/api-stability.md), [gate-8.md](docs/gate-8.md#api-gate) | 0.4.0 (API gate) |
| 9. Real OS UI as the plugin crate `parallax-native-ui`: menus, alerts, action sheets, date, share, file, image and colour pickers, the OS's own UI or a widget fallback on every target; `ColorPicker`; fork patches for path filters, the iOS alert, document picker and menu builder | [gate-9.md](docs/gate-9.md) | 0.4.1 = Gate 9 |
| 10. OS looks as the plugin `parallax-presets` (Matter, liquid27, laptop-liquid27, Doors11, Donux), backdrop materials and glass, user material shaders, continuous corners, HDR output and images, live system colours | [presets.md](docs/presets.md), [material.md](docs/material.md), [hdr.md](docs/hdr.md); Gate 10 still open (below) | 0.6.0 |
| 3D plugin `parallax-3d`: wgpu in a native-view hole on every target but X11 | [plugin-3d.md](docs/plugin-3d.md) | 0.6.1 |
| Layout and app shell: touch first-tap and drag fixes, `parallax::app` / `app_fixed`, Scaffold, SizeClass, spacing and typography tokens, fluid controls, stacks, Section, Form, surface depth, adaptive overlays, AutoGrid, NavigationShell, layout motion, context-menu preview, drawer edge swipe, ZoomView, layout inspector, Lucide icons | [facade-app.md](docs/facade-app.md), [widgets-layout.md](docs/widgets-layout.md), [inspector.md](docs/inspector.md); passed by the owner by eye, 2026-12-08 | 0.7.0 |
| GPUI from the official [`zed-industries/gpui`](https://github.com/zed-industries/gpui) (`322df1c`); gpui-pre dropped | [upstream.md](docs/upstream.md), [compatibility.md](docs/compatibility.md) | 0.7.1 |

Gates were checked on emulators, simulators, headless browsers and CI; the owner's device and screen-reader runs were
not run (each gate doc says which). What these phases left open on purpose: [known-gaps.md](docs/known-gaps.md).
Upstream facts they found: [upstream-notes.md](docs/upstream-notes.md).

## Releases and the API rule

Releases go out on crates.io whenever `main` is green and holds something new; every gate that passes ships one. Every
release: CI green on all six targets, `NOTICE` and `third_party/flutter/PORTED.md` current, crate licence fields
right, no GPL editor code, a `CHANGELOG.md` entry. The steps: [releasing.md](docs/releasing.md).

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

## Open

New features ship as plugin crates on the facade; the core takes bug fixes, upstream syncs, new OS releases and hooks a
plugin provably can't do without ([AGENTS.md](AGENTS.md), Decisions). Each wave starts with its parity audit and
freezes its scope (AGENTS.md, Workflow).

### Gate 10: each OS look matches its OS

The looks shipped in 0.6.0; the gate is not passed. Measured gaps per look are listed in each look's doc
([presets-matter.md](docs/presets-matter.md), [presets-donux.md](docs/presets-donux.md),
[presets-liquid27.md](docs/presets-liquid27.md), [presets-laptop-liquid27.md](docs/presets-laptop-liquid27.md),
[presets-doors11.md](docs/presets-doors11.md)); how they are checked: [presets-checks.md](docs/presets-checks.md).

- [ ] Each preset matches its OS's reference screenshots for the widgets in light and dark mode ([refapps.md](docs/refapps.md)).
- [ ] Windows 11 parity against WinUI 3 (waits for the owner's go on a Windows evaluation VM).

### Plugins

- [ ] 3D: render offscreen with wgpu and hand the texture to GPUI's scene through a small external-texture fork patch,
      so glass and UI draw over the 3D (after the native-view hole that shipped in 0.6.1; [plugin-3d.md](docs/plugin-3d.md)).
- [ ] Drag and drop between apps (long press and drag into another app on iPad and Android split screen); needs each
      OS's drag API and fork patches (deferred by the owner, 2026-12-08).
- [ ] Later plugins on the facade, like `parallax-native-ui`: notifications, permissions, biometrics, camera capture,
      rich clipboard, secure storage, OAuth sessions, print, mail, in-app review, tray icon.

### Phase 11: add-on UI crates

Larger ready-made UI as separate, optional plugin crates on the facade, each built on `parallax-widgets`' theme,
styling and accessibility. Port before write: GPUI Kit's `crates/component` has most of them (Apache-2.0); Zed's
editor is GPL and never copied.

- [ ] Rich text and markdown: rendering, links, selection; HTML subset.
- [ ] Code editor: syntax highlighting, gutter, multiple cursors, find and replace (from GPUI Kit's input editor).
- [ ] Charts: line, bar, area, pie, with axes, hover and screen-reader data tables.
- [ ] Data table: sorting, column resize, virtualized rows, selection, keyboard grid navigation.
- [ ] Dockable, resizable panels: splits, tabs, drag to dock, saved layouts.
- [ ] Full colour picker.
- [ ] Command palette: fuzzy search over actions, recent items, key hints.

**Gate 11:** each crate works by keyboard, touch, mouse and screen reader on every target, like Gate 8.

### Known product issues

- [ ] Android sheet close and combobox stall on CI's software GPU ([known-flaky.md](docs/known-flaky.md)).

## Open questions

- [ ] Is a touchscreen laptop available for desktop traces? Still none; synthetic injection only. macOS touch comes
      from the owner's iPad through Sidecar.
- [ ] Upstreaming to `zed-industries/gpui`: when, and which patches first. Paused for an owner discussion; GPUI's
      CONTRIBUTING wants PRs written and opened by a person (AGENTS.md, patch rule 14).
- [ ] Will GPUI accept patches whose code is BSD-3 (Flutter-derived) into an Apache-2.0 crate? Paused with
      upstreaming; notes in `drafts/upstream/` (git-ignored).
- [ ] AccessKit and wgpu: 0.7.1 keeps AccessKit 0.25 and wgpu 30 through fork patches `0000-accesskit-0.25` and
      `0000-wgpu-30` while official GPUI pins older ones; dropping them to follow upstream is breaking (0.8).
- [ ] `cargo parallax migrate` with a rename table per line (not built): worth it before a breaking line?

Answered: the GPUI fork lives at [`xuckless/gpui`](https://github.com/xuckless/gpui) (owner, 2026-12-09); fork
versions keep their scheme, though main snapshots sort below `0.3.16-parallax.8` until GPUI's own version passes 0.3.16
([gpui-fork-versions.md](docs/gpui-fork-versions.md); exact pins keep resolution right).

## Upstream notes

Facts about upstream GPUI and Flutter that shaped this plan, and that every sync reads, live in
[docs/upstream-notes.md](docs/upstream-notes.md). Add a row there when upstream surprises you.
