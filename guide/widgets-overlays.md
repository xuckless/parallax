# Overlays

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Popovers, tooltips, dialogs, sheets and toasts draw above the window. The window's view must be wrapped in
`Root` ([Widgets](widgets.md)).

```rust demo=popover
fn demo_popover(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    Popover::new("details")
        .trigger(Button::new("details-button").variant(ButtonVariant::Secondary).child("Details"))
        .content(|_, _, _| div().p_3().child("Saved files stay on this device."))
}
```

```rust demo=tooltip
fn demo_tooltip(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    Tooltip::new("bold-tip", "Bold text").trigger(Button::new("bold").child("B"))
}
```

A tooltip shows on hover, keyboard focus or long press.

## Dialog and sheet

`Modals::open` shows a `Dialog`: `.alert()` for an alert, `.sheet(Placement::Bottom)` for a bottom sheet with
`.detents([Detent::MEDIUM, Detent::LARGE])`. `.on_close(|reason, _, cx| …)` gets a `CloseReason`.

```rust demo=dialog
fn demo_dialog(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    Button::new("delete").variant(ButtonVariant::Danger).child("Delete…").on_click(|_, window, cx| {
        let opened = Modals::open(window, cx, |dialog: Dialog, _, _| {
            dialog
                .alert()
                .title("Delete the file?")
                .description("This cannot be undone.")
                .footer(Button::new("cancel").child("Cancel"))
        });
        if let Err(error) = opened {
            log::error!("cannot open the dialog: {error}");
        }
    })
}
```

```rust demo=sheet
fn demo_sheet(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    Button::new("filters").child("Filters").on_click(|_, window, cx| {
        let opened = Modals::open(window, cx, |dialog: Dialog, _, _| {
            dialog
                .sheet(Placement::Bottom)
                .detents([Detent::MEDIUM, Detent::LARGE])
                .title("Filters")
                .child("Drag the handle down to close.")
        });
        if let Err(error) = opened {
            log::error!("cannot open the sheet: {error}");
        }
    })
}
```

## Toast

`Toasts::show` queues a toast; `Status` is `Neutral`, `Info`, `Success`, `Warning` or `Danger`; `.timeout(ToastTimeout::Never)`
keeps it up and `.action(label, f)` adds a button. `Toasts::promise` shows a loading toast that becomes the result.

```rust demo=toast
fn demo_toast(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    Button::new("toast").variant(ButtonVariant::Primary).child("Show toast").on_click(|_, window, cx| {
        let toast = Toast::new("Saved").description("The file is on this device.").status(Status::Success);
        if let Err(error) = Toasts::show(window, cx, toast) {
            log::error!("cannot show the toast: {error}");
        }
    })
}
```

For the operating system's own alert, sheet and menu, see [Native UI](native-ui.md).

Reference: [overlays](../docs/widgets-overlays.md), [dialog](../docs/widgets-dialog.md),
[toast](../docs/widgets-toast.md).

Next: [Lists](widgets-lists.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
