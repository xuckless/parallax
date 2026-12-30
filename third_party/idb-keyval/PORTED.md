# Code ported from idb-keyval

idb-keyval ([jakearchibald/idb-keyval](https://github.com/jakearchibald/idb-keyval)) is Apache-2.0 (`LICENSE` here),
Copyright 2016 Jake Archibald. Every file that ports its code gets one row (AGENTS.md porting rules 3, 4 and 10).
Pinned tag: `v6.3.0`.

| idb-keyval path | Tag | Parallax path | Kind (port / oracle / pattern) | Dropped parts |
|---|---|---|---|---|
| `src/index.ts` (`createStore`, `promisifyRequest`, `get`, `set`, `del`) | `v6.3.0` | `plugins/picked-files/src/web.rs` | pattern (TypeScript → Rust) | the calls on many keys, `update`, `clear`, `entries`, stores of the caller's own. Changed: the database is opened for each call and closed after it |

---
*Last updated: 2026-12-30 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
