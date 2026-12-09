# Values ported from Radix Themes

Radix Themes ([radix-ui/themes](https://github.com/radix-ui/themes)) is MIT (see `LICENSE` here); `parallax-widgets`
ships it as `LICENSE-RADIX-THEMES`. It is a separate repository from Radix Primitives ([../radix](../radix)), with its
own copyright line. Every file that ports or adapts its code or values gets one row, with what it left out (AGENTS.md
porting rules 3, 4, 10 and 11 apply as for Flutter). Pinned tag: `3.3.0` (commit
`7300f2a9be4309e04b2c1b4e43b5d7cf4a58eb43`). When it moves, diff each row's file between the pinned tag and the new
one and port the changes.

| Radix Themes path | Tag | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `packages/radix-ui-themes/src/styles/tokens/typography.css` (`--font-size-2`, `--font-size-5..7`, `--heading-line-height-5..7`, `--code-font-size-adjust`, `--code-font-family`), `packages/radix-ui-themes/src/components/code.css` (the variants' extra 0.95), `components/heading.css` (bold) | `3.3.0` | `crates/widgets/src/theme_text.rs` (`TextTokens::headings`, `TextTokens::code`, `MONO_FAMILIES`), `crates/widgets/src/typography.rs` | port (values) | the other sizes (1–4, 8, 9: the ramp's own roles cover them), letter spacing, leading trim, `--scaling` (the OS text scale stands in), the `-apple-system` UI family stack (the theme's family). Changed: sizes are ratios over Radix's size-2 text (14 px), so they follow a preset's body; the code family list adds DejaVu Sans Mono, Droid Sans Mono and Lilex where Radix leaves the rest to CSS `monospace` |
