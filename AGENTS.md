# AGENTS.md

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Rules for any agent (or human) working in this repo. Read this first, then `ROADMAP.md`.

## What Parallax is

Parallax takes GPUI to Android, touchscreen desktops and the web, Flutter-style: the same GPUI app runs on
desktop, iOS, Android and browsers. It ships as add-on crates on top of our patched GPUI fork (`parallax-gpui*`,
patch rule 11). Its working rule: **port before write** — copy proven code (upstream GPUI, Flutter, mature crates such as
winit) near-verbatim and write only the glue that joins the pieces.

Upstream GPUI already covers a lot. Parallax fills only the gaps:

| Area | Upstream GPUI has | Parallax adds |
|---|---|---|
| iOS | `gpui_platform_ios` (UIKit, Metal, CoreText, text input, safe area) | Nothing new. Patches only for gaps found. |
| Touch + gestures | `TouchEvent`, `gestures.rs` (tap→mouse, long press, pan, drag), `ScrollPhysics`, `SpringConfig` | Flutter's velocity tracker, scroll simulations, recognizer tuning, scale (pinch) and overscroll maths, ported into the fork; one platform behaviour table |
| Web | `gpui_platform_web` (WebGPU/WebGL2, touch, IME mirror) | `parallax-web`: semantics DOM for screen readers, other gaps |
| Android | Nothing | `parallax-android`: whole backend, built on Flutter's ported Android embedding |
| Desktop touch | Nothing on Windows, Linux, macOS | Patches feeding `TouchEvent` from each OS |
| Accessibility | AccessKit tree in core; macOS, Windows and Linux adapters | Android adapter, iOS adapter (`parallax-ios`), web semantics DOM, gaps elsewhere |
| Native views | macOS only | Native views under GPUI on Wayland, Windows, iOS, Android and the web (patches plus backend code) |
| Motion | Animation element, `SpringConfig` | `parallax-motion`: retargetable values, drivers, chains, page stack and per-platform transitions |
| Widgets | Nothing | `parallax-widgets`: stylable everyday widgets, theme as data; OS looks as presets over them |
| Tooling | Nothing for mobile builds | `cargo-parallax` CLI, plugin template |

Upstream's text-scale hook (`Platform::text_scale_factor`, Zed ec7624f) is filled by upstream on Linux and by Parallax
on Android, iOS and the web. Re-check this table against upstream at every sync. Upstream moves fast; never assume a gap is still a gap.

## Flutter is the second source of truth

Flutter has spent a decade fixing touch, text input, IME and accessibility bugs on every platform. Parallax
does not reinvent that. It ports Flutter's work, credits it, and keeps tracking it.

| Flutter asset | How Parallax uses it |
|---|---|
| Android embedding, self-contained files (Java): `InputConnectionAdaptor`, `ListenableEditingState`, `TextEditingDelta`, `FlutterTextUtils`, `AndroidTouchProcessor`, `MotionEventTracker`, `KeyboardManager` (plus the input parts of `TextInputPlugin`) | **Ported as Java**, near-verbatim, in `crates/android/java/`. `MethodChannel` calls become JNI calls into Rust. |
| Android embedding, engine-bound files: `FlutterActivity`, `FlutterView`, `FlutterSurfaceView` | **Reference only.** Parallax writes its own small Activity and View, reading Flutter's for lifecycle, surface and inset handling. |
| iOS text input (`FlutterTextInputPlugin.mm` and its tests) | **Test oracle.** Its test cases become table-driven tests against upstream `gpui_platform_ios`; failures get Flutter's fix as a patch to our fork. |
| Web text editing (`text_editing.dart`: per-browser strategies) | Test oracle for upstream `gpui_platform_web`; fixes as patches or in `parallax-web`. |
| Framework algorithms (`velocity_tracker.dart`, `lsq_solver.dart`, `scroll_physics.dart`, `scroll_simulation.dart`, `friction_simulation.dart`, `scale.dart`, `overscroll_indicator.dart`, `constants.dart`) | Tests first run against upstream `gestures.rs` / `ScrollPhysics` / `SpringConfig`; where upstream fails or lacks the feature, Flutter's code is ported into the fork. Upstream's spring passed Flutter's cases, so it stays. |
| Platform behaviour (`TargetPlatform` defaults, selection handles, magnifier, text toolbar, haptics, touch-target minimums) | Ported as behaviour plus one target → behaviour table. No Material or Cupertino widgets: `parallax-widgets` has no fixed look, and the OS style presets draw each OS's look as theme data over them (owner decision, 2026-11-27). |
| Accessibility (`AccessibilityBridge.java`, `SemanticsObject.mm`) | Oracle only. Adapters come from AccessKit (`accesskit_android`, others). |

