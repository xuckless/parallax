# Widget overlays: root, popup, positioner, focus trap, popover

The layer widgets draw above the app, ported from gpui-base ([ledger](../third_party/gpui-kit/PORTED.md)). Overview:
[widgets.md](widgets.md). Batch 2's select, combobox, menu, tooltip, dialog and sheet build on these pieces.

| Piece | Use it for | API |
|---|---|---|
| [`Root`](../crates/widgets/src/root.rs) | The window's root view: app content, then each `RootPlugin`'s overlay above it (dialogs, sheets, toasts) | `Root::new(view, window, cx)`; `Root::register_plugin(cx, build)` once per app, before windows open; a plugin `impl Render + RootPlugin` (`prepare`, `style`, `decorate`, `has_open_layers`); `Root::read/update(window, cx)` (`Error::NoRoot` otherwise), `root.plugin::<V>()` |
| [`Popup`](../crates/widgets/src/popup.rs) | Anything anchored to a trigger (popover, menu, select list, tooltip) | `Popup::new(id, trigger).anchor(Anchor).offset(px).boundary(bounds).on_position(f).content(el)`; measures the trigger, then paints the content through GPUI's `deferred` at `POPUP_PRIORITY`, occluding what it covers, `size.overlay_margin` from the window edge; `logical_anchor` mirrors for RTL |
| [`Positioner`](../crates/widgets/src/positioner.rs) | Placing an element by a trigger's bounds | `Positioner::side(trigger).placement(Placement).align(Align).offset(px)` flips to the other side when it does not fit, else the roomier side, then clamps; `Positioner::corner(anchor, point)` clamps without flipping; `.boundary`, `.margin`, `.occlude`, `.on_position(|ResolvedPosition| …)` |
| [`FocusTrapElement`](../crates/widgets/src/focus_trap.rs) | Modal surfaces: Tab cycles inside | `el.focus_trap(id, &container_handle)`; Root's Tab/Shift-Tab keep focus in the innermost trap holding focus |
| [`GlobalState`](../crates/widgets/src/global_state.rs) | Knowing which popups are open | `register_deferred_popover(cx)` returns a token held while open (drop closes it); `has_deferred_popover_after(&token, cx)`: a popup opened from inside this one is open |

Placement rule (gpui-base's, unchanged): the preferred side if the popup fits, else the opposite side if it fits,
else the side with more room. Alignment `Start`/`End` follows `LayoutDirection` (set it with
`LayoutDirection::Rtl.set_global(cx)`; left to right until the app sets it).

## Popover

```rust
Popover::new("filters")
    .label("Filters")                                   // the dialog's accessible name
    .accessibility_id("filters")                        // its stable id for platform dumps and UI tests
    .anchor(Anchor::TopLeft)                            // which corner hangs from the trigger
    .trigger(Button::new("open").child("Filters"))     // any `Selectable` element
    .content(|state, window, cx| div().child("…"))
```

| Input | Result |
|---|---|
| Click or tap on the trigger, Enter or Space on it | Opens; focus moves into the content (a tab group) |
| Escape in the content | Closes; focus returns to what had it (the trigger) |
| Press or tap outside | Closes, unless it lands in a popup opened from inside |
| Screen reader | The trigger's node offers Click (each Click toggles; GPUI answers it with a press at its centre) and is expanded while open; the content is a `Dialog` node with the label and `.accessibility_id(id)` (UIA `AutomationId`, `AXIdentifier`, AT-SPI `AccessibleId`) |

`PopoverState` keeps `open` and a `reveal` motion (0 to 1): open runs `theme.motion.open`, close
`theme.motion.close`, and the content stays drawn while it fades out (`is_shown`); under reduced motion it lands in
one frame. The surface is `material.surface` with `colors.border`, `radius.lg`, `shadow.md` and
`size.overlay_padding`, `size.overlay_offset` from the trigger. Controlled use: `.open(bool)` plus
`.on_open_change(f)`; `.default_open(true)` starts open.

Tests: `cargo test -p parallax-widgets popover` (gpui-base's rows plus keyboard, touch, motion and tree rows).
