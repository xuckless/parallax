# Dialog parity

How [`Dialog`](widgets-dialog.md) compares with gpui-kit, Flutter, Radix / React Aria and React Native's sheets, and
what is deferred.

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

---
*Last updated: 2026-12-04 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
