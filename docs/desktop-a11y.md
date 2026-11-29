# Desktop accessibility: what works, what is patched, what batch 2 needs

Upstream GPUI builds one AccessKit tree per window ([window/a11y.rs](../upstream/gpui-pre/src/window/a11y.rs)) and
hands it to AccessKit's own adapters: `accesskit_macos` 0.26, `accesskit_windows` 0.34, `accesskit_unix` 0.22 (X11
and Wayland). Audited at Zed `ec7624f` (Wave 17), with [a11y-checks.md](a11y-checks.md)'s dumps. Plan:
[ROADMAP.md, Phase 6](../ROADMAP.md#phase-6-accessibility-v02x).

## Per OS

| OS | Works upstream | Patched | Checked by |
|---|---|---|---|
| Linux (Wayland, X11) | roles, names, states, `click`, focus (`grab_focus`) and window focus, values | 0079 frame extents and screen coordinates; 0080 set position and size; 0081 password masking | `a11y-checks.sh wayland` / `x11` in CI's `linux-touch` |
| Windows | roles, names, Invoke / Toggle / RangeValue, focus, window focus (`WM_ACTIVATE`) | 0080; 0081 (the Value pattern read the password) | `a11y-checks.sh windows` in CI's `windows-touch` |
| macOS | roles, names, AXPress / AXIncrement / AXDecrement, focus with native views (`update_view_focus_state`) | 0081 (`AXValue` read the password); 0080 has no effect (no set position on macOS) | owner: [CHECK.md](#macos-owner-check), `a11y-checks.sh --record macos` |

What the patches fix:

- **[0079](../patches/0079-linux-a11y-window-bounds.patch)**: upstream defines `a11y_update_window_bounds` but never
  calls it, and Wayland's was a no-op, so AT-SPI's frame had no extents (`-1` rect) and X11's screen coordinates were
  never set. Core now calls it after `a11y_init` and on every move and resize, as accesskit_winit does.
- **[0081](../patches/0081-a11y-password-mask.patch)** (security): `accesskit_consumer` 0.38 hands a
  `PasswordInput`'s value and text runs to every adapter unmasked; a raw password node read `text="hunter2"` through
  AT-SPI. AccessKit #841 (0.39) is ported into the tree builder, so every node is masked as it is added, whoever
  built it; `gpui::PASSWORD_MASKING_CHARACTER` is the one mask character. Drop it once GPUI pins consumer 0.39+.
- **[0080](../patches/0080-a11y-aria-set-position.patch)**: `aria_position_in_set` and `aria_size_of_set` went to
  AccessKit as given, but AccessKit numbers from 0 and reads the size from the container; upstream's task list read
  "Write code, 2" with no set size. Positions count from 1 now (ARIA) and an item's size moves to its container.

## Gaps left (not GPUI's, or not worth a patch yet)

- **Heading level on Linux and Windows:** `accesskit_atspi_common` (0.19 and 0.21) exposes no `level` attribute and
  `accesskit_windows` 0.34 no `HeadingLevel` property (a heading is UIA's plain `Text`), so Orca and Narrator don't
  say the level. Needs a fix in AccessKit (fork crates, like batch 2's macOS and Windows ones).
- **A range without a maximum reads 0..0 on Windows:** `accesskit_windows` reports a missing maximum as 0, so the
  upstream counter (minimum 0, no maximum) is a range that can't grow. Apps set `aria_max_numeric_value`.
- **Labels inherit set size on Linux and Windows:** AccessKit reads the size from any ancestor, so an item's child
  label reports "of 3" too. Screen readers speak it only for items.
- **Spin buttons and sliders take `SetValue` only:** UIA gives a spin button no Invoke (AccessKit counts it a text
  input), so it can't be clicked there either; AT-SPI's Value interface and UIA's RangeValue send
  `Action::SetValue`, never `Increment` / `Decrement`; upstream's example handles only the latter, so Orca and
  Narrator can't change its counter. Apps register `SetValue` too (`on_a11y_action`); parallax-ext's helpers should.
- **Roles are AccessKit's mapping:** `Role::Switch` is AT-SPI's "toggle button" (pressed / not pressed),
  `Role::Application` is "embedded". Upstream AccessKit's choice; left alone.
- **Unnamed window root:** a window without a title has an unnamed frame (hello's, until its a11y screens).

## Batch 2 and the other lanes

- **Native views in reading order** (owner decision, 2026-11-28): AccessKit has no foreign-object node. macOS: the
  adapter answers `accessibilityChildren` from the tree only, so a native view's `NSView` is outside the order; it
  needs a hook in `accesskit_macos` that lists the view at its placeholder node, published as the fork crate
  `parallax-accesskit-macos`. Windows: UIA fragments stop at the HWND's provider; a WebView2 page joins only if
  `accesskit_windows` returns `ICoreWebView2CompositionController2::get_AutomationProvider` as the placeholder's
  child (`parallax-accesskit-windows`). Wayland: AT-SPI's Socket/Plug is not in `accesskit_unix`; graft only.
- **Lane A's core patches need desktop rows here:** live regions (Orca's `object:announcement` / UIA
  `LiveRegionChanged` / `AXAnnouncementRequested`; the dump tools need an event listener for them), scroll
  (`scroll-into-view` verbs exist in all three tools; `ScrollPattern` / AT-SPI scroll extents need dump fields) and
  the native-view placeholder (a row per OS once batch 2 wires it).
- **Lane F's hello screens:** once hello has explicit ids and roles, record `atspi` / `uia` / `ax` tables for it
  (`a11y-checks.sh --record <platform> hello`); its set positions follow 0080's rule.

## macOS owner check

The steps are in `/Users/Shared/parallax/w17-desktop-macos/CHECK.md` on the owner's Mac: grant Accessibility to
Terminal once, run `scripts/a11y-checks.sh --record macos` to write `scripts/a11y-expected/ax/`, then VoiceOver
through upstream's example. ssh has no Accessibility (TCC) grant, so agents only build there.
