# Theme, text, spacing and layout

Up: [SKILL.md](../SKILL.md) · See also: [forms, grids, navigation](structure.md), [theming](../../../guide/theming.md), [widgets](widgets.md)

**Theme through data**: `Theme::neutral(appearance, &row).set(cx)` or a look,
`Look::X.theme(appearance, &row).set(cx)`. Never hard-code a colour or size in a widget; change a token, or
restyle a part with `.part(...)`. Controls are [32 px under a mouse](../../../docs/widgets-sizing.md);
`Theme::neutral_sized(appearance, &row, &Sizing::design(&row))` keeps 0.10's sizes (`parallax::widgets::Sizing`).
A rounded element with `overflow_hidden` clips to its corners.

**Text and spacing by role**: `Heading::h1("…")`, `Text::body` / `muted` / `caption` / `mono`, `Prose::new([..])`
set size, line height, colour and the OS text scale for you (no `text_size(px(..) * scale)`); gaps and padding
come from `Space::{Inline, Tight, Related, Group, Section, Page}.px(window, cx)`, sized by the device's density (touch screen or fine pointer, probed once at start)
([widgets-typography.md](../../../docs/widgets-typography.md), [widgets-space.md](../../../docs/widgets-space.md)).

**Containers own spacing**: widgets have no outer margin; lay them out with `VStack::new(Space::Related)`,
`HStack`, `Cluster` (wraps), `Section::new("Title").description(…)`, `Spacer`, `Divider::horizontal()` and
`Split::horizontal(id, a, b)`. A scroll view or list that should take the rest of a stack and scroll goes in with
`.fill(…)`, not `.child(…)` ([widgets-layout.md](../../../docs/widgets-layout.md)).

**Controls size themselves**: no `.width(px(..))` needed. Buttons, badges and a bare switch hug; sliders, fields,
selects, cards and a switch or checkbox with `.label(…)` fill the column (cap with `.max_w(320.)`). Long labels
cut with an ellipsis. A label beside controls in an `HStack`: `Text::body("Email").cap_trimmed()` shares their
baseline ([widgets-fluid.md](../../../docs/widgets-fluid.md)).

**Surface depth**: a container's `.content(|tier, window, cx| …)` hands you the tier inside it; pass it to the
controls: `Card::new("c").content(|tier, _, _| Switch::new("s", on).tier(tier))` (a nested container takes
`.tier(tier)`; Popover: `.content_on`). Controls with no tier are Ground
([widgets-surface.md](../../../docs/widgets-surface.md)).

**The OS's settings**: `Theme::sync_neutral(window, cx, row)`, or `Theme::sync_window_and_contrast(window, cx, row, build)` for a
theme of your own, follows light, dark, more contrast and the screen; `parallax::app` has it. Text size, reduced motion and less
transparency are followed by the widgets themselves.

**Corners** are `theme.radius.{sm, md, lg, dialog, card, full}`, shares of the control's height: read them, never type one
([corner shapes](../../../docs/corner-shapes.md)).

**Check a layout by eye**: in a debug build press Ctrl/Cmd+Shift+I (Alt+Shift+I on the web) in any `Root`
window, then **Pick an element**: padding, gaps, baselines, small tap targets, low contrast and overflow are painted
([inspector.md](../../../docs/inspector.md)).
