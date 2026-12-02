# Calendar and date picker

[`Calendar`](../crates/widgets/src/calendar.rs) and [`DatePicker`](../crates/widgets/src/date_picker.rs), ported from
gpui-base's `calendar.rs` and `date_picker.rs` ([ledger](../third_party/gpui-kit/PORTED.md)). Overview:
[widgets.md](widgets.md). Dates are [jiff](https://docs.rs/jiff) `civil::Date`s (gpui-base's choice, MIT or Unlicense),
re-exported as `parallax_widgets::jiff`. Today comes from the system time zone; on the web from the browser (jiff's
`js` feature, set for wasm32 in the crate's manifest, as gpui-base does).

```rust
let picker = cx.new(|cx| DatePickerState::new(window, cx)           // ::range for a start and an end
    .date_format("%d %b %Y")                                         // jiff strftime; %Y-%m-%d by default
    .disabled_matcher(Matcher::interval(Some(min), Some(max)), cx)); // min/max; also weekdays, ranges, closures
cx.subscribe(&picker, |_, _, DatePickerEvent::Change(date), _| …);
DatePicker::new("due", &picker).label("Due date").first_day_of_week(Weekday::Monday)
```

A bare `Calendar::new(id, &calendar_state)` shows the same calendar inline; it emits `CalendarEvent::Selected` on a
complete pick. `Date` is `Single(Option<date>)` or `Range(start, end)`: the first pick starts a range, a later day
completes it, an earlier one restarts it.

## Input

| Input | Result |
|---|---|
| Click, tap, Enter or Space on the trigger | Opens the popover dialog; focus goes to the calendar, its keyboard day on the value (else today) |
| ← → | Previous / next day (mirrored when `LayoutDirection::Rtl`) |
| ↑ ↓ | Same weekday, previous / next week |
| Home / End | First / last day of the week, by `first_day_of_week` |
| PageUp / PageDown | Same day, previous / next month (31 March → 29 February in a leap year) |
| Shift+PageUp / Shift+PageDown | Same day, previous / next year (29 February → 28 February) |
| Enter, Space, click or tap on a day | Picks it (not if disabled); a complete pick closes the picker and returns focus to the trigger |
| Escape | Closes without picking; focus returns to the trigger |
| Header buttons | Previous / next month (a page of years in the year view), month and year pickers |

Automation and tests: `Calendar::accessibility_id("cal")` names the root `cal` and its parts `cal-prev`, `cal-next`,
`cal-month`, `cal-year`, `cal-grid-<n>`, `cal-<date>` (days of a shown month), `cal-month-<m>`, `cal-year-<y>`;
`DatePicker::accessibility_id("due")` names the trigger `due` and its calendar `due-calendar`. `DatePicker::track_focus`
takes an app-owned focus handle for the trigger.

Moving past the shown month pages to the keyboard day's month. Keys are one table (`DAY_KEYS`: key, shift → move);
add a key with a row. The calendar is one tab stop; header buttons are ordinary `Button`s.

## Screen readers

Each month is a `Grid` named by its heading ("September 2026"), with a `Row` of seven `ColumnHeader`s and a `Row`
per week of `GridCell`s. A cell is named by its ISO date, reads as selected when picked or inside the range, as
disabled when the matcher disables it, and today's carries the description "Today". The keyboard day is the active
descendant, so it is the focused node while the calendar has focus. The trigger is a `ComboBox` named
"label, value", expanded while open, offering Click; the popover is a `Dialog` named by the label.

## Look and locale

Every look is the theme's: a day cell's hit area is at least `size.min_touch_target` (48 px on Linux, 44 on iOS),
its visible box `size.controls[Medium]`; tones by priority (one table, `DayTone::colors`): picked end `primary`,
inside a range `accent`, outside the month or disabled `muted_foreground`, today `secondary`, others `foreground`;
the keyboard day has the `ring` border while focused. The header and pickers are ghost `Button`s.

Labels default to English month names and two-letter weekdays. `Calendar::label(|kind, value| …)` names every item
(`CalendarItemKind`: months, weekdays, previous/next, today) for another language; the first day of the week is
`first_day_of_week`. As in gpui-base there is no locale lookup: the app passes both.

Not ported: gpui-base's app-owned item slot (the theme draws items), gpui-kit's time field, presets and clear button.
gpui-base has no swipe between months, so neither has this.

Tests: `cargo test -p parallax-widgets -- calendar date_picker` (gpui-base's rows, the key table with month, year and
leap-year rows, matchers, mouse, touch and tree rows).
