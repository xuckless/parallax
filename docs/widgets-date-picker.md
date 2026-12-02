# Date picker

[`DatePicker`](../crates/widgets/src/date_picker.rs), ported from gpui-base's `date_picker.rs` with gpui-kit's styled
picker (`crates/component/src/time/date_picker.rs`) for its state ([ledger](../third_party/gpui-kit/PORTED.md)). The
popover holds a [Calendar](widgets-calendar.md); typed entry uses a [DateField](widgets-time-field.md).

```rust
let picker = cx.new(|cx| DatePickerState::new(window, cx)       // ::range for a start and an end
    .date_format("%d %b %Y")                                     // jiff strftime; %Y-%m-%d by default
    .bounds(DateBounds::new(Some(min), Some(max)), cx)           // paging and typing stop there
    .date_order(DateOrder::Dmy, cx));                            // typed segments' order
cx.subscribe(&picker, |_, _, DatePickerEvent::Change(date), _| …);
DatePicker::new("due", &picker).label("Due date").cleanable(true).entry(DateEntry::Field)
    .presets([DateRangePreset::single("Christmas", christmas)]).calendar_label(|kind, value| …)
```

The state keeps the **committed** value (`date()`) apart from the calendar's draft: the first pick of a new range,
paging, or Escape changes nothing until a pick completes; closing puts the committed value back into the calendar.
`set_date` sets it without an event; a pick, preset, typed date or clear emits `Change`. `set_year_range` and
`bounds` reach the calendar.

## Input

| Input | Result |
|---|---|
| Click, tap, Enter or Space on the trigger (or the calendar button) | Opens the popover; focus goes to the calendar's keyboard day |
| Calendar keys, click, tap | As [the calendar](widgets-calendar.md); a complete pick commits, closes and returns focus |
| A preset | Commits its value (a reversed range is refused) and closes |
| Escape, a press outside | Closes unchanged; focus returns to the trigger |
| Delete / Backspace on the trigger, the clear button | Empties a `cleanable` picker (emits `Change`) |
| Digits in a typed field (`DateEntry::Field`) | A complete date inside the bounds commits; one outside reads invalid and is not committed |

## Screen readers

The trigger is a `ComboBox` named "label, value", `has_popup` dialog, expanded while open; the popover is a `Dialog`
named by the label. With typed entry the picker is a `Group` named by the label holding the field (spin buttons, see
[widgets-time-field.md](widgets-time-field.md)), the calendar button and the clear button ("Clear", `clear_label`).
Ids from `accessibility_id("due")`: `due`, `due-calendar` (see the calendar), `due-clear`, `due-preset-<n>`,
`due-button`, `due-field`, `due-field-end`.

## Look, parts and motion

[The styling contract](widgets-styling.md). Parts: `Trigger` (`Selected` while open, `Disabled`), `CalendarButton`,
`ClearButton`, `Preset` (button surfaces: `Hovered`, `Pressed`, `FocusVisible`, `Selected`, `Disabled`), `Surface`
(the popover's panel). `DatePickerMotion`: `open`, `close` (`theme.motion.open` / `close`); the month change is the
calendar's `page`. Slots and inner widgets: `value(|date, …| …)` draws the trigger's content; `calendar(|c| …)` and
`field(|f| …)` customise the calendar and the typed fields (their parts, motion, day and segment slots).

The popover flips above the trigger and keeps clear of the safe area and on-screen keyboard
([widgets-overlays.md](widgets-overlays.md)); with two months on a phone, prefer `number_of_months(1)`.

## Parity

| Feature | gpui-kit | Flutter | React Aria | Here |
|---|---|---|---|---|
| Popover calendar, single and range | yes | dialog | yes | yes |
| Committed value; Escape restores | yes | dialog cancel | yes | yes |
| Clear button, Delete | `cleanable` | no | segment clear | yes (`cleanable`) |
| Presets | yes | no | no | yes (single, range) |
| Typed entry | no | input mode | `DateField` | yes (`DateEntry::Field`) |
| Min/max, year range | year range | `firstDate`/`lastDate` | `minValue`/`maxValue` | yes |
| Localised labels | `t!` | yes | yes | yes (labelers) |
| Time of day in the popup | `time_precision` | `showTimePicker` | granularity | deferred: `TimeField` exists; a `DateTime` value is next |
| Bottom sheet / full screen on phones | no | full-screen range | tray | deferred: recommend `Modals` sheet presentation; sheets are the dialog lane's |
| Native OS picker | no | no | n/a | Phase 9 |
| OK / Cancel buttons | no | yes | no | not applicable: commits on pick (APG) |

Tests: `cargo test -p parallax-widgets -- date_picker` (APG dialog rows, committed value and Escape, clear, presets,
labels, typed entry and bounds, styling and motion rows).
