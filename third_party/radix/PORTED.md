# Code ported from Radix Primitives

Radix Primitives ([radix-ui/primitives](https://github.com/radix-ui/primitives)) is MIT (see `LICENSE` here);
`parallax-widgets` ships it as `LICENSE-RADIX`. Every file that ports or adapts Radix code gets one row, with what it
left out (AGENTS.md porting rules 3, 4, 10 and 11 apply as for Flutter). Pinned commit:
`eb3a2b7091293e27df8f9ba906632d8daa3d81a3`. When it moves, diff each row's file between the pinned commit and the new
one and port the fixes.

| Radix path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `packages/react/slider/src/slider.tsx` (`getLabel`) | `eb3a2b7` | `crates/widgets/src/slider.rs` (`Thumb::name`, `thumb_label`) | port (TypeScript → Rust) | the "Value n of m" label for more than two thumbs (a slider here has one or two). Changed: the name follows the slider's label ("Price, Minimum") when the app gives one |