Rules for ported code:

1. **Upstream GPUI first, Flutter second.** Never build a parallel system next to upstream's. Flutter fixes go in as patches to our fork (filing upstream is paused, patch rule 14).
2. **Port, don't paraphrase.** Java stays Java with Flutter's structure, names and comments, so later Flutter fixes can be diffed in. Code translated to Rust keeps Flutter's names, constants and comments (see rule 9).
3. **Header on every ported file:** `Ported from flutter/flutter <path> @ <commit>. Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.`
4. **Ledger:** add a row to `third_party/flutter/PORTED.md` for every ported file or test table.
5. **Licenses:** a crate with ported code declares `license = "Apache-2.0 AND BSD-3-Clause"` and ships `LICENSE-FLUTTER`
   (fork crates: a row of the `ported` table in `scripts/fork-crates.sh`). Keep `NOTICE` current.
6. **Ported tests are the spec.** A Flutter test case that encodes a bug fix becomes a named row in a Parallax test table, with the Flutter test name in the row.
7. **Naming:** "ports code from Flutter" is fine. Never use "Flutter" or Google marks in a crate or product name.
8. **Pinned Flutter stable tag:** recorded in `third_party/flutter/PORTED.md`. Track stable release tags, never master. When a new stable tag ships, diff every ledger row and port the fixes.
9. **Caveman Code applies to Rust translations.** Flutter's state becomes explicit enums and its rules become tables, with behaviour identical (its ported tests prove it). Ported Java is exempt; don't restyle it.
10. **Ledger records what was dropped.** A ported file that leaves parts of Flutter's original out (engine, plugin or channel code) lists them in its ledger row.
11. **Other permissive sources** (MIT, BSD, Apache-2.0, ISC, Zlib: React Native, gpui-component, winit and the like) are
    ported the same way: a header naming the source file and commit, a `NOTICE` credit, the licence file, and the term in
    the crate's licence expression. Never skip a port to avoid another credit. Copyleft code (GPL, LGPL, MPL) is reference
    only (owner decision, 2026-11-27).

## Decisions (settled, do not reopen without the owner)

