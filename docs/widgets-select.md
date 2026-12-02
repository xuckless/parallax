# Select and combobox

[`Select`](../crates/widgets/src/select.rs) is a dropdown (WAI-ARIA APG's select-only combobox);
[`Combobox`](../crates/widgets/src/combobox.rs) is an editable one with list autocomplete and automatic selection,
its input the [`TextField`](widgets-text-field.md). Both sit on gpui-base's controlled roots, ported as
[`SelectRoot`](../crates/widgets/src/select_root.rs) and [`ComboboxRoot`](../crates/widgets/src/combobox_root.rs)
([ledger](../third_party/gpui-kit/PORTED.md)), and on the overlay layer ([widgets-overlays.md](widgets-overlays.md)).
gpui-kit's component select is the look reference.

```rust
let fruit = cx.new(|cx| SelectState::new(vec![SelectItem::new("Apple"), SelectItem::new("Kiwi").disabled(true)], Some(0), cx));
cx.subscribe(&fruit, |_, _, event: &SelectEvent, _| { /* SelectEvent::Change(ix) */ }).detach();
Select::new("fruit", &fruit).label("Fruit").placeholder("Pick a fruit").accessibility_id("fruit")

let lang = cx.new(|cx| ComboboxState::new(items, None, |cx| TextField::new("lang-field", cx).label("Language"), window, cx));
Combobox::new("lang", &lang).label("Language")   // ComboboxEvent::Change(ix); lang.read(cx).text(cx)
```

## How it decides

[select_list.rs](../crates/widgets/src/select_list.rs) holds the decisions as pure functions, each with a table test:
`transition(ListPopup, ListInput, selected, enabled) → (ListPopup, commit)` (state `Closed` or `Open { active }`;
inputs `Open(target)`, `Highlight(target)`, `Commit`, `Pick(i)`, `Cancel`; an input that does not apply comes back
unchanged), `resolve` (where `First`, `Last`, `Next`, `Previous`, `PageDown`/`PageUp`, `Selected`, `Index` land;
disabled options are skipped, moves stop at the ends, pages are ten options), `type_ahead` (APG: a new letter
searches after the active option, repeating it cycles, letters within 500 ms extend the query), and `matches`
(prefix filter). The widgets only apply the result: the reveal motion, the open-popup registration, scrolling to the
active option, focus and `Change` events.

## Keys, pointer, touch

The full tables are the doc comments on `Select` and `Combobox`. In short: Down/Alt+Down/Enter/Space open a select
on its chosen option, Up on the first, Home/End on the first/last, a letter on its match; open, arrows, Home/End,
Page Up/Down and letters move, Enter/Space/Alt+Up/Tab choose and close (Tab moves focus on), Escape closes. A
combobox filters as you type and makes the first match active; Down/Up open on the first/last match, Enter puts the
active label in the field, Escape closes, then clears; Home/End and arrows left/right are the field's caret keys.
A click or tap on the trigger (a combobox's ▾) toggles, on an option chooses, outside closes. Rows and the trigger's
hit box are at least `size.min_touch_target` tall (Button's rule); a finger dragged over the list scrolls it and
chooses nothing (GPUI's touch-to-mouse only clicks on a tap).

## Screen readers and focus

The root is a `ComboBox` node: label, value (the chosen label or placeholder; a combobox's text), expanded, a Click
action, `accessibility_id` (`<id>`; the list is `<id>-listbox`, options `<id>-option-<n>`). The list is a labelled
`ListBox` whose `ListBoxOption`s carry position and set size (GPUI lifts the size onto the list); the active option
reads as selected. An open select puts keyboard focus on the listbox, as gpui-base does, so the active option is
the accessibility focus (`aria_active_descendant`); closing gives focus back to the trigger. A combobox keeps focus
in its field.

## Look

Every value is the theme's: trigger outline `colors.input` (`ring` while focused or open), `background`/`foreground`
(`muted` when disabled), `radius.md`, the `ControlSize` row; list `material.surface`, `border`, `radius.lg`,
`shadow.md`, at most `size.list_max_height` tall; active row `accent`, chosen row `muted`, disabled row
`muted_foreground`. Open and close run `motion.open`/`close` (a jump under reduced motion).

## Known gaps

- A combobox's active option is not the accessibility focus: GPUI paints popups through `deferred`, whose a11y nodes
  hang off the window rather than the element that opened them, so the focused field is not their ancestor and the
  active-descendant claim is ignored. Fix: parent deferred a11y nodes under their opener in the fork (reserved patch
  0108, not written). A select avoids it by focusing the listbox.
- The list is as wide as the trigger from its second frame (measured through `Popup::on_position`).

Tests: `cargo test -p parallax-widgets select combobox` (APG key rows per state, rejected keys, disabled select and
options, empty list, mouse and touch, a drag, motion, the tree; gpui-base's own rows in the root files).
