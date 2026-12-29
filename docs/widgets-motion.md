# How the widgets move

The neutral look's motion, one place for its numbers (`theme.motion`, [theme_tokens.rs](../crates/widgets/src/theme_tokens.rs);
`theme.feedback.motion` for toasts and progress). The OS looks keep their own.

**The rule.** What moves is one kind of spring, critically damped: it lands without passing its place, and turned back it goes
on from where it is at the speed it has. What only changes colour is a short curve. Exits are about 20 % shorter. Only glass
bounces, a little, under a press ([widgets-glass.md](widgets-glass.md)). Reduced motion lands at once.

| Token | Time | Moves |
|---|---|---|
| `open`, `close` | 180, 140 ms | popups, dialogs, tooltips |
| `indicator`, `fast_spatial` | 190 ms | a tab's line, a segment's thumb; a pressed button in a group, a folding toolbar, an icon that becomes another |
| `toggle`, `glide` | 150 ms | a switch's thumb, a tick, a press; a slider's thumb after a press or a key |
| `hover` | 90 ms, cubic (.22, 1, .36, 1) | a colour under the pointer, a slider's thumb growing |
| `swipe`, toasts, progress | 220 ms | a swiped row, a toast coming in, a value |
| `sheet`, `sheet_close` | 330, 264 ms | sheets and drawers, across a good part of the window |
| `tab_bar` | its own | the tab bar; `None`: it follows `indicator`, `glide`, `hover`, `toggle` |

A time is where 99 % of the way is done. They are the owner's, tuned in an app of his. Longer than there: `toggle` (a 14 px
thumb would cross in three frames) and `sheet` (it would jump 70 px a frame).

## One shape that becomes another

Paint only: the layout is the last one from the first frame, and keys and presses reach it from then on. The surface goes with
its glass, rim, shadow and corners; words are neither stretched nor cut: a row stands at its place from the start and
fades in as the panel's edge passes it, and out just ahead of it. An app's own content in a popover comes in one piece.

| What | How | Off |
|---|---|---|
| Menu, submenu, popover, select, combobox, date picker | the surface grows out of its trigger's box and goes back into it ([unfold.rs](../crates/widgets/src/unfold.rs)); a tooltip and a popover with an arrow scale from the anchor | `theme.parts.menu_open = MenuOpen::InPlace` |
| One submenu to the next | the panel stays and glides to its new place, the words cross-fade | the same |
| The arrow of a select, combobox, split button and `Button::arrow` | turns up while the list is open, with the list | |
| A calendar between months of five and six weeks | its height goes with the page | |
| Dialog | comes up to 16 px from the press that opened it, growing; opened by a key or by code it rises from its own middle | `theme.parts.dialog.metrics.rise = 0.` |
| Toast | a changed one takes its new size and colour in place; a new one pushes the stack | `ToastMotion::reflow` |
| Status mark of a generic banner and toast | becomes the new one | |
| Badge | the digits that change roll, its width follows | `BadgeMotion::count` |
| Icon given another name | glides to it ([icons.md](icons.md)) | `Icon::transition` |

## Under the pointer

- Buttons and pressable cards give under a press: .97 of their size, at most 2 px at an edge, so a large card gives as little as
  a button. `theme.parts.press_morph.scale`; `None` for none. Rows and list items do not.
- A slider's thumb is 1.12 of its size under the pointer and 1.25 held (`theme.parts.track.thumb_grows`), in whole pixels. A thumb
  that turns into a lens grows as the lens does; a bar thumb and a disabled slider stay as they are.

## Setting it

```rust
theme.motion.open = Spring::SNAPPY.into();      // any Timing or Spring, for every popup
theme.motion.tab_bar = None;                    // the tab bar follows `indicator` and the others
theme.motion.reduce_motion = ReduceMotion::Always;
Button::new("b").motion(|m| m.hover(Timing::new(Duration::from_millis(60), Curves::LINEAR)))
```

A spring moves by the frames it is drawn in, each at most a long one. A test that jumps the clock once has not finished it: draw
the frames between.

---
*Last updated: 2026-12-29 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