| Topic | Decision |
|---|---|
| Published GPUI | Our patched GPUI fork, published as `parallax-gpui*` crates; all Parallax crates depend on it (patch rule 11). Rebuilt from upstream + patches at each sync; patches upstream fixed are dropped. |
| Upstream source | Official [`zed-industries/gpui`](https://github.com/zed-industries/gpui), pinned to one commit (`upstream/UPSTREAM`): Zed's GPUI with its history, standalone-buildable, iOS and web included (from 2026-12-09; before that the `gpui-pre-*` snapshot crates). Not `gpui-ce`: it has no iOS and is diverging from Zed. |
| Upstream handling | `upstream/` is a pristine copy (the pinned commit's crates, packaged by `scripts/sync-upstream.sh`), never hand-edited. `patches/*.patch` are applied by script into `build/gpui-patched/`, which `scripts/fork-crates.sh` turns into the `parallax-gpui*` fork crates in `build/parallax-gpui/` (both generated, git-ignored). Parallax crates depend on the fork crates, published to crates.io as `parallax-gpui*`; for local builds the workspace points at `build/parallax-gpui/` via `[patch]`. Upstream filing (against `zed-industries/gpui`) is paused (patch rule 14). |
| Sync cadence | Every two weeks: move to the latest `zed-industries/gpui` main commit (or release). |
| Toolchain | Same `rust-toolchain.toml` channel and edition as upstream. Bump only when upstream bumps. |
| Renderer | iOS: upstream Metal (`gpui_platform_apple`). Android: `gpui_renderer_wgpu` on Vulkan, GL fallback; GL first on emulators. Web: upstream `gpui_platform_web`. Desktop: upstream renderers. No hand-written Vulkan or Metal backends. |
| Web threading | Single-threaded on stable: `gpui_platform` without its `multithreaded` feature on wasm32. Revisit when upstream threads work on stable. |
| Text | Upstream per platform: CoreText on Apple (macOS needs `gpui_platform`'s `font-kit` feature, set in the workspace), cosmic-text on Android, Linux and web. |
| Minimum OS | iOS 17. Android API 28 (Android 9). |
| Android glue | Own small Activity and View; Flutter's self-contained touch, keyboard and text-input files ported as Java; Rust over JNI. No GameActivity. |
| Android threading | GPUI runs on the Android main (UI) thread, like `gpui_platform_ios` on UIKit's. IME queries are answered synchronously. No second UI thread. |
| Flutter | Second source of truth: port its platform glue and behaviour, use its tests as the oracle for upstream (see below). Pinned commit in `third_party/flutter/PORTED.md`. |
| App build tooling | `cargo-parallax` CLI driven by a declarative `parallax.toml`. Generates Xcode/Gradle projects. |
| Touch → mouse | On by default (upstream behaviour) on every target, explicit opt-out per element (`.on_touch`, deepest wins). Every pointer event's device (mouse, touch, pen) and whether it was synthesized are queryable; see [pointer-source.md](docs/pointer-source.md). |
| Platform feel | One visible target → behaviour table ([behaviour.md](docs/behaviour.md)), Flutter's per-platform values (they win over GPUI's until upstream matures on touch). Applied automatically by every Parallax entry point (`parallax::run`, the facade's `android_main!`) before app code; apps override with `parallax::set_gesture_tuning(cx, …)`, which keeps the override across device touch slop changes. |
| Desktop touch | First-class and always compiled in. No `touch` cargo feature. Behaviour depends on pointer type at runtime, never on OS. |
| Gesture parity | Checked by replaying recorded touch traces (Android emulator, iOS simulator, browser until the owner has devices) through the gesture and physics test tables; outcomes must match on every platform. |
| iOS text input limit | Fixes go in as patches to `gpui_platform_ios` until they total about 800 lines (ported test tables don't count) (the "Zed rejects 3" trigger returns if upstreaming resumes). Past that, iOS text input moves into its own Parallax crate. |
| Releases | The API rule (owner decision, 2026-12-02; from 0.4.0): apps and plugin crates depend on the facade `parallax` only; Parallax's own API (Tier A) is source-compatible within a line (`cargo-semver-checks` in CI, `#[deprecated]` shims living at least two lines); GPUI is re-exported as `parallax::gpui`, not wrapped; any breaking change opens the next 0.N line, patch releases only add or fix; a breaking line opens at most every 6–8 weeks; fixes for the current line ship from `release/0.N`. Details: ROADMAP, Releases and the API rule; what counts as breaking, tiers and deprecation: [api-stability.md](docs/api-stability.md); line → fork, upstream commit, toolchain, minimum OS: [compatibility.md](docs/compatibility.md); plugins: [plugins.md](docs/plugins.md). |
| Accessibility | AccessKit adapters plus a web semantics DOM, native views in the tree (a placeholder node per view, or a graft of its own tree) on every target. AccessKit follows upstream's line (0.25 from the 0.7 line, owner decision 2026-12-08; official GPUI pins 0.24: 0.7.x and 0.8.x keep 0.25 through fork patch `0000-accesskit-0.25` so they don't break; a later line drops it to follow upstream again (owner decision 2026-12-10)); fixes newer than upstream's line are ported as named commits (ledger `third_party/accesskit/PORTED.md`). iOS: `accesskit_ios` ported to objc2 0.6 in `parallax-ios`, with a small hook patch to `gpui_platform_ios`. Web: Flutter's web engine semantics ported, turned on by Flutter's enabler, apps can force it. Desktop reading order: fork crates `parallax-accesskit-macos` / `-windows`. Text scale filled on Android, iOS and the web (owner decisions, 2026-11-28). |
| Motion | `parallax-motion`, on GPUI's own animation element and springs, never beside them; GPUI patches only for small hooks. A small page stack (Flutter's `Navigator` core) gives per-platform page transitions and back; apps may drive pages themselves (owner decisions, 2026-12-01). |
| Widgets | `parallax-widgets`: behaviour-only widgets ported from GPUI Kit's `gpui-base`, every look from a theme given as data. gpui-base's own motion, navigation and code editor are not ported (`parallax-motion` and the hello text field cover them) (owner decision, 2026-12-02). |
| Gesture oracle tests | Drive GPUI through its test platform (events in, gestures and scroll offsets out). Pure maths (velocity, simulations) is tested in-crate inside its port patch; `scripts/patch-test.sh` runs them. |
| Android fonts | Loaded on the main thread at startup. Measure; move off it only if startup exceeds the budget. |
| Android renderer startup | The wgpu renderer is created on the main thread (about 0.5 s on the emulator). Same rule as fonts: measure, move only if over budget. |
| Android emoji | Emoji glyphs are rasterized by Android itself (Canvas/Typeface over JNI) inside our Android text system and handed to GPUI's atlas, so every Android version draws its own colour emoji (COLRv1 included). |
| iOS text selection | Native `UITextInteraction` on iOS. Flutter's selection behaviour is ported for Android and touch desktops. |
| New features | Ship as plugin crates on the facade (`parallax-system` is the first). After Gate 10 the core takes only bug fixes, upstream syncs, OS-release support and hooks a plugin provably can't do without (owner direction, 2026-12-02). Exception: the layout and app-shell buildout landed in `parallax-widgets` and the facade (owner decision, 2026-12-08; shipped in 0.7.0); the plugin-only rule has resumed. |
| Errors | Typed errors, no panics in library code (see below). |
| Tests | Pure-logic unit tests plus example smoke runs (see below). |

## Repo layout

```
upstream/      pristine GPUI copy (zed-industries/gpui at the pinned commit), never hand-edited
patches/       numbered diffs against upstream (0001-….patch), applied in order; FORK_REVISION pins the fork version
build/         generated: gpui-patched/ (upstream + patches) and parallax-gpui/ (fork crates). Git-ignored. Never edit.
crates/
  parallax/    facade: re-exports GPUI + Parallax crates; `run` / `android_main!` entry points
  platform/    parallax-platform: target → platform table and the platform behaviour table
  android/     parallax-android: Platform + PlatformWindow for Android
    java/      Flutter's Android embedding, ported as Java
    java-tests/ Flutter's Android tests, ported (Robolectric)
  ios/         parallax-ios: accessibility on iOS (accesskit_ios ported to objc2 0.6)
  web/         parallax-web: gaps on top of gpui_platform_web (semantics DOM, …)
  ext/         parallax-ext: extension traits on GPUI elements, the text selection engine
  motion/      parallax-motion: motion library and page stack
  widgets/     parallax-widgets: stylable widgets, theme as data
  icons/       parallax-icons: Lucide icons, generated by icons-gen/ (dev-only)
  cli/         cargo-parallax: run and build on every target
  inlay-code-generator/   parallax-inlay-code-generator: inlay specs to Rust, Swift and Kotlin (`cargo parallax inlays`)
  a11y-table/  dev-only: checks an accessibility tree against an example's expected rows
  touch-inject/ dev-only: synthetic touch, pen and mouse input on Windows
  widget-harness/ dev-only: the generic widgets on a blueprint canvas (Linux desktop)
  shot-diff/   dev-only: screenshot measures for the OS-look checks
plugins/       plugin crates on the facade: system, looks (OS looks), 3d
examples/      built for every target: hello (the main app), hello-app (`parallax::app`), motion, widgets, native-view,
               plugin-hello (a sample plugin crate and its example app)
api/           public API snapshots, one per published crate (api-checks)
refapps/       the OS's own widget catalogues the looks are measured against
site/, guide/  the website (homepage, docs pages built from guide/) and its live demos
skills/        the agent skill, served as skill.md on the site
docs/          how the code works: one lean file per topic, indexed in docs/README.md
scripts/       upstream, patch, fork, Flutter, test and smoke tooling (see docs/)
drafts/        git-ignored, owner-only: upstream/ drafts (patch rule 13), plans/ for waves, owner-checks.md
third_party/
  flutter/     Flutter's LICENSE and PORTED.md (ledger of every ported file + pinned commit)
  <source>/    the same (licence + PORTED.md) for every other ported source: accesskit, gpui-kit, react-native, …
```

## Upstream and patch rules

1. **Upstream is read-only.** Never edit `upstream/` or `build/`. Change upstream only by adding a patch.
2. **Dependencies point one way.** Parallax depends on GPUI. GPUI never depends on Parallax.
3. **Add, don't modify.** New behaviour goes in a Parallax crate or an extension trait first. A patch needs a written reason why neither works.
4. **Patches are small and gated.** One concern each, about 200 lines max, behind a target `cfg` when the code is platform-specific. No feature flags for behaviour.
   Near-verbatim ports of proven code (Flutter, winit, other mature crates) are exempt from the size limit: one patch per port, whatever its size (owner decisions, 2026-11-26 and 2026-11-27).
   **Survive upstream syncs** (owner decision, 2026-11-27, from the upstream rehearsal): put new code in new files and keep
   the hooks into upstream files small; keep our own ids out of ranges upstream uses (Windows messages in `WM_APP + n`,
   never `WM_USER + n`; likewise for other id spaces). A weekly CI job applies every patch to GPUI's `main` and reports drift
   ([upstream.md](docs/upstream.md)).
5. **Each patch has a header:** what it changes, why, and the upstream PR link once filed.
6. **Upstream what you can.** Every patch is written so it could be filed upstream (filing is paused, see rule 14). When upstream merges it, delete it at the next sync.
7. **No editor code.** Never copy Zed's editor or text stack crates (GPL). Only Apache-licensed GPUI crates.
8. **Licenses.** Every vendored dependency keeps its license file. Flag anything not Apache-compatible before it lands. Keep `NOTICE` current.
9. **Naming.** "Parallax, built on GPUI". Never "Zed" or "GPUI" in a product name. One exception: our published
   GPUI fork crates are named `parallax-gpui*` (rule 11), so it is clear they are Parallax's build of GPUI.
10. **One patch, two layouts.** Patches are written against the vendored layout (one directory per package); `scripts/patch-paths.sh` translates them to `zed-industries/gpui`'s `crates/` layout for filing upstream.
11. **We publish our own GPUI fork.** Published Parallax crates depend on our patched GPUI, published to crates.io as
    `parallax-gpui*` crates (one per upstream GPUI crate), built from `upstream/` + `patches/` at each sync. Every patch
    therefore reaches crates.io users. When upstream fixes something a patch did, the patch is dropped at the next sync.
    The fork crates keep upstream's code and licence (Apache-2.0) and credit Zed and `zed-industries/gpui` in their README and `NOTICE`; a fork crate
    that carries Flutter-ported code is `Apache-2.0 AND BSD-3-Clause` and ships `LICENSE-FLUTTER` (porting rule 5).
12. **Core-type changes are patches.** Changes to GPUI's own types (pointer device tags, touch opt-out, keyboard type)
    go in as patches to the fork like any other; no side-channel API is needed.
13. **Drafts before anything public.** Upstream issues, PRs and discussions are drafted in `drafts/upstream/` (git-ignored, owner-only)
    and shown to the owner before they are opened.
14. **Our GPUI fork carries the patches; upstreaming is paused.** [`xuckless/gpui`](https://github.com/xuckless/gpui),
    a GitHub fork of `zed-industries/gpui` (owner decision, 2026-12-09), keeps a `parallax` branch: the commit from `upstream/UPSTREAM` plus every patch, rebuilt by `scripts/sync-fork.sh` at each sync. The owner has
    paused contacting Zed (2026-11-26): Zed's AI policy and GPUI's CONTRIBUTING want PRs and posts written and opened
    by a person (GPUI bans PRs from autonomous agents), so agents
    only keep patches, the fork branch and notes in `drafts/upstream/` (git-ignored, owner-only) ready. Apps get every patch through our published
    `parallax-gpui*` crates (rule 11).

## Coding style: Caveman Code

Code small. Code obvious. Apply the `caveman-code` principles to every change. Priority order, earlier wins:

1. **Declarative.** Behaviour is data (tables, maps, `const` arrays) read by a small engine.
   A `match`/`if` chain on one key becomes a lookup. Example: target → platform, target → `ScrollPhysics`,
   Android key code → GPUI key are each one table.
2. **Explicit state.** Every lifecycle is one enum with data attached to the variant that owns it.
   Never two `bool`s for one thing's mode. Transitions live in one place (`state × event → next`).
   Matches are exhaustive: no `_ =>` arm that hides a new variant.
   Example: Android surface = `enum Surface { None, Ready(ANativeWindow), Lost { since: Instant } }`.
3. **Simplest implementation** that keeps 1 and 2. No speculative options, layers, generics or caching.

Hard rules:

- **No implicit state.** No globals, thread-locals or statics holding mutable state unless the OS forces it
  (e.g. JNI callbacks). When forced, wrap it in one named type and document why at the definition.
  One allowed exception (owner decision, 2026-12-08): the native overlay presenter is an app-scoped GPUI `Global`
  installed explicitly by `set_native_overlay_presenter` (`crates/widgets/src/adaptive.rs`), because
  `parallax-widgets` cannot depend on the system plugin.
  A second (owner decision, 2026-12-08): the debug-only layout inspector keeps per-window state in a GPUI `Global`
  (`crates/widgets/src/inspector.rs`), compiled out of release builds and cleared when a window closes.
  Three more (owner decision, 2026-12-11), each an app-scoped GPUI `Global` made by the first inlay that needs it,
  because the OS calls back with an id, a connection or a window and not with who asked: the inlay engine
  (`plugins/inlay/src/engine.rs`), its Wayland connection (`plugins/inlay/src/linux/hub.rs`) and the owners of a
  window's media controls on Windows (`plugins/inlay-video/src/windows.rs`).
- **No hidden behaviour.** No action at a distance: no `Drop` side effects beyond freeing resources (closing the OS
  window a platform window owns counts as freeing it, as upstream's macOS and iOS windows do; on Android that finishes
  the Activity),
  no `Deref` to fake inheritance, no `Default` that picks platform behaviour silently, no magic env vars.
  Platform-dependent defaults live in a visible table, and the docs say so.
- **Decide in pure functions, act at the edges.** OS and FFI calls sit in a thin shell. Logic that decides
  what to do takes plain values and returns plain values, so it is testable without a device.
- **Search before you write; port before you write.** Reuse upstream GPUI types and helpers first, then Parallax ones;
  for anything missing, port proven code (Flutter, mature crates) before writing new code. One source of truth per value.
- **No duplication. No single-use helpers.** Inline a helper with one caller.
- **Comments say why, not what.** Every table that drives behaviour gets a one-line comment on how to extend it.
- **Unsafe / FFI:** every `unsafe` block has a `// SAFETY:` comment naming the invariant.

## Errors

- Each library crate has one error enum (`thiserror` is fine). No `anyhow` in library public APIs.
- No `unwrap`, `panic!` or `todo!` in library code (enforced by workspace clippy lints).
- `expect("why this cannot fail")` only for states that are impossible by construction. The message names the invariant.
- Examples, the CLI and tests may use `anyhow` and `unwrap`.

## Tests

- Test pure logic with **table-driven unit tests**: cases as data, one loop, a name per row.
  State machines get one row per `(state, event) → next`, including rejected events.
- Test behaviour through public inputs and outputs. Mock only at I/O edges.
- No throwaway tests. Every test stays in the suite and checks a requirement.
- Platform code is verified by running `examples/` on a simulator, emulator or browser. Releases are verified on the
  Android emulator and iOS simulator until the owner has real devices to test on; then device runs are added.
- Never write a test that locks in a bug. Fix the code.

## Docs

`docs/` explains how Parallax's code works. `AGENTS.md` holds the rules, `ROADMAP.md` the plan; docs link to them, never repeat them.

- **One topic per file, lean.** Aim under 80 lines. Split a file before it grows past that.
- **Hyperlink everything.** Link the code it describes (`[apply-patches.sh](../scripts/apply-patches.sh)`), the other
  docs it relies on, and upstream sources. Every doc is listed in [`docs/README.md`](docs/README.md).
- **Say why and how to use it.** What a script or table does, how to run or extend it, what it must never do.
  Don't narrate the code line by line.
- **Docs change with the code.** A change that alters behaviour, a script, a table or a command updates its doc in the same commit.
- **Every doc keeps its footer** (last-updated date, audited version, issue link). A change to a doc updates its date; the release audit updates the version with [`scripts/docs-stamp.sh`](scripts/docs-stamp.sh) `<version>`, which also stamps a doc that has none.

## Workflow

- Work from `ROADMAP.md`. Tick a box only when its work is merged and verified. A phase ends only when its gate passes.
- Before finishing a change: `cargo fmt --all`, `cargo clippy --workspace --all-targets`, `cargo test --workspace`.
- New targets get a CI row ([ci.md](docs/ci.md)) in the same change.
- Commits: one concern each, imperative subject line.
- **Waves.** Work runs in waves of parallel agents, each in its own git worktree (and its own emulator port): one wave
  per phase, up to 8 agents (owner decision, 2026-11-26), split into two batches where running all at once looks unsafe or overloading. Every wave gets two independent
  reviews before merge: a Caveman Code review and a correctness review; their fixes land before the merge.
- **Releases** ([releasing.md](docs/releasing.md) has the steps). Every wave that changes what an app can see ships a release (dry-run, CI green, changelog, publish,
  tag): a patch on the current line if it only adds or fixes, the next 0.N line if it breaks anything
  ([api-stability.md](docs/api-stability.md) says what breaks). Internal-only waves (audits, CI, docs) don't. A change
  that breaks Tier A API deprecates first where it can, and writes its CHANGELOG "Migration" lines in the same
  commit; a new line also ships `docs/migrations/0.N.md` ([migration-template.md](docs/migration-template.md)) and
  its row in [compatibility.md](docs/compatibility.md). Patch releases of the current line ship from `release/0.N`.
- **Audit first, scope frozen** (owner, 2026-12-02): a wave starts with its parity table (port source, Flutter, React
  Aria and React Native libraries where they apply) in every lane brief; new ideas mid-wave go to the next wave.
- **Memory budget** (the owner's machine has 31 GB; the Claude session is capped at 24 GB). Every agent runs builds
  with `CARGO_BUILD_JOBS=6` (`CARGO_BUILD_JOBS=4` in an 8-agent phase wave, where agents take turns on heavy builds)
  and Gradle with `-Dorg.gradle.workers.max=4 -Dorg.gradle.jvmargs=-Xmx2g`. At most two
  emulators run at once (check `adb devices` first), each started with `-memory 2048 -cores 2 -no-snapshot-save -gpu host`,
  and each agent shuts its emulator down as soon as its check is done and stops its Gradle daemon (`./gradlew --stop`).
  Over budget, wait for another agent to finish rather than start more.
- **Owner's Mac.** All files on `pixl-mac` live under `/Users/Shared/parallax/` (readable by the owner's account).
  Waves that change iOS or macOS code `cargo check` there and run `examples/hello` on the iOS simulator through
  `cargo parallax run ios`. Interactive checks (IME, windows) are prepared there for the owner to run.
- When upstream behaviour surprises you, add a row to [upstream-notes.md](docs/upstream-notes.md) with the upstream commit.
