# Code ported from React Aria

React Aria ([adobe/react-spectrum](https://github.com/adobe/react-spectrum), `packages/react-aria`) is Apache-2.0
(see `LICENSE` here); `parallax-widgets` ships it as `LICENSE-REACT-ARIA`. Every file that ports or adapts React Aria
code gets one row, with what it left out (AGENTS.md porting rules 3, 4, 10 and 11 apply as for Flutter). Pinned commit:
`0621b6dddc9b9151ebbd809b3eb09b73cf26fb7c`. When it moves, diff each row's file between the pinned commit and the new
one and port the fixes.

| React Aria path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `packages/react-aria/src/overlays/calculatePosition.ts` (`getAvailableSpace`, `getMaxHeight`) | `0621b6d` | `crates/widgets/src/positioner.rs` (`available_size`, `max_size`, `window_margin`) | port (TypeScript → Rust) | placement, flip and cross-axis shift (gpui-base's positioner keeps its own), arrows, container scroll offsets and positioned containers (GPUI places in window coordinates), the user max height. Changed: the visual viewport is GPUI's window insets (safe area and on-screen keyboard) as margins; the cap is taken before measuring, from the roomier of the two sides |
| `packages/react-aria/src/interactions/useHover.ts` (ignore emulated hover after touch) | `0621b6d` | `crates/widgets/src/button.rs` (`hover_by_touch`) | port (rule) | the global `ignoreEmulatedMouseEvents` timer: GPUI names each pointer event's device (patch 0003) and the window's last input modality, so a hover a finger made is dropped by those |
| `packages/react-stately/src/datepicker/useDateFieldState.ts` (`PAGE_STEP`, `adjustSegment` on an empty segment, `incrementToMax`/`decrementToMin` with the 12-hour clock's 12 and 11, segment limits) | `0621b6d` | `crates/widgets/src/time_field.rs` (`Segment::page_step`, `SegmentEditor::step`, `to_edge`, `bounds`) | port (rules) | eras, time zones, calendars other than the Gregorian, `Intl` formatting and segment order (the app passes `DateOrder` and `HourCycle`), granularity beyond seconds, validation state (the picker draws invalid) |
| `packages/react-aria/src/datepicker/useDateSegment.ts` (spin button per segment named "<segment>, <field label>", value text, "Empty") | `0621b6d` | `crates/widgets/src/time_field.rs` (`render_segments`) | port (semantics) | contentEditable and its IME handling (GPUI's input handler takes typed text), iOS's textbox role override, `aria-describedby` on the first segment, literal segments in the tree (separators get no node) |
