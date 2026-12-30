# The theme's corners

Part of [the theme](widgets-theme.md). The curve itself: [corner shapes](corner-shapes.md).

Every corner comes from `theme.radius`, one field per role, and `theme.radius.shape` says how they curve: `Continuous`
([corner-shapes.md](corner-shapes.md)) in the neutral look, `Circular` in the OS looks. `md` is a control with words, `sign` a
control with one sign and no words (an icon button, a day: a circle), `lg` a menu, popover, list or toast, `frame` a table or code
block, `tab` a tab's fill, `group` a joined button group. A role left `None` keeps the corner named in its doc comment.
`radius.within(outer, inset)` is the corner that runs parallel to one around it. Continuous corners reach 1.53 times their
radius, at most half the shorter side: on a 32 px control nothing changes above 10.5.

```rust
theme.radius.sign = None;                                        // icon buttons cornered as buttons with words
theme.radius = RadiusTokens::CIRCULAR.at(&Sizing::of(&row));     // the corners before 0.11.2
```

`theme.parts.centre_ink` centres a sign in its box by its ink, not by its line box: initials, a count, a day, a tick. The OS looks
have it off.

---
*Last updated: 2026-12-29 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
