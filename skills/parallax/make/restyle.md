# Restyle ours

Up: [SKILL.md](../SKILL.md) · See also: [theming](../../../guide/theming.md), [looks](../../../guide/looks.md), [guide page](../../../guide/widgets-hackable.md), [make a widget](widget.md)

Every number of a generic widget is a named field with a derived default, so restyle by data:

- **Precedence:** instance (`.metrics(..)`, `.tuning(..)`) over theme (`theme.parts.elastic_switch`, …) over derived.
- **Change a base** (`SwitchBase { target: 48., ..SwitchBase::DEFAULT }`, then `SwitchMetrics::derive(base)`) to move
  everything, ends flush and on whole pixels; **set one field** to move one thing.
- Three structs per widget: base (grid unit, touch target, spring damping), metrics (sizes in px), tuning (springs,
  stretch, slop). Styled widgets the OS looks dress take `.part(ButtonPart::Surface, |s| ..)` instead.
- **Glass** is one value: `theme.material.{bar, menu, card, tab_bar, …}`, or `.material(..)` on your own surface. Kinds:
  `BackdropMaterial::{clear_glass, stained_glass, frosted_glass, frosted_stained_glass, lens}`, `Material::{frosted, smoke, Solid}`;
  text goes on a frosted one, and `stained(..)` tells the ink for a coloured one ([liquid-glass.md](../../../docs/liquid-glass.md)).
- **Motion** is `theme.motion.{open, close, hover, toggle, glide, indicator, sheet, tab_bar}`; popups grow out of their trigger
  (`theme.parts.menu_open`), a press gives .97 (`theme.parts.press_morph.scale`); a motion of yours that may turn back:
  `Motion::keeping_speed()` ([widgets-motion.md](../../../docs/widgets-motion.md)). Only glass bounces.
- **Changing Parallax's own widgets?** Prove it with `widget-harness --check <widget>` ([widget-check.md](../../../docs/widget-check.md)).
- Fields: [hackable-widgets.md](../../../docs/hackable-widgets.md); exact names: `api/parallax-widgets.txt`.
