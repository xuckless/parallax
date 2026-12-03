# Native UI routes per target

[route.rs](../plugins/native-ui/src/route.rs)'s `ROUTES` as it stands, and which Wave 21 lane flips each row (macOS: [native-ui-macos.md](native-ui-macos.md); plan:
`drafts/plans/w21-phase9-plan.md`). N = the OS draws it, F = a parallax-widgets fallback, U = unsupported
(`Error::Unavailable`). The check table names the same routes, and a test fails when they differ
([native-ui-checks.md](native-ui-checks.md)).

| Item | macOS | Windows | Linux | Web | iOS | Android |
|---|---|---|---|---|---|---|
| `AppMenus` | N (upstream NSMenu) | N (G, muda HMENU; `CustomTitleBar` probe → F) | F | F | N (0131: iPad menu bar) | U (no menu bar) |
| `PopupMenu` | N (F, NSMenu) | N (G, TrackPopupMenuEx) | F | F | N (E, UIEditMenuInteraction) | N (D, PopupMenu) |
| `ContextMenu` | N (F, NSMenu at a right click) | N (G, right click) | F | F | N (E, edit menu on GPUI's long press) | N (D, after GPUI's long press) |
| `Alert` | N (upstream NSAlert) | N (upstream TaskDialog) | F | F | N (0129) | N (C's AlertDialog) |
| `ActionSheet` | N (F, NSMenu at the anchor) | N (G, menu at the anchor) | F | F | N (E) | N (D, list dialog) |
| `PickDate` | N (F, NSDatePicker popover) | F | F | N with `showPicker()`, else F (W) | N (E, UIDatePicker) | N (D, Date/TimePickerDialog) |
| `Share` | N (F, NSSharingServicePicker) | N (G, share window) | F (Copy, Email portal) | N with `navigator.share`, else F (W) | N (E) | N (D, chooser) |
| `PickFiles`, `SaveFile` | N (upstream panels) | N (upstream dialogs) | N (portal) | N (W: file input; `showSaveFilePicker` or `<a download>`) | N (0130) | N (C's SAF) |
| `PickImages` | N (file dialog, image filters) | N | N | N (W: file input, `accept`) | N (E, PHPicker) | N (D, photo picker) |
| `PickColour` | N (F, NSColorPanel) | N (G, ChooseColorW) | F (widgets `ColorPicker`) | N with `showPicker()`, opaque, else F (W) | N (E) | F |
| `FileFilters` | N (0128) | N (0128) | N (0128, portal `filters`) | N (W: `accept`) | N (0130) | N (C: MIME types) |

## Changing a row

1. Land the native code with its port (ledger row, tests copied as named rows).
2. Flip the row in `ROUTES`; a run-time condition (a browser feature, the window's title bar) is a `Probe` variant
   and a row above the `Always` one.
3. Give the item's call its `Drawn::Native` arm (each call names the lanes that add one).
4. Change `routes` in [checks/expected.json](../plugins/native-ui/example/checks/expected.json) and add the
   target's `native` check rows; update this table.

Probes today: `ShowPicker` and `WebShare` (web.rs reads the browser; off the web they never hold) and `CustomTitleBar` (a window that draws its own title bar gets the in-window menu bar on Windows; a probe about a window holds only when the call names one, so `route()` answers the system title bar's row). The check table's `web` column is the route where the probe fails; `web-chromium` and `web-firefox` name what the harness's browsers answer ([native-ui-web.md](native-ui-web.md)). `init` reads the alert row once at start-up.
