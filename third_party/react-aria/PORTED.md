# Code ported from React Aria

React Aria ([adobe/react-spectrum](https://github.com/adobe/react-spectrum), `packages/react-aria`) is Apache-2.0
(see `LICENSE` here); `parallax-widgets` ships it as `LICENSE-REACT-ARIA`. Every file that ports or adapts React Aria
code gets one row, with what it left out (AGENTS.md porting rules 3, 4, 10 and 11 apply as for Flutter). Pinned commit:
`0621b6dddc9b9151ebbd809b3eb09b73cf26fb7c`. When it moves, diff each row's file between the pinned commit and the new
one and port the fixes.

| React Aria path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `packages/react-aria/src/overlays/calculatePosition.ts` (`getAvailableSpace`, `getMaxHeight`) | `0621b6d` | `crates/widgets/src/positioner.rs` (`available_size`, `max_size`, `window_margin`) | port (TypeScript → Rust) | placement, flip and cross-axis shift (gpui-base's positioner keeps its own), arrows, container scroll offsets and positioned containers (GPUI places in window coordinates), the user max height. Changed: the visual viewport is GPUI's window insets (safe area and on-screen keyboard) as margins; the cap is taken before measuring, from the roomier of the two sides |
| `packages/react-stately/src/utils/number.ts` (`roundToStepPrecision`) | `0621b6d` | `crates/widgets/src/slider.rs` (`round_to_step_precision`, used by `snap_to_step` and the spoken values) | port (TypeScript → Rust) | `clamp`, `snapValueToStep` (gpui-base's `snap_to_step` stays), `toFixedNumber`; the exponent-notation branch (Rust prints an `f32` without exponents) |
| `packages/react-aria/src/selection/useSelectableCollection.ts` (scroll the focused item into view on keyboard moves only) | `0621b6d` | `crates/widgets/src/select_list.rs` (`ListInput::Hover`, `ListInput::reveals`) | port (rule) | the collection, delegate and focus-strategy machinery; virtual focus and typeahead wiring (APG keys stay in `transition`) |
| `packages/react-aria/src/selection/useTypeSelect.ts` (Space extends a running search) | `0621b6d` | `crates/widgets/src/select.rs` (`TypeSpace`, `SelectState::space`) | port (rule) | the search itself (APG's type-ahead in `select_list::type_ahead`), collator matching |
| `packages/react-stately/src/combobox/useComboBoxState.ts` (`commitValue`, `allowsCustomValue`, clearing the input clears the selection, `closedDueToEmpty`, `allowsEmptyCollection`, `onInputChange`) | `0621b6d` | `crates/widgets/src/combobox.rs` (`Draft`, `settle`, `ComboboxEvent::Query`), `crates/widgets/src/select_list.rs` (`transition`'s empty rule) | port (rules as tables) | controlled `inputValue`/`selectedKey`, `menuTrigger` (`focus`, `manual`), multiple selection, form validation state, `showAllItems` on a button press (a press shows the filtered list) |
| `packages/react-aria/src/select/useSelect.ts` (`description`, `errorMessage`, `isInvalid`, `isRequired`) | `0621b6d` | `crates/widgets/src/select.rs` | port (field props) | hidden native select, form submission, validation behaviour |
| `packages/react-aria/src/interactions/useHover.ts` (ignore emulated hover after touch) | `0621b6d` | `crates/widgets/src/button.rs` (`hover_by_touch`) | port (rule) | the global `ignoreEmulatedMouseEvents` timer: GPUI names each pointer event's device (patch 0003) and the window's last input modality, so a hover a finger made is dropped by those |
