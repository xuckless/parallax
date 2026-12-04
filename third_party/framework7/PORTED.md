# Values ported from Framework7

Framework7 is MIT (see `LICENSE` here). Pinned commit: `98e6fa4` (master, 2026-12-04). Only iOS-theme variables (sizes and
radii) are taken, as constants; no style sheet or component code.

| Framework7 path | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `src/core/components/{toggle,range,toolbar,navbar,dialog,actions,popover,list,sheet,button}/*-vars.less` and `toggle-ios.less` (`.ios-vars` blocks: toggle 64 × 28 with a 38 × 24 knob and 1.4 pressed scale, range bar 6 and knob 38 × 24, toolbar 64, tabbar icon 28 and label 12, dialog, actions, popover and sheet radius 32, list inset radius 24 and row 52, button heights 28, 34, 48) | `98e6fa4` | `plugins/presets/src/liquid27.rs` | port (values, Rust) | every colour, font, margin and md-theme variable; the Less mixins and components |
