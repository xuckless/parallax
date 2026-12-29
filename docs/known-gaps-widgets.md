# Known gaps: widgets

What the widgets still get wrong, as seen on screen. The rest: [known-gaps.md](known-gaps.md).

- **Right to left**: popups, menus, the themed select, segmented controls, the calendar and the tab bar mirror. Lists, the navigation
  drawer, the app bar, expanders, dialogs, sheets, toasts, the text in fields and every generic widget do not: GPUI's layout has no direction.
- **Text at twice its size**: the calendar's days touch, the segmented control's track is lower than its thumb, and a combobox's arrow
  stands above the middle of its field. At 1.5 all are right.
- **Low window**: an open generic select runs off the window's bottom instead of scrolling.
---
*Last updated: 2026-12-28 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
