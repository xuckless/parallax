# The patches: motion

Patch 0096 on, one row per file in [`patches/`](../patches/), in order; the header of each says what and why.
Earlier patches: [patch-list.md](patch-list.md) (0001–0046) and [patch-list-native-a11y.md](patch-list-native-a11y.md)
(0047–0095). How to write one: [patches.md](patches.md).

| Patch | Concern |
|---|---|
| [0096](../patches/0096-layout-bounds-history.patch) | core: `Window::record_bounds` / `previous_bounds` / `recorded_bounds`, an element's window-space bounds this frame and the frame before under an app-chosen id, for layout and hero transitions ([motion-layout-hooks.md](motion-layout-hooks.md)) |
| [0097](../patches/0097-public-element-opacity.patch) | core: `Window::with_element_opacity` / `element_opacity` are public, so a layout-transparent wrapper can fade any child ([motion-layout-hooks.md](motion-layout-hooks.md)) |
| [0098](../patches/0098-paint-transform.patch) | core: `PaintTransform` and `Window::with_paint_transform`, a uniform scale and translation of everything a subtree paints, mapped on the CPU as primitives enter the scene (no renderer change) ([motion-layout-hooks.md](motion-layout-hooks.md)) |
| [0099](../patches/0099-public-velocity-tracker.patch) | core: patch 0011's `VelocityTracker` and `VelocityEstimate` are public, so parallax-motion measures a drag's release velocity with GPUI's tracker (the navigator's edge drag, `Motion::track`; [velocity-tracking.md](velocity-tracking.md)) |
| [0100](../patches/0100-framework-handles-back.patch) | core: `Window::set_framework_handles_back` (Flutter's `SystemNavigator.setFrameworkHandlesBack`), ORed over a draw and passed on change to `PlatformWindow::set_framework_handles_back`: Android registers its back callback ([android-predictive-back.md](android-predictive-back.md)), the web installs its history trap; `BackGestureEvent::key_press_position` |
| [0101](../patches/0101-web-browser-history.patch) | gpui_web: Flutter's single-entry browser history, so the browser's back button is a back press the app can claim ([web-history.md](web-history.md)) |
| [0108](../patches/0108-a11y-form-properties.patch) | core: `aria_has_popup`, `aria_autocomplete`, `aria_invalid`, `aria_required`, `aria_disabled`, `aria_busy`, `aria_modal`, `aria_hidden` ([widgets-a11y-props.md](widgets-a11y-props.md)) |
| [0109](../patches/0109-a11y-relations.patch) | core: `aria_controls` (by `accessibility_id`) and `aria_active_descendant_for(&FocusHandle)`, resolved when the frame's tree is whole ([widgets-a11y-props.md](widgets-a11y-props.md)) |
| [0110](../patches/0110-a11y-modal-blocks-background.patch) | core: the topmost modal node hides what is painted under it, as Flutter's `BlockSemantics` ([widgets-a11y-props.md](widgets-a11y-props.md)) |
| [0111](../patches/0111-scroll-reveals-requested-bounds.patch) | core: every scrolling `Div` honours `Window::request_autoscroll` (nearest first, then outwards), and a scroll chains from the innermost view it moves along its main axis, after that view's own `on_scroll` listeners ([widgets-text-field.md](widgets-text-field.md)) |
| [0112](../patches/0112-test-insets-appearance.patch) | test support: `TestAppContext::simulate_window_insets_change` / `simulate_window_appearance_change` (and `VisualTestContext` shorthands), so widget tests drive the safe area, the on-screen keyboard and the OS light/dark switch ([widgets-overlays.md](widgets-overlays.md), [widgets-theme.md](widgets-theme.md)) |
| [0123](../patches/0123-macros-parallax-facade.patch) | macros: gpui-pre's facade path rewrite is a table and also finds `parallax` (GPUI at `parallax::gpui`), so `actions!`, the derives and `#[gpui::test]` work in a crate that depends on the facade only ([facade.md](facade.md)) |
| [0125](../patches/0125-gesture-tuning-non-exhaustive.patch) | core: `GestureTuning` is `#[non_exhaustive]`, so a new tuning field is not a breaking change; build it from a copy ([api-surface-core.md](api-surface-core.md)) |
| [0126](../patches/0126-touch-back-events-non-exhaustive.patch) | core: `TouchEvent` and `BackGestureEvent` are `#[non_exhaustive]`, built with `TouchEvent::new(id, phase, position)` + `with_*` and `BackGestureEvent::new`, so a new field is not a breaking change; every backend uses them ([api-surface-core.md](api-surface-core.md)) |
| [0127](../patches/0127-a11y-expand-collapse-as-click.patch) | core: an `Expand` or `Collapse` no listener takes is a `Click` on the node, so Narrator (UIA's ExpandCollapse) opens and closes popup triggers ([a11y-core.md](a11y-core.md)) |
