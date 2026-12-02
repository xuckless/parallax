# parallax-widgets

Everyday widgets for [GPUI](https://www.gpui.rs) apps, part of [Parallax](https://github.com/xuckless/parallax), with
no fixed look: select, combobox, popover, tooltip, menu, dialog, sheet, text field, date picker and calendar, slider,
switch, checkbox and radio, toasts, progress bar, spinner, skeleton and badge. Every colour, size, radius, motion and
material value comes from a theme you supply as data. Each widget works by keyboard (WAI-ARIA Authoring Practices),
touch, mouse and screen reader, and opens and closes with `parallax-motion`.

Today: the theme (`Theme::neutral` plus your changes, set with `Theme::set`), the overlay layer (`Root`, `Popup`,
`Positioner`, focus traps), `Button` and `Popover`; the rest of the list lands through the 0.3.x line. Start with
`parallax_widgets::init(cx)` and a theme; see [docs/widgets.md](https://github.com/xuckless/parallax/blob/main/docs/widgets.md).

Ports code from GPUI Kit's `gpui-base` (Apache-2.0), Flutter (BSD-3-Clause), flutter_animate (BSD-3-Clause), React Aria
(Apache-2.0) and Sonner (MIT). See `NOTICE`.
