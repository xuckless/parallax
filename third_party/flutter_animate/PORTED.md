# Code ported from flutter_animate

flutter_animate (gskinner/flutter_animate) is BSD-3-Clause (see `LICENSE` here, shipped as `LICENSE-FLUTTER-ANIMATE` by
`parallax-motion`). Every file that ports or adapts its code gets one row, with what it left out (AGENTS.md porting
rules 3, 4, 10 and 11 apply as for Flutter). Pinned release: `v4.5.2` (`62c12040b1e3f80403b4fbfa48649155df006eb5`).
Paths are under the repository root.

Sync rule: when a new release ships, diff each source path between the old and new tag and port the fixes.

| flutter_animate path | Tag | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `lib/src/animate.dart` (`addEffect`, defaults), `lib/src/flutter_animate.dart` (`AnimateManager`, `EffectEntry`), `lib/src/effect_list.dart`, `lib/src/effects/then_effect.dart` | `v4.5.2` | `crates/motion/src/chain.rs` | port (Rust translation) | `reparentTypes`, `restartOnHotReload`. Changed: named arguments are row modifiers (`.duration()` edits the last row); a negative delay is `Delay::Before`; `defaultDuration`/`defaultCurve` are constants; a negative computed delay clamps to 0 (Dart asserts) |
| `lib/src/animate.dart` (`Animate`, `_AnimateState`, `.animate()`), `lib/src/animate_list.dart` | `v4.5.2` | `crates/motion/src/chain/animate.rs` | port (Rust translation) | `onInit`, an external `controller`, `adapter`s (`lib/src/adapters/`), `AnimateList.ignoreTypes`, `warn`. Changed: callbacks also get the window and app; `Play::Repeat` for `onPlay: repeat`; `Animate.delay` waits on a timer; reduce motion jumps to the end (Reanimated's rule) |
| `lib/src/effects/effect.dart`, `fade_effect.dart`, `slide_effect.dart`, `move_effect.dart`, `scale_effect.dart`, `tint_effect.dart`, `shake_effect.dart`, `custom_effect.dart` | `v4.5.2` | `crates/motion/src/chain/effects.rs` | port (Rust translation) | `getOptimizedBuilder`, `getToggleBuilder`, `transformHitTests`; `scaleX`/`scaleY` and non-uniform `scale` (patch 0098 scales uniformly), shake rotation (no rotation in 0098; default shake is 5 px sideways). Tint is a quad over the element's box (no colour filter in GPUI) |
| `lib/src/effects/{blur,rotate,flip,elevation,saturate,shimmer,shader,color,box_shadow,align,crossfade,swap,toggle,visibility,listen,callback,follow_path}_effect.dart` | `v4.5.2` | — | not ported | blur, saturate, color (blend modes), shimmer and shader need a filter or shader over a subtree, which GPUI lacks; rotate and flip need rotation (0098: scale and translation only); elevation and box shadow, align, crossfade, swap, toggle, visibility, listen, callback and follow path are left for later rows (a `CustomEffect` or an `Effect` impl covers them meanwhile) |
| `test/core_test.dart`, `test/animate_list_test.dart`, `test/effects/{then,fade,slide,move,scale,tint,shake,custom,effect}_test.dart` | `v4.5.2` | `crates/motion/src/chain/tests.rs` | oracle (table rows, Flutter test names) | `warn`, the list-length checks, `scale` (non-uniform), `scaleX`/`scaleY`, shake's rotation half; `delayed animate`, `CustomEffect: core` and `AnimateList: core` (with an interval) run as GPUI test-platform rows |
