# Values ported from Tailwind Typography

Tailwind Typography ([tailwindlabs/tailwindcss-typography](https://github.com/tailwindlabs/tailwindcss-typography)) is
MIT (see `LICENSE` here); `parallax-widgets` ships it as `LICENSE-TAILWIND-TYPOGRAPHY`. Every file that ports or adapts
its code or values gets one row, with what it left out (AGENTS.md porting rules 3, 4, 10 and 11 apply as for
Flutter). Pinned tag: `v0.5.20` (commit `e3714a3fe55551ce9d51eec4721183ed6b1d5cd1`). When it moves, diff each row's
file between the pinned tag and the new one and port the changes.

| Tailwind Typography path | Tag | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `src/styles.js` (`DEFAULT`: `maxWidth: '65ch'`; `base`: `p` margins `em(20, 16)`) | `v0.5.20` | `crates/widgets/src/theme_text.rs` (`PROSE_MEASURE`, `PROSE_PARAGRAPH_GAP`), `crates/widgets/src/typography.rs` (`Prose`) | port (values) | every other element rule (headings, lists, quotes, code, tables, figures), the `sm`/`lg`/`xl`/`2xl` modifiers, colours, the prose line height (the theme's body row is used) |
