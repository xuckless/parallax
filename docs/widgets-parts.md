# Shared parts a look can add

Rows G1, G4-G9 and G21-G28 of the Phase 10 parity table. Every part is a token in
[part_tokens.rs](../crates/widgets/src/part_tokens.rs) (`Theme::parts`) whose default is today's look, plus a
`<Widget>Part` variant the app and the theme sheet style ([widgets-styling.md](widgets-styling.md)). To add one: a
token (default off), a part variant, the one place the widget reads it, and a contract row in the widget's tests.

| Row | Token | Part | State |
|---|---|---|---|
| G1 ink | `parts.ink` (`InkKind::Ripple`, `StateLayer`) | none (the token turns it on) | done on `Button`, `SegmentedControl` segments, `ListRow`, `MenuItem` rows, `Tabs`, `TabBar` items and select options, all through `ink::pressable`: [ink.rs](../crates/widgets/src/ink.rs), Flutter's `InkRipple`, frames only while it moves. Clipped to the part's bounds (corners not rounded). A widget that tracks hover passes it; the others let the layer track the pointer. |
| G4 press morph | `parts.press_morph` | `ButtonMotion::press`, `SegmentedMotion::press` | done on `Button` and `SegmentedControl` segments: [press_morph.rs](../crates/widgets/src/press_morph.rs), the radius runs rest to pressed on `theme.motion.toggle`, frames only while it moves. |
| G5 thumb | `parts.switch_thumb` (width × height for off, on, pressed, hover) | `TogglePart::ThumbIcon` | done on `Switch`: the thumb's size heads for its state's on `ToggleMotion::thumb`, centred on the round thumb's path; `icon` wraps the slot element in the `ThumbIcon` part. |
| G6 check draw-in | `parts.check` | none | done on `Checkbox`: the fill fills over the first half of `ToggleMotion::check`, the tick draws over the second. |
| G7 track | `parts.track` (`gap`, `progress_gap`, `stop_size`, `value_label`, `thumb_width`, `indicator_thickness`) | `SliderPart::{Stop, ValueLabel}`, `ProgressPart::Stop` | done on `Slider` and `ProgressBar`: a gap cuts the track into pieces around the thumbs (a bar thumb via `thumb_width`); stop dots; the value label shows over a held thumb; the indicator may be thicker than the track. |
| G8 field | `parts.field` | `TextFieldPart::{FloatingLabel, Notch}` | names only |
| G9 menu origin | `parts.menu_open` | none | names only |
| G21 ring | `parts.ring` | none | names only |
| G22 stepper | none | `FieldPart::Stepper` | name only |
| G23 arrow | `parts.arrow` | `PopoverPart::Arrow` | names only |
| G24 `Stroke` | none | wrapper | done: [stroke.rs](../crates/widgets/src/stroke.rs) |
| G25 nested thumb | `parts.track.inner_thumb` | `SliderPart::InnerThumb` | done on `Slider`: an inner dot in the thumb, styled per state. |
| G26 `SideBorders` | none | wrapper | done: GPUI's style has per-side widths but one border colour, so a wrapper lays lines over the edges |
| G27 pill | `parts.pill` | `ListPart`, `MenuPart`, `SelectPart` `::SelectionPill` | names only |
| G28 arrows | `parts.scrollbar_arrows` | `ScrollbarPart::{ArrowStart, ArrowEnd}` | names only |

Glass behaviours (G13, G15 to G18) are in [widgets-glass.md](widgets-glass.md).

Rows marked done are wired and has a contract row in [parts_contract.rs](../crates/widgets/src/parts_contract.rs) or its widget's tests; rows G8, G9, G21-G23, G27, G28 are still names only (the token and part exist and a theme can set them; the widget does not read them yet).
