# Widget dialogs, alert dialogs and sheets

[`dialog.rs`](../crates/widgets/src/dialog.rs): modal surfaces over the window, ported from gpui-base's dialog,
alert dialog and sheet and GPUI Kit's component dialog and window stack ([ledger](../third_party/gpui-kit/PORTED.md));
the bottom sheet's drag and detents are Flutter's ([Flutter ledger](../third_party/flutter/PORTED.md),
[widgets-sheet.md](widgets-sheet.md)). Keyboard follows the WAI-ARIA [dialog](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/)
and [alert dialog](https://www.w3.org/WAI/ARIA/apg/patterns/alertdialog/) patterns. Overview: [widgets.md](widgets.md).

`Modals` is a [`Root`](widgets-overlays.md) plugin: the window's stack, newest on top. Open one from any handler;
the closure runs on every render. `Modals::close` closes the newest, `close_all` all (neither asks nor tells).

```rust
Modals::open(window, cx, |dialog, _, _| {
    dialog.alert()                                   // Role::AlertDialog: no scrim press, drag or close button
        .title("Delete the file?").description("This cannot be undone.").accessibility_id("delete-dialog")
        .footer(cancel_button).footer(delete_button)  // wrap onto rows on a narrow window
        .on_ok(|window, cx| { delete(); true })       // `false` keeps it open; `on_cancel` likewise (PopScope)
        .on_close(|reason, window, cx| …)             // Cancel, Confirm, ScrimPress, Drag or Back
})?;                                                  // Error::NoRoot when the root view is not a Root
```

Builders: `.sheet(Placement)` (`Left`/`Right` are start/end), `.width(px)` (centred; theme `size.dialogs.width`),
`.size(len)` (a sheet across its edge), `.close_on_escape`, `.close_on_scrim_press`, `.close_button`, `.header(el)`,
`.close_icon(el)`; a bottom sheet's detents and drag: [widgets-sheet.md](widgets-sheet.md).

## Input

| Input | Result |
|---|---|
| Opening | Focus moves to the first control after the first frame; the close button is last in Tab order |
| Tab / Shift-Tab | Cycle inside the newest modal dialog (a focus trap) |
| Escape, close button, `Cancel` | `on_cancel` decides, then `CloseReason::Cancel` |
| Enter, `Confirm` | `on_ok` decides, then `Confirm` |
| Scrim press | `ScrimPress` if `close_on_scrim_press` (a dialog's default; an alert's is off). The scrim takes every press, wheel and hover: nothing behind scrolls or reacts |
| Android back or predictive back, iOS edge swipe, browser back, Back key, mouse back | `on_cancel` decides, then `Back` (Flutter's `ModalRoute`): the top dialog claims back before a navigator and calls `set_framework_handles_back(true)` while open ([android-predictive-back.md](android-predictive-back.md)) |
| A second Enter or click while it closes | Nothing: a closing dialog never answers again, and a shield takes presses during its exit |
| Closing | Focus returns to what had it before opening |

## Layout

Title row (with the close button at its end), description, then the body, which scrolls between them and the
footer (component's dialog layout). A dialog is `size.dialogs.width` wide, centred in the window's visible area
(`Window::fully_visible_bounds`: safe area and on-screen keyboard out), at most that area less
`size.overlay_margin`. A sheet reaches under the safe area on its own edge and pads its content by it; the keyboard
lifts it. Sheets are bordered and rounded only on the edge facing the content.

## Screen readers

`Role::Dialog` or `Role::AlertDialog`, named by the title, described by the description, `.accessibility_id(…)`; the
close button is `<id>-close` ("Close"). The newest modal dialog is marked modal (`is_modal`). Openers set
`.aria_has_popup(HasPopup::Dialog)` (patch 0108), as the demo's do.

## Styling and motion

[widgets-styling.md](widgets-styling.md). GPUI `Styled` on the `Dialog` styles the surface.

| Parts (`DialogPart`) | States | Motion (`DialogMotion`) |
|---|---|---|
| `Scrim`, `Surface`, `Grabber`, `Header`, `Title`, `Description`, `CloseButton`, `Body`, `Footer` | `Open` until it starts closing; `Pressed` while a bottom sheet is dragged | `enter` (`motion.open`), `exit` (`motion.close`), `snap` (`motion.sheet`) |

## Parity

| Feature | gpui-kit | Flutter | Radix / React Aria | RN (gorhom, paper) | Parallax |
|---|---|---|---|---|---|
| Scrolling body, fixed header and footer | yes | `scrollable` | CSS | `BottomSheetScrollView` | yes |
| Width, sheet size | yes | `constraints` | CSS | yes | yes |
| Safe area, keyboard | `window_safe_insets` | `viewInsets` | visualViewport | `keyboardBehavior` | yes |
| Scroll lock behind | occluding layer | `ModalBarrier` | `RemoveScroll` / `usePreventScroll` | yes | yes |
| No double answer while closing | yes | route pops once | yes | yes | yes |
| Platform back closes the top one | n/a | `ModalRoute` | browser only | `onRequestClose` | yes |
| Scrim press opt-out, close button, footer wrap, close all | yes | `barrierDismissible`, `OverflowBar` | `Dialog.Close` | paper `Dialog.Actions` | yes |
| Initial focus choice | `autofocus` | `autofocus` | `onOpenAutoFocus` | n/a | deferred: first control, close button last |
| Default OK/Cancel footer, element title | yes | `AlertDialog` | n/a | paper | deferred: compose two Buttons; `.header(el)` slot |
| Handle to close a non-top dialog, non-modal dialog | `DialogHandle`, `overlay_interactive` | routes | `isNonModal` | n/a | deferred (sheets: undimmed detents) |

## Tests

`cargo test -p parallax-widgets dialog`: gpui-base's rows ([tests.rs](../crates/widgets/src/dialog/tests.rs)) and
one row per gap closed in the completeness round ([tests/fixes.rs](../crates/widgets/src/dialog/tests/fixes.rs)).
Demo rows: examples/widgets' Overlays screen ([widgets-checks.md](widgets-checks.md)).
Android back (API 35 emulator, 2026-12-02): with "Delete…" open, `adb shell input keyevent 4` closes it ("Last:
Kept") and the Activity stays; on "Details" the first back hides the keyboard, the second closes the sheet, a third
with nothing open finishes the Activity.
