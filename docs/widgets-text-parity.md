# Text field parity

`TextField` / its multi-line mode against gpui-kit (`crates/base/src/input`, `crates/component/src/input`), Flutter
3.50.1 (`TextField` / `EditableText`), iOS `UITextField` / `UITextView`, Android `EditText`, React Native
`TextInput` and React Aria (`useTextField`). ✓ present; — deferred, with why. Keys: [widgets-text-keys.md](widgets-text-keys.md).

| Feature | Parallax | Seen in | Note |
|---|---|---|---|
| Single line, horizontal scroll, caret kept in view | ✓ | all | |
| Multi-line: wrap, min/max rows auto-grow, then scroll | ✓ | all (Flutter `minLines`/`maxLines`, RN `multiline`, gpui-kit textarea) | Flutter's `expands` (fill the parent): — use a min-rows height |
| Enter breaks the line, a chosen chord submits | ✓ | Flutter (`textInputAction`), gpui-kit (`Enter { secondary }`), RN (`submitBehavior`) | |
| Per-OS keys, every Flutter shortcut, Cocoa Ctrl keys | ✓ | Flutter, native | numpad rows, `continuesAtWrap`: — (GPUI names no numpad keys) |
| Undo / redo with 500 ms grouping | ✓ | Flutter (`UndoHistory`), native, gpui-kit | iOS shake-to-undo and the system `UndoManager`: — (no GPUI hook) |
| Clipboard keys and toolbar | ✓ | all | |
| Touch selection: tap, double tap word, long press, handles, magnifier | ✓ | Flutter, native | Android: Flutter's ported engine; iOS: UIKit's `UITextInteraction` |
| Touch menu: Cut, Copy, Paste, Select all | ✓ | all | Android draws Flutter's toolbar; iOS shows UIKit's edit menu (also Delete, AutoFill, and Look Up / Translate / Share where UIKit offers them) |
| Android toolbar Share | ✓ | Flutter (`shareEnabled`), Android `EditText` | Flutter's `PlatformPlugin.share` (an `ACTION_SEND` chooser) over JNI; only for a non-blank, unobscured selection |
| Android process-text (Translate) and autofill toolbar items | — | Android `EditText` (ActionMode), Flutter (`ProcessTextService`) | needs a `PROCESS_TEXT` query and result bridge; Share covers sending text on |
| Secure text, runtime show / hide | ✓ | all | Flutter's brief show of the last typed character: — (not ported) |
| Placeholder, helper text, error message, required | ✓ | Flutter (`InputDecoration`), React Aria | |
| Max length, input mask | ✓ | Flutter, gpui-kit | character counter: — the app draws it from `text()` |
| Focus / blur events, programmatic focus and selection | ✓ | all | |
| Read-only, disabled | ✓ | all | |
| Caret blink, steady while typing | ✓ | all | |
| Scroll a focused field above the on-screen keyboard | ✓ | Flutter (`scrollPadding`), native | patch 0111 |
| IME composition (CJK, Gboard words) | ✓ | all | per target: [android-text-input.md](android-text-input.md), [ios-text-input.md](ios-text-input.md), [web-text-input.md](web-text-input.md) |
| Screen reader: role, value, line runs, selection, editing, invalid, required, description | ✓ | all | |
| Finger drag scrolls overflowing text (fling, hand-off to the page at the edge) | ✓ | all | GPUI's scroll view with the platform's physics; patch 0111 chains scrolls |
| Clear button | — | gpui-kit (`cleanable`), React Aria SearchField | `trailing` + `set_text` builds it |
| Spell check, autocorrect underline, inline completion | — | native, gpui-kit (spelling) | the platform's IME corrects; no GPUI spelling hook |
| Rich text, code editing, search | — | gpui-kit editor | not a form field (Zed's editor is GPL) |
| Number, OTP, search inputs | — | gpui-kit | separate widgets, later phase |

---
*Last updated: 2026-12-04 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
