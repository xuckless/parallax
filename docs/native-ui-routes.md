# Native UI routes per target

[route.rs](../plugins/native-ui/src/route.rs)'s `ROUTES` as it stands, and which Wave 21 lane flips each row (plan:
`drafts/plans/w21-phase9-plan.md`). N = the OS draws it, F = a parallax-widgets fallback, U = unsupported
(`Error::Unavailable`). The check table names the same routes, and a test fails when they differ
([native-ui-checks.md](native-ui-checks.md)).

| Item | macOS | Windows | Linux | Web | iOS | Android |
|---|---|---|---|---|---|---|
| `AppMenus` | N (upstream NSMenu) | N (G, muda HMENU; `CustomTitleBar` probe → F) | F | F | F → N (B, 0131) | U (no menu bar) |
| `PopupMenu` | F → N (F, NSMenu) | N (G, TrackPopupMenuEx) | F | F | F → N (E) | F → N (D, PopupMenu) |
| `ContextMenu` | F → N (F) | N (G, right click) | F | F | F → N (E, UIContextMenuInteraction) | F → N (D) |
| `Alert` | N (upstream NSAlert) | N (upstream TaskDialog) | F | F | F → N (B, 0129) | F → N (C, AlertDialog) |
| `ActionSheet` | F → N (F, menu at the anchor) | N (G, menu at the anchor) | F | F | F → N (E) | F → N (D, list dialog) |
| `PickDate` | F → N (F, NSDatePicker) | F | F | N with `showPicker()`, else F (W) | F → N (E) | F → N (D) |
| `Share` | F → N (F) | N (G, share window) | F (Copy, Email portal) | N with `navigator.share`, else F (W) | F → N (E) | F → N (D) |
| `PickFiles`, `SaveFile` | N (upstream panels) | N (upstream dialogs) | N (portal) | N (W: file input; `showSaveFilePicker` or `<a download>`) | U → N (B, 0130) | U → N (C, SAF) |
| `PickImages` | N (file dialog, image filters) | N | N | N (W: file input, `accept`) | U → N (E, PHPicker) | U → N (D) |
| `PickColour` | F → N (F, NSColorPanel) | N (G, ChooseColorW) | F (widgets `ColorPicker`) | N with `showPicker()`, opaque, else F (W) | F → N (E) | F |
| `FileFilters` | N (0128) | N (0128) | N (0128, portal `filters`) | N (W: `accept`) | U → N (B) | U → N (C) |

## Changing a row

1. Land the native code with its port (ledger row, tests copied as named rows).
2. Flip the row in `ROUTES`; a run-time condition (a browser feature, the window's title bar) is a `Probe` variant
   and a row above the `Always` one.
3. Give the item's call its `Drawn::Native` arm (each call names the lanes that add one).
4. Change `routes` in [checks/expected.json](../plugins/native-ui/example/checks/expected.json) and add the
   target's `native` check rows; update this table.

Probes today: `ShowPicker` and `WebShare` (web.rs reads the browser; off the web they never hold) and `CustomTitleBar` (a window that draws its own title bar gets the in-window menu bar on Windows; a probe about a window holds only when the call names one, so `route()` answers the system title bar's row). The check table's `web` column is the route where the probe fails; `web-chromium` and `web-firefox` name what the harness's browsers answer ([native-ui-web.md](native-ui-web.md)). `init` reads the alert row once at start-up.
