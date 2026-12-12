# Restyle ours

Up: [SKILL.md](../SKILL.md) · See also: [theming](../../../guide/theming.md), [looks](../../../guide/looks.md), [guide page](../../../guide/widgets-hackable.md), [make a widget](widget.md)

Every number of a generic widget is a named field with a derived default, so restyle by data:

- **Precedence:** instance (`.metrics(..)`, `.tuning(..)`) over theme (`theme.parts.elastic_switch`, …) over derived.
- **Change a base** (`SwitchBase { target: 48., ..SwitchBase::DEFAULT }`, then `SwitchMetrics::derive(base)`) to move
  everything, ends flush and on whole pixels; **set one field** to move one thing.
- Three structs per widget: base (grid unit, touch target, spring damping), metrics (sizes in px), tuning (springs,
  stretch, slop). Styled widgets the OS looks dress take `.part(ButtonPart::Surface, |s| ..)` instead.
- Fields: [hackable-widgets.md](../../../docs/hackable-widgets.md); exact names: `api/parallax-widgets.txt`.
