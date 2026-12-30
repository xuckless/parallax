# Code ported from browser-fs-access

browser-fs-access ([GoogleChromeLabs/browser-fs-access](https://github.com/GoogleChromeLabs/browser-fs-access)) is
Apache-2.0 (`LICENSE` here), Copyright 2020 Google LLC. Every file that ports its code gets one row (AGENTS.md porting
rules 3, 4 and 10). Pinned tag: `v0.40.0`.

| browser-fs-access path | Tag | Parallax path | Kind (port / oracle / pattern) | Dropped parts |
|---|---|---|---|---|
| `src/fs-access/file-open.mjs`, `src/legacy/file-open.mjs` | `v0.40.0` | `plugins/picked-files/src/web.rs` | port (JavaScript → Rust) | the save and directory modules, start folders and picker ids, `description` of a type. Added: folders, handles kept in IndexedDB, the permission asked when it is needed |

---
*Last updated: 2026-12-30 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
