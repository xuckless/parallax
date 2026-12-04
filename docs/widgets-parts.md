# Shared parts a look can add

Rows G1, G4-G9 and G21-G28 of the Phase 10 parity table. Every part is a token in
[part_tokens.rs](../crates/widgets/src/part_tokens.rs) (`Theme::parts`) whose default is today's look, plus a
`<Widget>Part` variant the app and the theme sheet style ([widgets-styling.md](widgets-styling.md)). To add one: a
token (default off), a part variant, the one place the widget reads it, and a contract row in the widget's tests.

| Row | Token | Part | State |
|---|---|---|---|
| G1 ink | `parts.ink` (`InkKind::Ripple`, `StateLayer`) | `ButtonPart::Ink` | done on `Button`: [ink.rs](../crates/widgets/src/ink.rs), Flutter's `InkRipple`, frames only while it moves. Clipped to the part's bounds (corners not rounded). |
| G4 press morph | `parts.press_morph` | `ButtonMotion::press` | names only |
| G5 thumb | `parts.switch_thumb` | `TogglePart::ThumbIcon` | names only |
| G6 check draw-in | `parts.check` | none | names only |
| G7 track | `parts.track` | `SliderPart::{Stop, ValueLabel}`, `ProgressPart::Stop` | names only |
| G8 field | `parts.field` | `TextFieldPart::{FloatingLabel, Notch}` | names only |
| G9 menu origin | `parts.menu_open` | none | names only |
| G21 ring | `parts.ring` | none | names only |
| G22 stepper | none | `FieldPart::Stepper` | name only |
| G23 arrow | `parts.arrow` | `PopoverPart::Arrow` | names only |
| G24 `Stroke` | none | wrapper | done: [stroke.rs](../crates/widgets/src/stroke.rs) |
| G25 nested thumb | `parts.track.inner_thumb` | `SliderPart::InnerThumb` | names only |
| G26 `SideBorders` | none | wrapper | done: GPUI's style has per-side widths but one border colour, so a wrapper lays lines over the edges |
| G27 pill | `parts.pill` | `ListPart`, `MenuPart`, `SelectPart` `::SelectionPill` | names only |
| G28 arrows | `parts.scrollbar_arrows` | `ScrollbarPart::{ArrowStart, ArrowEnd}` | names only |

Glass behaviours (G13, G15 to G18) are in [widgets-glass.md](widgets-glass.md).

"Names only": the token and part exist and a theme can set them; the widget does not read them yet.
