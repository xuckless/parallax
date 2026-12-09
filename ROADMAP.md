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
| 8. Stylable widgets `parallax-widgets` (from GPUI Kit, WAI-ARIA, Flutter, React Aria), checked by keyboard, touch, mouse and screen reader on every target | [gate-8.md](docs/gate-8.md) | 0.4.0 = Gate 8 |
| API stability: one facade crate `parallax`, Tier A semver checks and API snapshots, policy docs, plugin template, tiered CI; GPUI synced to Zed `0ad6d70` | [api-stability.md](docs/api-stability.md), [gate-8.md](docs/gate-8.md#api-gate) | 0.4.0 (API gate) |
| 9. Real OS UI as the plugin crate `parallax-native-ui`: menus, alerts, action sheets, date, share, file, image and colour pickers, the OS's own UI or a widget fallback on every target; `ColorPicker`; fork patches for path filters, the iOS alert, document picker and menu builder | [gate-9.md](docs/gate-9.md) | 0.4.1 = Gate 9 |

Gates were checked on emulators, simulators, headless browsers and CI; the owner's device and screen-reader runs are
recorded as owed in each gate doc. What these phases left open on purpose: [known-gaps.md](docs/known-gaps.md).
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

## Next

Each wave starts with its parity audit and freezes its scope (wave rules: [AGENTS.md](AGENTS.md), Workflow).

### First: touch does nothing on the first tap, and drags don't reach the elastic widgets

Found on the homepage islands on a phone (owner, 2026-12-08). It was to ship on its own, before the buildout below, as a
patch release (0.6.3), and covers every affected widget (owner decision, 2026-12-08). 0.6.3 was never published: it is
folded into 0.7.0 with the buildout (owner decision, 2026-12-08).

- [x] **A. A tap needs two touches.** A touch `Tap` sends its synthesized `MouseDownEvent` and `MouseUpEvent` one
      after the other against the same rendered frame ([window.rs](upstream/gpui/src/window.rs),
      `RecognizedTouchGesture::Tap`). The elastic widgets add their `MouseUpEvent` (and `MouseMoveEvent`) listener only
      on the frame after they become held, so the first tap's up is lost and the widget stays held until a second tap.
      A mouse hides it, because a frame paints between down and up. Affected: slider and switch
      (`crates/widgets/src/{slider,switch}/elastic.rs`), button, toast, checkbox, radio and segmented
      ([choice_kit.rs](crates/widgets/src/choice_kit.rs)), carousel ([containers/kit.rs](crates/widgets/src/containers/kit.rs)).
      Fix: register the up listener every frame and let the model ignore an up it isn't holding for.
- [x] **B. Touch drags never reach the elastic widgets.** On the web, touch pointers become `TouchEvent`s only; past
      touch slop GPUI's recognizer turns them into a `TouchDragEvent` (only for an element that called
      `compete_for_touch_drag`) or a scroll. The old slider used `touch_drag_layer`
      ([slider.rs](crates/widgets/src/slider.rs)); `ElasticSlider`, `ElasticSwitch`, the carousel, the toast and the
      site glass (`guide/demos/src/showcase.rs`) do not, so a finger drag scrolls instead. Fix: every draggable
      elastic part competes for the touch drag, as the old slider did.
- [x] **C. Islands on the web.**
      - [islands.js](site/docs-gen/assets/islands.js) sets `touch-action: pan-y pinch-zoom` unless the island has
        `touch="demo"`. No homepage island has it, so a slightly diagonal drag (the glass lens needs both axes) is
        taken by the browser for scrolling, and the canvas gets `pointercancel`. Fix: every homepage island gets
        `touch="demo"`; the page scrolls from outside the islands (owner decision, 2026-12-08).
      - The homepage Motion demo picker (`site/home/src/parallax/site.tsx`) reacts to hover and focus only, with no
        click or tap handler. Fix: keep hover, add tap and click to pick (owner decision, 2026-12-08).
      - Islands open unfocused (`guide/demos/src/host.rs`). Patch 0166 updates the focus registry on `pointerdown`
        but delays `refresh_status()`, so `is_window_active()` is still false during that first `pointerdown`.

### Then: the layout and app-shell buildout

The next direction (owner, 2026-12-08): what makes a screen look right without app code doing it by hand. Today a
window has no layout shell, widgets hardcode widths, spacing is raw pixels, and one switch costs two entities,
an observe and a subscribe. Each pillar ports a named permissive source and extends what Parallax already has. Built in
three tiers, in this order. It lands in `parallax-widgets` and the facade, not a plugin (owner decision, 2026-12-08;
[AGENTS.md](AGENTS.md), Decisions).

**Tier 1**

