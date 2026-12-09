# Widget check results: causes

What fixed the Linux failures and why the remaining rows fail, split out of [widgets-checks-results.md](widgets-checks-results.md) (Gate 8 evidence).

## What fixed the x11 and Wayland failures (`wave-19-g8-linux`)

| Rows | Cause | Fix |
|---|---|---|
| tab bar, time field, date-time picker, virtual-list tap | below the 700 px Weston output: pointer and touch missed them, and so did a screen reader's Click (GPUI's fallback clicks at the node's centre) | a 1200 px tall output |
| select, spin button, slider values | AccessKit's AT-SPI adapter dropped non-text values | AccessKit patch 0022 (`valuetext`) |
| editable combo box value | the checker read `valuetext` only; the field has the Text interface | a11y-atspi.py reads its text |
| switch-row value (`row-bluetooth`) | a button's value is not read on AT-SPI | `Accessory::Switch`: the row is one switch with its state |
| virtual list keyboard focus | every AccessKit adapter puts focus on the active descendant | the table's `focus` is that row |

## Why the failures fail

| Rows | Targets | Cause | Owner |
|---|---|---|---|
| editable combo box role, app bar keyboard row | Firefox | runs before fix2-shared's (role) and fix2-nav's (push focus) merge | merge |


---
*Last updated: 2026-12-04 · Audited for Parallax 0.7.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
