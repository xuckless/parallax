# Motion chains, entering and exiting

`parallax_motion::chain` ([chain.rs](../crates/motion/src/chain.rs)); overview in [motion.md](motion.md). Ports
flutter_animate v4.5.2 ([ledger](../third_party/flutter_animate/PORTED.md)) and Reanimated 4.8.0's layout presets
([ledger](../third_party/reanimated/PORTED.md)).

## Chains as data

```rust
div().animate(("card", played))          // AnimateExt; a new id replays the chain
    .fade_in().duration(ms(300))         // one row; `.delay/.early/.duration/.curve` edit the last row
    .then().move_x(px(0.), px(160.)).curve(Curves::EASE_IN_OUT)
    .then().scale(1., 1.6)
    .on_complete(|controller, _, _| { controller.reverse(None).ok(); })
```

- **Rows.** `Effects` is a `Vec<EffectRow>` (kind, delay, duration, curve). `resolve` is `Animate.addEffect`'s rule: a
  row without a delay, duration or curve takes the previous row's (first: 0, 300 ms, linear); `then()` makes the
  previous row's end plus its own delay the baseline; `.early(d)` is a negative delay. `Effects` is reusable data:
  `.add_effects(chain)` on any `Animate`, `AnimateList` or `Effects` (the `Chain` trait).
- **Effects** (flutter_animate defaults): `fade`/`fade_in`/`fade_out`, `slide`/`slide_x`/`slide_y` (fractions of
  the size), `move_`/`move_x`/`move_y` (pixels), `scale` (uniform: flutter_animate's `scaleXY`), `tint`/`untint`,
  `shake`/`shake_x`/`shake_y`, `custom(begin, end, |child, value, window| …)`, `effect()` (timing only). Your own:
  `impl Effect` with a `look` (opacity, translate, slide, scale, tint) or a whole `build`; add it with `add_effect`.
- **Drawing.** Each effect wraps the child in one layout-transparent `Layer`: opacity is patch 0097's subtree
  opacity, moves are the element offset (hit tests follow, as Flutter's `transformHitTests: true`), scale is patch
  0098's paint transform about the centre (hit tests stay on the layout box), tint a quad over the box. Effects nest
  in row order, so a later scale also scales an earlier move, as in Flutter.
- **Controls** (`Controlled`): `on_play`, `on_complete` (both get the `AnimationController`, window and app),
  `auto_play`, `animate_delay` (Flutter's `Animate.delay`: a timer, no frames while waiting), `target` (animate to a
  position whenever it changes), `value`, `repeat(reverse)`, `reduce_motion`.
- **Lists.** `AnimateList::new(id, children)` or `children.animate_list(id, interval)`: the same chain on every
  child, child `i` starting `interval * i` later; use it as `div().children(list)`.

## Entering and exiting presets

`use parallax_motion::chain::Preset::*;` then `FadeIn.duration(300).delay(100).springify()`. A `Preset` is one row of
data: its tracks (opacity, x, y, scale), where each starts, the keyframes it passes; `Effects::from(preset)` turns it
into chain rows (`Chain::add_effects` and `Presence` take it directly). Modifiers (`AnimationBuilder`): `duration`,
`delay` (ms, as Reanimated), `easing` (default in-out quad), `springify` (a spring curve sampled once, lasting until
the spring rests; `stiffness`, `damping`, `damping_ratio`, `mass`, `overshoot_clamping`, `energy_threshold`;
`springify().duration(ms)` is the duration form), `with_initial_values(Values { opacity, translate_x, … })`.
Presets: `Fade{In,Out}{,Right,Left,Up,Down}`, `Slide{In,Out}{Right,Left,Up,Down}`, `Zoom{In,Out}{,Left,Right,Up,Down}`,
`Bounce{In,Out}{,Down,Up,Left,Right}`. Bounce's keyframes nest as flutter_animate effects (a later scale multiplies
by its ratio, a later move adds its difference), so the composite passes Reanimated's 1.2, 0.9, 1.1, 1. Positions
are offsets from the layout place, a window size for `Slide*`. Not ported (rotation, skew, one-axis scale): see the
ledger.

## `Presence`: keeping a removed child

```rust
Presence::new("toasts", div().flex().flex_col())
    .entering(FadeInRight.springify())
    .exiting(ZoomOut.duration(250))
    .children(toasts.iter().map(|t| (ElementId::from(("toast", t.id)), builder(t))))
```

GPUI elements live one frame, so the host stores each child's builder (`Rc<dyn Fn(&mut Window, &mut App) ->
AnyElement>`) in its element state. Each frame [`merge`](../crates/motion/src/chain/presence.rs) lines the app's keys
up with the last frame's: a new key enters; a missing key keeps its last builder and plays `exiting` in its old place
(after the child it followed); when that chain completes it sets a flag and asks for one frame, which drops it; a key
that comes back while exiting enters again. Without `exiting` a child goes at once. Like framer's `AnimatePresence`
and Reanimated's layout animations; siblings jump when it goes (a layout transition smooths that).

## Frames and reduce motion

A chain is one parallax-motion `AnimationController` over the chain's length, in the element's state (no second
ticker): it asks for frames only while it runs, so once every chain ends the window gets none (tested on GPUI's test
platform, and the demo's idle check). Under reduce motion (`ReduceMotion`, default the OS setting) a running chain
jumps to where it is heading (`target`, or the end) and `on_complete` fires, as Reanimated does.

## Tests

[chain/tests.rs](../crates/motion/src/chain/tests.rs): flutter_animate's tests as rows named after them, the preset
rows (keyframes at their times), the merge table, and test-platform runs (custom effect, `Animate.delay`, reduce
motion, `AnimateList` stagger, `Presence` exit). Run: `cargo test -p parallax-motion chain`.
