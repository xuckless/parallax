# Dates and time

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Dates are `jiff` civil dates; `parallax::widgets::jiff` re-exports the crate. Each widget keeps its value in a state
entity made with the window.

`Calendar`: day, month and year views, single or range selection, bounds.

```rust demo=calendar
fn demo_calendar(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let calendar = window.use_keyed_state("calendar", cx, |window, cx| CalendarState::new(window, cx));
    Calendar::new("calendar", &calendar)
}
```

`DatePicker`: a trigger (or typed fields with `.entry(DateEntry::Field)`) plus a popover holding the calendar.

```rust demo=date_picker
fn demo_date_picker(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let picker = window.use_keyed_state("picker", cx, |window, cx| DatePickerState::new(window, cx));
    DatePicker::new("date", &picker).label("Pick a date").cleanable(true)
}
```

`TimeField`: segmented entry, one spin button per segment.

```rust demo=time_field
fn demo_time_field(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let time = window.use_keyed_state("time", cx, |window, cx| TimeFieldState::new(window, cx));
    TimeField::new("time", &time).label("Start time")
}
```

| Call | Does |
|---|---|
| `DatePickerState::set_date(date, window, cx)` | set the value |
| `DatePicker::presentation(PickerPresentation::Sheet)` | pick in a bottom sheet |
| `DatePicker::presets([DateRangePreset::single(label, date)])` | quick choices |
| `TimeFieldState::hour_cycle(HourCycle::H12, cx)` | 12-hour entry |

The operating system's own date picker: `pick_date` in [Native UI](native-ui.md).

Reference: [calendar](../docs/widgets-calendar.md), [date picker](../docs/widgets-date-picker.md),
[time field](../docs/widgets-time-field.md).

Next: [Colour picker](widgets-color.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
