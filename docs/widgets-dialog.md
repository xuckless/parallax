# Widget dialogs, alert dialogs and sheets

[`dialog.rs`](../crates/widgets/src/dialog.rs): modal surfaces over the window, ported from gpui-base's dialog,
alert dialog and sheet and GPUI Kit's window dialog stack ([ledger](../third_party/gpui-kit/PORTED.md)); the bottom
sheet's drag is Flutter's `BottomSheet` rule ([Flutter ledger](../third_party/flutter/PORTED.md)). Keyboard follows
the WAI-ARIA [dialog (modal)](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/) and
[alert dialog](https://www.w3.org/WAI/ARIA/apg/patterns/alertdialog/) patterns. Overview: [widgets.md](widgets.md).

`Modals` is a [`Root`](widgets-overlays.md) plugin that `parallax_widgets::init` registers: the window's stack of
open dialogs, newest on top. Open one from any handler; the closure runs on every render.

```rust
Button::new("delete").child("Delete…").on_click(|_, window, cx| {
    Modals::open(window, cx, |dialog, _, _| {
        dialog
            .alert()                                   // Role::AlertDialog, the scrim does not close it
            .title("Delete the file?")                 // heading and accessible name
            .description("This cannot be undone.")    // accessible description
            .accessibility_id("delete-dialog")
            .footer(Button::new("cancel").child("Cancel").on_click(|_, w, cx| w.dispatch_action(Box::new(Cancel), cx)))
            .footer(Button::new("ok").child("Delete").on_click(|_, w, cx| w.dispatch_action(Box::new(Confirm { secondary: false }), cx)))
            .on_ok(|window, cx| { delete(); true })    // `false` keeps it open
            .on_close(|reason, window, cx| …)          // Cancel, Confirm, ScrimPress or Drag
    })?;                                               // Error::NoRoot when the root view is not a Root
})
```

`.sheet(Placement::Bottom)` presents it along a window edge instead (`Left`/`Right` are start/end, mirrored in RTL).
`Modals::close(window, cx)` closes the newest without asking (no `on_close`); `.close_on_escape(false)` keeps Escape.

## Input

| Input | Result |
|---|---|
| Opening | Focus moves to the container, then after the first frame to its first control (unless the app focused one) |
| Tab / Shift-Tab | Cycle inside the newest dialog (a focus trap) |
| Escape, a control dispatching `Cancel` | `on_cancel` decides (default yes), then it closes: `CloseReason::Cancel` |
| Enter, a control dispatching `Confirm` | `on_ok` decides, then `Confirm` (a focused button takes Enter itself) |
| Press or tap on the scrim | Like Escape (`ScrimPress`); never for an alert dialog or a dialog under another |
| Drag a bottom sheet's handle (touch or mouse) | The sheet follows; released, a downward fling over 700 px/s or a sheet less than half shown closes (`Drag`, through `on_cancel`), else it springs back |
| Closing | Focus returns to what had it before opening |

## Screen readers

The surface is `Role::Dialog` or `Role::AlertDialog`, named by the title, described by the description, with
`.accessibility_id(…)`. The newest dialog is marked modal (`is_modal`), which tells screen readers the content
behind it, and any dialog below, is inert; GPUI has no `aria-modal` setter, so it goes on the node directly.

## Look and motion

Scrim: `material.scrim`. Surface: `material.surface`, `colors.border`, `radius.lg`, `shadow.lg`,
`size.overlay_padding`, at most the window less `size.overlay_margin` on each side (a sheet spans its edge); title
in the large control font, description in `muted_foreground`. The bottom sheet's handle is a `size.min_touch_target`
tall hit area. Opening runs `motion.open`, closing `motion.close`: a dialog fades, a sheet slides from its edge, the
scrim fades with both; a closing dialog stays drawn until its motion ends. Reduced motion: one frame each way.

## Tests

`cargo test -p parallax-widgets dialog`: gpui-base's dialog, alert and sheet rows, Flutter's drag rule as a table and
its bottom-sheet drag cases, focus in/trapped/returned, close reasons, stacking and the modal flag, sheet edges in
both directions, touch, mouse drag and reduced motion.
