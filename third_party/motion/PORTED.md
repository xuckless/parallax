# Code ported from Motion (Framer Motion)

Motion (motiondivision/motion, formerly Framer Motion) is MIT (see `LICENSE` here, shipped as `LICENSE-MOTION` by
`parallax-style`). Every file that ports or adapts Motion code gets one row, with what it left out (AGENTS.md porting
rules 3, 4, 10 and 11 apply as for Flutter). Pinned Motion release: `v15.0.2`
(`a0edfa4242aa3571eaea010e258e702117a1be6e`).

Sync rule: when a new Motion release ships, diff each source path between the old and new tag and port the fixes.

| Motion path | Release | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `packages/motion-dom/src/utils/stagger.ts` (`stagger`, `getOriginIndex`) | `v15.0.2` | `plugins/style/src/choreo.rs` | port | `from: "random"` (no random source in a pure function); distances worked out per list instead of cached per total |
| `packages/motion-dom/src/animation/track.ts` (the `repeatType` loop / reverse / mirror rule) | `v15.0.2` | `plugins/style/src/choreo.rs` | port | `repeatDelay` |
