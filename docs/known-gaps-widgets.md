# Known gaps: widgets

What the widgets still get wrong, as seen on screen. The rest: [known-gaps.md](known-gaps.md).

- **Right to left**: popups, menus, the themed select, segmented controls, the calendar and the tab bar mirror. Lists, the navigation
  drawer, the app bar, expanders, dialogs, sheets, toasts, the text in fields and every generic widget do not: GPUI's layout has no direction.
- **Screen scales between whole numbers**: at 1.25 an icon in a circle of a finger's size can sit one device pixel off its middle
  (`square` in [element.rs](../crates/icons/src/element.rs)); at 1.5 a button's word sits one device pixel above the word of a field beside it.
- **Data table**: a row's text is drawn 0.88 px too high.
- **Badge**: a count that rolls can shift by up to a pixel as it lands.

---
*Last updated: 2026-12-29 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
