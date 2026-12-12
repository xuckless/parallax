# Code ported from souvlaki

[Sinono3/souvlaki](https://github.com/Sinono3/souvlaki) is MIT (`LICENSE` here, shipped as `LICENSE-SOUVLAKI`). One row
per file that ports it, with what it left out (AGENTS.md porting rules 3, 4, 10).

Pinned commit: `ba2b21e3188d6471cf6d70a37e5316d660c3e382`.

| Path | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `src/platform/windows/mod.rs` | `ba2b21e` | `plugins/inlay-video/src/windows/controls.rs` | port | stop, next, previous, fast forward, rewind, the timeline and its seeking, cover art, album; the display type is video |
