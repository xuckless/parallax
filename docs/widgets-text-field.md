# Text field

[`parallax_widgets::text_field::TextField`](../crates/widgets/src/text_field.rs) is a single-line field: the one
examples/hello grew in Phases 4 and 6, moved into the widgets crate (Wave 19). It runs GPUI's
`EntityInputHandler` (IME composition, UTF-16 ranges, grapheme moves and deletes), Flutter's selection gestures and
overlay ([text-selection.md](text-selection.md), every target but iOS, which keeps UIKit's), and a screen reader's
reading and editing ([a11y-core.md](a11y-core.md)). Multi-line is not there yet.

## Using it

```rust
use parallax::parallax_widgets::text_field::{self, Editing, MaskPattern, TextField, TextFieldEvent};

parallax_widgets::init(cx); // once at launch (binds the field's keys), then Theme::set
let email = cx.new(|cx| TextField::new("email", cx).label("Email").placeholder("you@example.com").max_length(80));
cx.subscribe(&email, |_, field, event: &TextFieldEvent, cx| { /* Change, Submit, Select(selection) */ }).detach();
```

| Builder | What it does |
|---|---|
| `new(id, cx)` | element and accessibility id; an empty, editable field |
| `label(…)` | the accessible name (`aria_label`) |
| `placeholder(…)` | drawn dimmed while empty; the node's AccessKit `placeholder` (screen readers read it as the hint) |
| `configuration(TextInputConfiguration)` | keyboard type, autofill, IME action; `secure` makes a password field |
| `editing(Editing)` | `Editable`, `ReadOnly` or `Disabled` (also `set_editing` at runtime) |
| `max_length(n)` | at most `n` grapheme clusters |
| `mask(MaskPattern)` | formats each committed edit; a shaped mask becomes the placeholder |
| `leading(…)`, `trailing(…)` | an element before or after the text, built each render |

`text()` reads the text (a masked field's masked text: `MaskPattern::unmask` gives the raw one); `set_text` replaces
it without a `Change` event. hello's `watch_field` shows a subscription.

## What each part does

- **Editing state:** one enum, `parallax_ext::text_field_a11y::Editing`, re-exported here. `Editable` takes every
  edit. `ReadOnly` focuses, selects and copies; typing, the IME, paste, cut, deletes and screen-reader edits are
  refused (the platform is told the text did not change), `accepts_text_input` is false so no keyboard opens, and its
  toolbar offers only Copy and Select all. `Disabled` takes no focus, pointer, IME or selection, draws at the theme's
  disabled opacity, and its node is `disabled` with no editing action. A field disabled while focused blurs.
- **Secure input:** drawn as one `gpui::PASSWORD_MASKING_CHARACTER` per character (offsets map between the text and
  the masks, [element.rs](../crates/widgets/src/text_field/element.rs)); never copied or cut; its node is a
  `PasswordInput`, masked by GPUI always (patch 0081). Flutter's brief show of the last typed character is not
  ported.
- **Max length:** Flutter's `LengthLimitingTextInputFormatter`
  ([text_formatter.rs](../crates/ext/src/text_formatter.rs)). How an IME's composing text past the limit is treated
  is the behaviour table's `max_length` column ([behaviour.md](behaviour.md)): Android and Windows cut it at once,
  iOS, macOS, Linux and the web let it pass until it commits.
- **Mask:** gpui-base's [`MaskPattern`](../crates/widgets/src/text_field/mask_pattern.rs): `9` digit, `A` letter,
  `#` either, `*` anything, other characters literal; or `MaskPattern::number(separator)` for grouped numbers
  (full-width digits are normalized). An edit the mask cannot hold is refused unless the old text was already
  invalid. It applies when composition ends, not to composing text. The mask runs before the max length.
- **Events:** `Change` for every user change (refused edits are none), `Submit` on Enter (the keyboard's action key
  sends it), `Select` whenever the selection moves.

## Look

Every colour and size is a token of the app's theme ([widgets-theme.md](widgets-theme.md)), mapped in
[look.rs](../crates/widgets/src/text_field/look.rs): fill and text `background` / `foreground` (`muted` /
`muted_foreground` when disabled, as a disabled button), placeholder `muted_foreground`, caret and handles `primary`,
selection `selection`, outline `input` (`ring` while focused, always `focus_ring_width` wide so nothing shifts),
toolbar `primary` / `primary_foreground`, magnifier `selection` outlined in `border`. Sizes are the medium control's
(least height, side padding, font size scaled by the OS's text scale), `radius.md`, and the large control's height and
padding for the toolbar. The text line keeps the inherited line height, centred (the theme has no line height). hello
sets a theme in its old colours with a 48 px field and draws its fields at a 32 px line, so the caret, the IME mirror
and the glyphs its pixel checks find did not move.

## Tests

`cargo test -p parallax-widgets` ([tests.rs](../crates/widgets/src/text_field/tests.rs)), on GPUI's test platform:
`editing_rows` (typing, deletes, IME, single-line, read-only, disabled, masks, max length per enforcement),
`event_rows`, `a11y_rows` (label, placeholder, password, read-only and disabled flags), the secure drawing and copy
check, and the mouse and touch selection tables moved from hello. The mask's own tables (gpui-base's tests) are in
`mask_pattern/tests.rs`; the formatter's (Flutter's) in `cargo test -p parallax-ext text_formatter`. Live checks still
run through hello: [text-selection-tests.md](text-selection-tests.md#live-checks), [android-smoke.md](android-smoke.md),
[examples-a11y.md](examples-a11y.md).
