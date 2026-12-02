# Widget accessibility properties

Which accessibility property each widget sets, and what each platform's screen reader gets from it. The setters
are GPUI's (`StatefulInteractiveElement`), several added by our fork: [patch 0108](../patches/0108-a11y-form-properties.patch)
(`aria_has_popup`, `aria_autocomplete`, `aria_invalid`, `aria_required`, `aria_disabled`, `aria_busy`,
`aria_modal`, `aria_hidden`), [0109](../patches/0109-a11y-relations.patch) (`aria_controls`,
`aria_active_descendant_for`) and [0110](../patches/0110-a11y-modal-blocks-background.patch) (a modal node hides
what is painted under it). How the tree is built: [a11y-core.md](a11y-core.md). Widget rules: [widgets.md](widgets.md).

## Relations

- `aria_controls(id)` names the target's `accessibility_id`, so give the controlled element one, unique in the
  window (a widget derives it from its own: `"{id}-listbox"`). A closed popup's name is dropped.
- `aria_active_descendant_for(&focus_handle)` goes on the highlighted option, naming the handle that keeps keyboard
  focus (a combobox's field, a select's trigger, a menu's container). Only while that handle is focused; one
  element per frame. The tree's focus stays on the field, so typing and the IME keep working.

## Which widget sets what

| Widget (lane) | Element | Setters |
|---|---|---|
| Select (fix-lists) | trigger (`ComboBox`) | `aria_has_popup(Listbox)`, `aria_expanded`, `aria_controls(listbox)` while open, `aria_required` / `aria_invalid` from the form state |
| Select, Combobox (fix-lists) | listbox | `accessibility_id(…-listbox)`; `aria_busy` while rows load |
| Select, Combobox (fix-lists) | highlighted option | `aria_active_descendant_for(&trigger_or_field_focus)` (replaces the ancestor-only `aria_active_descendant()`, which never fired in a deferred popup) |
| Combobox (fix-lists) | field | as Select's trigger, plus `aria_autocomplete(List)` |
| DropdownMenu, ContextMenu (fix-menu) | trigger button | `aria_has_popup(Menu)`, `aria_expanded`, `aria_controls(menu)` while open |
| Menu (fix-menu) | submenu item | `aria_has_popup(Menu)` (web: wins over Flutter's guess from `expanded`) |
| Dialog, sheets (fix-dialog) | dialog node | `aria_modal(true)` in place of `a11y_synthetic_children(…set_modal())`; 0110 then hides the page under it |
| DatePicker (fix-dates) | trigger | `aria_has_popup(Dialog)` (APG date picker dialog), `aria_expanded`, `aria_controls(calendar)` |
| TextField (fix-text) | field | `aria_required`, `aria_invalid` with the message as `aria_description` |
| ScrollView, VirtualList (lists) | Refresh button | `aria_busy` while refreshing |
| VirtualList (lists) | highlighted row | `aria_active_descendant_for(&list_focus)`; the sticky header copy `aria_hidden(true)` |
| ListRow, Avatar (lists) | subtitle, value; a nameless avatar | `aria_description`, `aria_value`; `aria_hidden(true)` (decorative) |
| Popover (fix-overlay-core) | trigger | `aria_has_popup(Dialog)`, `aria_expanded`, `aria_controls` |
| Popover (fix-overlay-core) | content | `aria_hidden(true)` while it fades out closed (audit's DEFER row) |
| Button, toggles (fix-overlay-core, toggles) | control | `aria_disabled` can replace the `A11yDisabled` wrapper; Checkbox, Radio: `aria_required` / `aria_invalid` once forms have validation |
| AppBar (nav) | title | `Role::Heading` + `aria_level` (`heading_level`, 1 by default), on the large title while it shows, else the toolbar's |
| Tabs (nav) | tab list, tabs, panel | `Role::TabList` + `aria_orientation`; `Role::Tab` + `aria_selected`, `aria_position_in_set`, `aria_controls(panel)`; `Role::TabPanel` named by its tab |
| TabBar (nav) | bar, items | `Role::TabList` + `aria_orientation` (vertical on a rail); `Role::Tab` + `aria_selected`, the badge as `aria_description` |
| SegmentedControl (nav) | group, segments | `Role::RadioGroup`; `Role::RadioButton` + `aria_toggled`, `aria_selected`, `aria_position_in_set` |
| Toast (feedback) | toast | `Role::Status` + `aria_live(Polite)`, or `Role::Alert` + `Assertive` for danger; `aria_hidden` while it leaves |
| ProgressBar, Spinner (feedback) | indicator | `Role::ProgressIndicator`, `aria_numeric_value` / min / max, `aria_value` (value text); `aria_busy` and no value while endless |
| Skeleton, Badge (feedback) | shapes; the badge's child | `aria_hidden` shapes inside a busy group (`aria_busy`); the badge text as the child's `aria_description` |

## What each platform gets

"—": the platform has no such property; the widget's label, `aria_description` (read as a hint) or role carries it.

| Property | macOS (VoiceOver) | Windows (UIA) | Linux (AT-SPI) | Android (TalkBack) | iOS (VoiceOver) | Web (ARIA) |
|---|---|---|---|---|---|---|
| has popup | AXHasPopup, AXPopupValue (AK 0019) | AriaProperties haspopup | HasPopup + "haspopup" (AK 0017) | `setCanOpenPopup` | — | `aria-haspopup` |
| autocomplete | AXAutocompleteValue (AK 0019) | AriaProperties autocomplete (AK 0018) | SupportsAutocompletion + "autocomplete" (AK 0017) | — | — | `aria-autocomplete` |
| invalid | AXInvalid (AK 0019) | IsDataValidForForm false (AK 0018) | InvalidEntry (AK 0017) | `setContentInvalid` | — (description) | `aria-invalid` |
| required | AXRequired | IsRequiredForForm | Required | `setFieldRequired`, API 36+ | — | `aria-required` |
| controls | AXLinkedUIElements | ControllerFor | ControllerFor | — | — | `aria-controls` |
| active descendant | focus (consumer) | focus (consumer) | focus (consumer) | accessibility focus (consumer) | VoiceOver focus (consumer) | `aria-activedescendant` (on the IME mirror for a field) |
| busy | AXElementBusy (AK 0019) | AriaProperties busy | Busy (AK 0017) | — | — | `aria-busy` |
| modal | isAccessibilityModal + 0110 | IsModal + 0110 | Modal + 0110 | 0110 | 0110 | `aria-modal` on every dialog (Flutter) + 0110 |
| hidden | dropped | dropped | dropped | dropped | dropped | `aria-hidden` on the subtree |

"AK 00NN": [AccessKit fork patches](accesskit-fork-crates.md); "consumer": `accesskit_consumer` reports the
descendant as focused. Android, iOS and web code: [crates/android](../crates/android/src/a11y/node.rs),
[crates/web](../crates/web/src/semantics/roles.rs) (`ARIA_STATES`). Can't express: has popup, autocomplete, busy
and controls on iOS (UIAccessibility has no such trait); autocomplete, busy and controls on Android; required on
Android below API 36; `aria-modal` on a web node that is not a dialog. iOS has no tab-bar trait on tab lists yet.

## Roles the widgets use

Desktop adapters map every AccessKit role. Web ([web-a11y-roles.md](web-a11y-roles.md)): combobox, listbox, option,
tooltip, grid and gridcell are Parallax's rows (Flutter's engine has none); a `SpinButton` is an
`<input type="range">` and reads as a slider. Android: combo boxes and menus are `Spinner`s, dialogs (alert too)
`android.app.Dialog`, options and cells read their place from collection info; a tooltip node has no class. iOS:
combo boxes, menu items and clickable options and grid cells carry the Button trait; a tab list has no tab-bar
trait (an owner check by ear before adding one).
## Custom actions

`aria_custom_action(id, label, listener)` ([0120](../patches/0120-a11y-custom-actions.patch)): a row's Delete, Archive.

| Platform | What the screen reader gets | How to invoke |
|---|---|---|
| Android | an `AccessibilityAction(id + FIRST_RESOURCE_ID, label)` each (Flutter's id scheme, `node.rs`) | TalkBack menu › Actions |
| iOS | a `UIAccessibilityCustomAction` each ([custom_action.rs](../crates/ios/src/custom_action.rs), Flutter's) | swipe up or down to it, double-tap |
| macOS | an `NSAccessibilityCustomAction` each (AK 0021) | VO-Command-Space |
| Linux | AT-SPI Action entries after click, named by the label (AK 0020) | Orca's actions list, Accerciser |
| Web | a `<button aria-label=label>` each inside the element, none while disabled ([behaviors.rs](../crates/web/src/semantics/behaviors.rs); Flutter's web engine shows none) | browse to the button, activate it |
| Windows | — UIA has no custom actions | the app's context menu (Shift+F10) |

## Tests and owner checks

Setters: `form_tests`, `relations::tests`, `modal::tests` ([patch-test.sh](patch-tests.md)). Adapters: AT-SPI
`properties` (`cargo test -p parallax-accesskit-atspi-common --manifest-path build/parallax-gpui/Cargo.toml`),
Windows `properties` (CI), Android `form_states_reach_the_node_info`, web `aria_states` and the text field rows
([web-a11y.md](web-a11y.md)); custom actions: `custom_actions*` rows (macOS only built). Owed by ear: VoiceOver,
Narrator/NVDA, Orca, TalkBack on a combobox, an invalid required field, a modal dialog and a row's custom actions.
