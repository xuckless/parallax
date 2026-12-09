# Code ported from Braid

Braid ([seek-oss/braid-design-system](https://github.com/seek-oss/braid-design-system)) is MIT (see `LICENSE` here);
`parallax-widgets` ships it as `LICENSE-BRAID`. Every file that ports or adapts its code or rules gets one row, with
what it left out (AGENTS.md porting rules 3, 4, 10 and 11 apply as for Flutter). Pinned tag:
`braid-design-system@34.11.1` (commit `6e239e47463417316f29786ea289939ca07db9a8`). When it moves, diff each row's file
between the pinned tag and the new one and port the changes.

| Braid path (under `packages/braid-design-system/src/lib/components/`) | Tag | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `Stack/Stack.tsx` (`display: flex`, `flexDirection: column`, `gap={space}`, `alignItems` only when `align` is set: children stretch), `Inline/Inline.tsx` (`gap={space}` both ways, `flexWrap: wrap`) | `34.11.1` | `crates/widgets/src/layout/stack.rs` (`Stack`, `VStack`, `HStack`, `Cluster`) | port (layout rules, TSX → Rust) | responsive values, `component`, `data`, `textAlign`, Inline's `collapseBelow`, `reverse`, `noWrap` and `fitContent` classes. Changed: gaps are `Space` steps (docs/widgets-space.md), not Braid's space scale; `HStack` centres across (SwiftUI's default) where Braid's `Inline` takes `alignY`; rows mirror right to left |
| `Stack/Stack.tsx` (no component owns outer margin: spacing is the stack's gap between children only) | `34.11.1` | `crates/widgets/src/layout/section.rs` (`Section`, `SectionGaps`) | port (rule) | Braid has no titled section: the title → description → body gaps are Parallax's, as data in `theme.layout.section` |
| `Divider/Divider.tsx`, `Divider/Divider.css.ts` (a zero-height block with the line laid over it, `borderWidth.standard` high) | `34.11.1` | `crates/widgets/src/layout/divider.rs` (`Divider`) | port (layout rule) | `weight` (regular/strong) and the background-lightness colour switch. Changed: the line is one device pixel on whole device pixels, vertical lines too, insets per look (`theme.layout.divider`) |
