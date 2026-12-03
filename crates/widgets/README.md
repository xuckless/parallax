# parallax-widgets

Everyday widgets for [GPUI](https://www.gpui.rs) apps, part of [Parallax](https://github.com/xuckless/parallax), with
no fixed look: select, combobox, popover, tooltip, menu, dialog, sheet, text field, date picker and calendar, slider,
switch, checkbox and radio, toasts, progress bar, spinner, skeleton and badge. Every colour, size, radius, motion and
material value comes from a theme you supply as data. Each widget works by keyboard (WAI-ARIA Authoring Practices),
touch, mouse and screen reader, and opens and closes with `parallax-motion`.

Apps depend on the `parallax` facade, which re-exports this crate as `parallax::widgets`. Start with
`parallax::widgets::init(cx)` and a theme (`Theme::neutral` plus your changes, set with `Theme::set`);
see [docs/widgets.md](https://github.com/xuckless/parallax/blob/main/docs/widgets.md).

Ports code from GPUI Kit's `gpui-base` (Apache-2.0), Flutter (BSD-3-Clause), flutter_animate (BSD-3-Clause), React Aria
(Apache-2.0) and Sonner (MIT). See `NOTICE`.
