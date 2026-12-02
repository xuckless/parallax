# Styling and motion contract

Every [parallax-widgets](widgets.md) widget's look and motion can be changed by the app; nothing is locked in. The
shared pieces live in [state_style.rs](../crates/widgets/src/state_style.rs): `State`, `PartStyles<P>`, `StateStyle`,
`Customize<T>`. [`Button`](../crates/widgets/src/button.rs) is the reference implementation.

## Layering (one fixed order)

theme defaults → instance style (GPUI `Styled` on the widget) → part style → active state styles in `State` order
(`Hovered`, `Pressed`, `Focused`, `FocusVisible`, `Selected`, `Checked`, `Mixed`, `Open`, `Invalid`, `Busy`, `ReadOnly`,
`ScrolledUnder`) → `Disabled` last. A later
layer wins only for the fields it sets.

## What an app can change

| Piece | API | Example |
|---|---|---|
| Root box | GPUI `Styled` on the widget: padding, margin, flex and alignment, gap, size and min/max, borders, radius, background, shadow, opacity, text style | `Button::new("go").w(px(160.)).mt(px(8.))` |
| A part | `.part(<Widget>Part::X, \|s\| …)`: every visible piece is a variant of the widget's `pub enum <Widget>Part` | `.part(ButtonPart::Surface, \|s\| s.rounded_full().px(px(24.)))` |
| A part in a state | `.part_state(part, State::X, \|s\| …)` | `.part_state(ButtonPart::Surface, State::Hovered, \|s\| s.bg(gold))` |
| Motion | `.motion(\|m\| …)` on `pub struct <Widget>Motion`: one named `parallax_motion::Transition` (tween + curve, spring) per transition, defaulting to `theme.motion` | `.motion(\|m\| m.hover(Spring::SNAPPY))` |
| Content | slots: the app passes its own element wherever a widget shows content (trigger, item row, indicator, icon); custom painting is GPUI's `canvas` inside a slot | `Popover::trigger(my_button)` |
| Everything at once | the theme's tokens ([widgets-theme.md](widgets-theme.md)), including `theme.motion` for every widget's default transitions | `theme.motion.open = Spring::SNAPPY.into()` |

Reduce motion still applies to an override: widgets build their `Motion`s with `theme.motion.reduce_motion`, and
parallax-motion's reduce-motion table ([motion-values.md](motion-values.md#reduce-motion)) decides; an app's
transition never bypasses it. Custom shaders have no per-element hook in GPUI; Phase 10's material renderer is
where one goes (`Material::Solid` until then).

## Writing a widget to the contract

1. `pub enum <Widget>Part` naming each visible piece; store `parts: PartStyles<<Widget>Part>`; give the widget
   `.part(…)` and `.part_state(…)` builders that forward to it.
2. While rendering, collect the active `State`s and refine each part with `parts.resolve(part, &states)` after the
   theme look and the instance style. States GPUI applies while painting (`.group_active`, `.focus_visible`,
   `.hover`) take `parts.state_style(part, state)` inside that closure, after the theme's own value.
3. `pub struct <Widget>Motion` with one `pub` field per transition, `from_theme(&theme.motion)` and a builder method
   per field; store `motion: Option<Customize<<Widget>Motion>>` and apply it on top of `from_theme` each render.
4. Disabled, busy and other modes are one enum derived in one place (`Button`'s `Activity`), mapped to a `State`.
5. Tests, as table rows: (a) a root style, (b) a part style, (c) a part × state style (outside its state it does
   nothing) and (d) a motion override each take effect, read from layout or from frames the motion asks for
   (`button::tests::root_part_and_state_styles_take_effect_in_the_shared_order`, `a_motion_override_takes_effect`).
6. Docs: the widget's `docs/widgets-*.md` lists its parts, the states it sets and its motion fields in a short table,
   and links here.
