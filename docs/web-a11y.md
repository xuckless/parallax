# Web accessibility: the semantics tree

Screen readers cannot read GPUI's canvas, so on the web [parallax-web](../crates/web/) keeps a hidden ARIA DOM over it,
built from GPUI's AccessKit tree: Flutter's web engine semantics (`lib/web_ui/lib/src/engine/semantics/`), ported
([PORTED.md](../third_party/flutter/PORTED.md)). Plan and owner decisions: [ROADMAP.md](../ROADMAP.md), Phase 6.

## How it fits

- **Hook** ([patch 0077](../patches/0077-web-a11y-host.patch)): gpui_web hands each window's `a11y_init`,
  `a11y_tree_update` and `a11y_update_window_bounds` to an `A11yHost`; the core builds the tree on wasm too.
  [parallax-platform](../crates/platform/src/lib.rs)'s `web_platform` installs parallax-web's host;
  `parallax::run` keeps the switch as a GPUI global.
- **Host** ([host.rs](../crates/web/src/semantics/host.rs)): one phase per window, decided by one table
  ([mode.rs](../crates/web/src/semantics/mode.rs): `Uninitialized`, `Waiting` for the placeholder, `Off`, `Enabled`).
  Enabled, it calls GPUI's activation, feeds every `TreeUpdate` through `accesskit_consumer` (the changed nodes and
  those focus moved between) to the owner, and calls deactivation when forced off.
- **Owner** ([owner.rs](../crates/web/src/semantics/owner.rs)): Flutter's update loop. Nodes update themselves and
  their roles, then children (the longest run that did not move stays put, [children.rs](../crates/web/src/semantics/children.rs)),
  then positions; unreachable nodes go; then focus, span sizes, scroll positions and `aria-owns`.
- **Nodes** ([node.rs](../crates/web/src/semantics/node.rs)): the one place that reads AccessKit: role → Flutter
  flags (`ROLES`), actions both ways (`ACTIONS`). [role.rs](../crates/web/src/semantics/role.rs) picks the role by
  Flutter's precedence and says what each is made of (element, ARIA role, behaviours).
- **DOM**: `<px-semantics-host>` after the canvas, on its box, `scale(1/devicePixelRatio)` (bounds are device
  pixels), `pointer-events: none`; one `<px-semantics id="px-semantic-node-N">` per node (Flutter's `flt-` names
  with `px-`), the root `filter: opacity(0%)`; AccessKit's `author_id` is `px-semantics-identifier`.

## Roles in batch 1

| AccessKit | DOM |
|---|---|
| no role row, with a label | a sized `<span>` (leaf) or `role="group"` + `aria-label` (container) |
| `Label` (GPUI's text) | its value as the label |
| `Button`, or any leaf with `Click` | `role="button"`, the label as text, `aria-disabled` |
| `CheckBox`, `RadioButton`, `Switch` | `role="checkbox"` / `"radio"` / `"switch"`, `aria-checked` |
| `Heading` + `level` | `<hN>` |
| `Image` | `role="img"` + `aria-label` (with children: a `<px-semantics-img>` over them) |
| `Slider`, or `Increment` / `Decrement` | `<input type="range" role="slider">`, a surrogate value, `aria-valuetext` |
| `ScrollView` + scroll actions | `role="group"`, `overflow-y` / `-x: scroll`, an overflow element sized to the extent |
| `live` | announced through `<px-announcement-polite>` / `-assertive>` (assertive: Parallax's addition) |
| `Focus` action | `tabindex="0"`; GPUI's focus moves DOM focus after the update |
| `selected`, `expanded`, `required`, `description`, `owns` | `aria-current`, `aria-expanded`, `aria-required`, `aria-description`, `aria-owns` |

Batch 2: text fields (sharing focus with gpui_web's IME mirror), platform views, dialogs and routes, links, headers,
tabs, tables, lists, menus, landmarks, status and progress. Their nodes read as generic until then.

## Input back to GPUI

DOM `click` → `Click` (GPUI's fallback is a mouse click at the node); `focus` → `Focus`; the slider's `change` →
`Increment` / `Decrement`; a scroll → `SetScrollOffset`. Parallax's elements take no pointer events (GPUI's listeners
are on the canvas; AT hit tests ignore `pointer-events`), so every event on them is assistive technology's: Flutter's
`ClickDebouncer` and gesture modes are dropped. Keys pressed while a semantics element has DOM focus are copied to
GPUI's key listeners (the IME mirror); a copy GPUI handled stops the original (Tab moves GPUI's focus, not the DOM's).

## Turning it on

`SemanticsMode::Auto` (default, Flutter's): the enabler ([helper.rs](../crates/web/src/semantics/helper.rs)) shows an
"Enable accessibility" placeholder: desktop, a 1×1 button at (-1, -1); mobile, a button over the canvas taking no pointer events (a finger reaches GPUI), activated by
a tap exactly at its centre. Once on, it stays on. Force it: `parallax::parallax_web::set_semantics_mode(cx,
SemanticsMode::On)` (or `Off`, which tears the tree down and stops GPUI building it).

Text scale ([patch 0078](../patches/0078-web-text-scale.patch)): `App::text_scale_factor` is the root font size over
16 px (the browser's font size setting), followed by a hidden paragraph's `ResizeObserver`, logged on change.

## Tests

- Host: `cargo test -p parallax-web` (role precedence, AccessKit → Flutter fields, child moves, placements, the
  enabler's and the mode's tables).
- Browser: Flutter's semantics test cases as rows, in headless Chrome:
  `CHROMEDRIVER=<chromedriver> CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test -p
  parallax-web --target wasm32-unknown-unknown --test semantics` (wasm-bindgen-test-runner at the lock file's
  version, a chromedriver matching the browser) ([tests/semantics.rs](../crates/web/tests/semantics.rs)).
- hello: [web-a11y-checks.mjs](../scripts/web-a11y-checks.mjs) `<hello url> <chromium port>` (`--dump` prints the tree):
  the placeholder, activation, the host's box and scale, each row of hello's
  [expected table](../examples/hello/a11y/expected.json) as Chromium's accessibility layer reads it, Click, the check
  box and the slider reaching GPUI, the text scale. CI's `gate5 web` runs both at scales 1 and 2.
- Owed by the owner: VoiceOver with Safari (macOS, iPad), NVDA with Chrome, TalkBack with Chrome on the emulator.
