# Code ported from cargo-edit

cargo-edit ([killercup/cargo-edit](https://github.com/killercup/cargo-edit)) is MIT OR Apache-2.0, used under Apache-2.0
(`LICENSE-APACHE` here; Copyright Individual contributors). It has no NOTICE file. Every file that ports its code gets
one row (AGENTS.md porting rules 3, 4 and 10 apply as for Flutter). Pinned commit: `5cf6c0b` (v0.13.14).

| cargo-edit path | Commit | Parallax path | Kind (port / oracle / pattern) | Dropped parts |
|---|---|---|---|---|
| `src/manifest.rs` (`Manifest::get_dependency_tables_mut`) | `5cf6c0b` | `crates/cli/src/upgrade.rs` (`dependency_tables`) | port (Rust) | the `Manifest` type and `DepTable`. Changed: each table comes with its name; no `unwrap` on a `workspace` or `target` that is not a table |

---
*Last updated: 2026-12-26 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
