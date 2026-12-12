# Calendar parity

How [`Calendar`](widgets-calendar.md) compares with gpui-kit, Flutter and React Aria.

| Feature | gpui-kit | Flutter | React Aria | Here |
|---|---|---|---|---|
| Month grid, single and range, disabled dates, grid keys | yes | yes | yes | yes |
| Min/max limiting navigation | year range only | `firstDate`/`lastDate` | `minValue`/`maxValue` | yes (`DateBounds`) |
| Full-date cell names, localisable | no | yes | yes | yes (`day_name`) |
| Month and year views | yes | year only | no (selects) | yes, mirrored in RTL |
| Day content slot | `item` slot | `CalendarDatePicker` builder | `CalendarCell` render | yes (`day`) |
| Arrow keys inside month/year pickers | no | yes | n/a | yes (the day table as grid moves, Enter picks) |
| Escape back to the day view | no | mode toggle | n/a | yes (then the picker closes) |
| Range across disabled days refused | no | no | yes (default) | yes; `allowsNonContiguousRanges` not ported |
| Hover preview of a range | no | no | yes | deferred: pointer-only, cosmetic |
| Swipe between months | no | `PageView` | no | deferred: needs the gesture table |
| Haptic on pick, live month announcement | no | yes | live region | deferred: behaviour-table row later; full-date names cover keyboard moves |

---
*Last updated: 2026-12-11 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
