# Values ported from Tailwind CSS and tailwindcss-animate

Tailwind CSS (tailwindlabs/tailwindcss, `LICENSE` here) and tailwindcss-animate (jamiebuilds/tailwindcss-animate,
`LICENSE-ANIMATE` here) are MIT; `parallax-style` ships both texts as `LICENSE-TAILWIND`. Every file that ports their
values gets one row, with what it left out (AGENTS.md porting rules 3, 4, 10 and 11 apply as for Flutter). Pinned:
tailwindcss `v3.4.17` (`4f9f603e12b51cc53b8a09c7739b8f88c8eb87eb`; the same values in `v4.3.5`
`9b2c925c19aae46ff4f9cf54a2fa6d2dbac7fa19` `packages/tailwindcss/theme.css`), tailwindcss-animate `v1.0.7`
(`ac0dd3a3c81681b78f1d8ea5e7478044213995e1`).

Sync rule: when a new release ships, diff each source path between the old and new tag and port the changes.

| Source path | Release | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| tailwindcss `stubs/config.full.js` (`transitionDuration`, `transitionTimingFunction`, `spacing` step, `animation`, `keyframes`: spin, ping, pulse, bounce) | `v3.4.17` | `plugins/style/src/aliases.rs` | port (values) | `delay-*` (same values as `duration-*`); `animate-spin` turns an `svg` through GPUI's `Transformation`, not a chain (no rotation in the paint transform) |
| tailwindcss-animate `index.js` (`animate-in`, `animate-out`, `fade-*`, `zoom-*`, `slide-in-from-*`, `slide-out-to-*`, `enter`/`exit` keyframes and defaults) | `v1.0.7` | `plugins/style/src/aliases.rs` | port (values) | `spin-in`/`spin-out` and the rotate in `enter`/`exit` (no rotation); `running`/`paused`, `fill-mode-*`, `direction-*`, `repeat-*` (chain controls cover them: `.repeat(..)`, `auto_play`) |
