# Widget tooltips

[`tooltip.rs`](../crates/widgets/src/tooltip.rs): a short text describing a trigger, ported from gpui-base's tooltip
overlay and GPUI Kit's trigger handling ([ledger](../third_party/gpui-kit/PORTED.md)), with the WAI-ARIA
[tooltip pattern](https://www.w3.org/WAI/ARIA/apg/patterns/tooltip/). Overview: [widgets.md](widgets.md).

```rust
Tooltip::new("save-tip", "Save the file")
    .accessibility_id("save-tip")                  // the tooltip node's id
    .placement(Placement::Bottom)                  // preferred side; flips when it does not fit (Top by default)
    .trigger(Button::new("save").child("Save"))    // any stateful element
```

`TooltipLayer` is a [`Root`](widgets-overlays.md) plugin registered by `parallax_widgets::init`: one tooltip per
window, drawn above popups and dialogs (`TOOLTIP_PRIORITY`). Without a `Root` only the description is set.

## Input

| Input | Result |
|---|---|
| Mouse rests on the trigger | Shows after `motion.tooltip_show_delay` (500 ms) |
| Mouse leaves | Stays `motion.tooltip_grace_period` (300 ms); a trigger entered meanwhile switches at once |
| Keyboard focus moves onto it (focus-visible) | Shows after the same delay; focus leaving starts the grace period. A click's focus does not show it |
| Long press | Shows at once and claims the press (no tap follows); stays `motion.tooltip_touch_duration` (1.5 s, Flutter's) after the lift |
| A tap | Never shows it: the pointer decides, not the OS, so a touch screen laptop behaves like a phone |
| Escape (anywhere) | Hides it, and only it: Escape is taken before key bindings while a tooltip shows |
| A mouse press on the trigger | Hides it until the pointer leaves |

## Screen readers

The trigger's node gets the text as its description (`aria_description`, the accessible description `aria-describedby`
computes), so it is read whether or not the tooltip shows; the tooltip itself is a `Role::Tooltip` node.

## Look and motion

Surface: `material.surface`, `colors.border`, `radius.md`, `shadow.sm`, the small control's font and padding,
`size.overlay_offset` from the trigger, `size.overlay_margin` from the window edge. It fades in with `motion.open`
whenever it appears from nothing; a switch between triggers does not fade. Reduced motion: it appears at once.

## Tests

`cargo test -p parallax-widgets tooltip`: gpui-base's placement, delay and grace/switch rows, touch (tap never, long
press does), keyboard focus, Escape and the accessibility tree on GPUI's test platform.