- [x] **SizeClass** (moved up from #5, owner decision 2026-12-08): Compact, Medium, Expanded from the available width,
      one table (Flutter `flutter_adaptive_scaffold`: 600 / 840). #10, #4 and #5 read it.
- [x] **Context menu preview.** A long press lifts the element, blurs what is behind it and shows a preview with the
      menu under it (iOS Haptic Touch), drawn by GPUI in the generic `ContextMenu` on every target (owner decision,
      2026-12-08).
- [x] **Tap the status bar to scroll to the top (iOS).** The nearest scroll view scrolls to its start. Port Flutter's
      status-bar tap handling (`FlutterViewController.mm`, hidden `scrollsToTop` scroll view).
- [x] **8. Value in, closure out.** `Switch::new("big", self.big).on_change(…)`, `Slider::new("vol", self.volume)`,
      `Button::new("wave", "Say hello").on_click(…)`: the widget keeps its spring model internally with
      `window.use_keyed_state(id)`. An explicit `&Entity<*State>` stays available for programmatic control and harness
      recording. Source: Flutter's controlled widgets (`value` + `onChanged`). The touch fix above is not part of #8.
      Extended to every generic widget with a plain value: text field and search bar (`TextEditingController`
      semantics: the app's text lands when no IME composes), select, combobox, tabs, tab bar, menu, button group,
      carousel, date picker; the slider takes a range.
      The `parallax::app` entry point lands with the Scaffold in Tier 2 (owner decision, 2026-12-08).
- [x] **6. Semantic typography.** `Heading::display`, `Heading::h1..h3`, `Text::body`, `muted`, `caption`, `mono`,
      and `Prose`, which caps line length at about 65ch. They take the look's type scale, line height, text scale,
      tabular numerals and wrapping. On `TextTokens` / `Typeset`. Sources: Radix Themes scale (third_party/radix),
      Tailwind Typography (MIT), Flutter `TextTheme`.
- [x] **7. Spacing tokens.** `Space::{Inline, Tight, Related, Group, Section, Page}` from `ElasticBase`'s base numbers
      (u = 2, T = 44, φ), scaled by density: compact for a mouse, roomier for touch. Inner padding always smaller than
      outer gaps, every edge on whole device pixels. Density is chosen once per device at start (touch screen or
      fine pointer), from a visible table row, so a hybrid laptop never reflows on a mouse ↔ touch switch (owner
      decision, 2026-12-08). Source: Flutter `VisualDensity`.
- [x] **11. Layout motion between siblings.** `.animated_layout()` on plain elements and lists (on `VStack` too: a stack is a
      `ParentElement`), so siblings spring to their new places when a banner closes, an expander opens or a row
      moves; an app bar title that collapses as you scroll. On `parallax-motion`'s `implicit.rs` (Reanimated layout presets, `AnimatedSize`) and patch 0096. Source:
      Flutter `flexible_space_bar.dart`.
- [x] **10. Adaptive overlays.** One (size class × pointer device) → presentation table: a popover for a precise
      pointer on a wide window, a sheet on touch on a compact one, or `Native`: filled by `parallax-native-ui` when the
      app uses it (widgets can't depend on the plugin), a sheet otherwise (owner decision, 2026-12-08). Wired into
      Select, Combobox and DropdownMenu, and the generic select, combobox and menu (their sheet keeps the generic
      list). On
      `dialog.rs`'s `Presentation::Sheet` and the date picker's `PickerPresentation`. Source: React Spectrum
      overlays (Tray versus Popover).

**Tier 2**

- [x] **2. Fluid controls.** Each widget either hugs its content (button, badge, avatar, segmented control, a bare
      switch) or fills its column (slider, text field, banner, card, a switch with `.label()`, which becomes a
      full-width row, owner decision 2026-12-08), with a minimum width and an opt-in
      `.max_w(…)`. No `.w(px(300.))` in widgets, no width arithmetic in app code. Shrink guards built in (`min_w_0` on
      text, `flex_none` on icons), so long labels wrap or truncate. Shared first baseline across labels, inputs,
      buttons and values. Sources: Capsize (MIT) for the text-box trim, Taffy `AlignItems::Baseline`.
- [x] **3. Container-owned spacing.** Leaf widgets have no outer margin. `VStack` / `HStack` (gap token, cross
      alignment, `min_h_0` / `min_w_0` set so a scroll view or virtual list inside a stack scrolls), `Cluster`
      (wrapping row of chips and buttons), `Section` (title, description and body gaps as data, first and last edges
      trimmed), `Split`, `Spacer`, `Divider` (one device pixel). Sources: Braid (MIT) Stack / Inline / ContentBlock,
      Flutter `Wrap`, gpui-component `Resizable` for `Split`.
- [x] **9. Surface depth.** Inside a card, sheet, popover or sidebar, the surface steps a tier, and controls, borders
      and muted text resolve against the surface they sit on. The tier is passed down as a value, no patch and no state
      on `Window` (owner decision, 2026-12-08). Sources: Material 3 surface-container tones
      (material-color-utilities, Apache-2.0), Apple's base versus elevated colours.
- [x] **4. Form and FormRow.** `FormRow::new("Email", TextField::…)` with help and error slots. Wide: labels in a
      shared left column. Compact: labels above controls, with no width branches in app code. On the widgets' invalid
      and required states and patches 0108 / 0109. Sources: gpui-component Form / Field, React Aria Form, SwiftUI
      `LabeledContent`.
- [x] **1. Scaffold.** Paints the theme's ground and sets base text; insets for safe areas, notches, status bars,
      home indicator, macOS traffic lights and client-side title bars (with drag regions); keyboard avoidance and
      tap-outside to dismiss on touch; a body that scrolls by default with platform scrollbars and overscroll, and
      `.fixed()` for full-height layouts (`NavigationShell` and `Split` bodies are fixed; owner decision, 2026-12-08); slots for the app bar,
      bottom bar or tab bar, drawer and toasts. On [root.rs](crates/widgets/src/root.rs), `scroll_view.rs`, patch 0111
      and the existing insets. Sources: Flutter `scaffold.dart` and `safe_area.dart` (`resizeToAvoidBottomInset`),
      gpui-component `TitleBar` / `window_border.rs`. Lands with `parallax::app("Hello", Hello::new)`: initializes
      widgets, picks the look, loads a small fallback UI font on the web, mounts the Scaffold.

- [x] **Edge swipe opens the drawer**, with the Scaffold's drawer slot. Source: Flutter `DrawerController` (drag
      edge width, fling velocity).
- [x] **Pinch to zoom**: a `ZoomView` on the existing pinch recognizer (scale, pan, double tap to zoom). Source:
      Flutter `InteractiveViewer`.

**Tier 3**

- [x] **5. AutoGrid and NavigationShell.** `AutoGrid::min_col(px(240.))`: columns = `floor((W + gap) / (min + gap))`,
      at least one, laid out with GPUI's own grid (`grid_cols`), CSS `repeat(auto-fit, minmax(…))` in one call.
      `SizeClass` (Tier 1) drives `NavigationShell`: one route table shown as a tab bar, a rail or a drawer. Sources:
      the CSS Grid auto-fit formula, Flutter `flutter_adaptive_scaffold`.
- [x] **12. In-app layout inspector.** A debug-build overlay, toggled by Ctrl/Cmd+Shift+I, Alt+Shift+I on the web
      (the browser keeps its DevTools key; owner decision, 2026-12-08), from the widget harness's painters: padding, gaps,
      baselines, touch targets under 44 px, contrast under 4.5:1, flex overflow culprits, live on any window. Sources:
      `crates/widget-harness`, GPUI's hitbox picking, Flutter `debugPaintSizeEnabled` and its accessibility
      guideline checks.

Deferred until after Tier 3 (owner decision, 2026-12-08): **drag and drop between apps** (long press and drag into
another app on iPad and Android split screen); needs each OS's drag API and fork patches.

**Gate:** a ten-line `parallax::app` window looks right, scrolls, and reflows on phone, tablet and desktop widths,
passed by the owner by eye. **Passed 2026-12-08** (owner, by eye; shipped in 0.7.0).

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

Later plugins (after Phase 9, on the facade like `parallax-native-ui`): notifications, permissions, biometrics,
camera capture, rich clipboard, secure storage, OAuth sessions, print, mail, in-app review, tray icon.

## Open questions

- [ ] Is a touchscreen laptop available for desktop traces? Still none; synthetic injection only. macOS touch comes
      from the owner's iPad through Sidecar.
- [ ] Which patches to file upstream first (when upstreaming resumes).
- [ ] Move `upstream/` to `zed-industries/gpui` (pinned 322df1c, 2026-12-09; branch `upstream/official-gpui`, under
      review; tick at merge). The gpui-pre fallback (`vendor-zed.py`) went with it.
- [ ] Fork versions of GPUI main snapshots (`0.3.1-parallax.0.gpui.…`) sort below the published `0.3.16-parallax.8`
      until GPUI's own version passes 0.3.16 ([gpui-fork-versions.md](docs/gpui-fork-versions.md)); exact pins keep
      resolution right. Keep the scheme, or pick one that sorts above?
- [ ] Which repository holds the GPUI fork's `parallax` branch (`scripts/sync-fork.sh` names `xuckless/gpui`, which
      does not exist yet; `xuckless/zed`'s branch is on Zed's monorepo)?
- [ ] `cargo parallax migrate` with a rename table per line (optional in Wave 20, not built): worth it before 0.5?
- [ ] Will Zed accept patches whose code is BSD-3 (Flutter-derived) into an Apache-2.0 crate? Paused with
      upstreaming; notes in `drafts/upstream/` (git-ignored).

## Upstream notes

Facts about upstream GPUI and Flutter that shaped this plan, and that every sync reads, live in
[docs/upstream-notes.md](docs/upstream-notes.md). Add a row there when upstream surprises you.
