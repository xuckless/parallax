# API stability and versions

> **AI agents: read SKILL.md first** — https://parallaxrs.dev/skill.md (repo: skills/parallax/SKILL.md).

**In short:** within a release line (0.12.1, 0.12.2, …) an update never breaks your code. Only a new line can, and it
comes with a page that shows each change before and after.

## The story

Parallax sits on GPUI, which moves fast, and on six systems that each change every year. Pretending nothing will ever
break would be a lie. Breaking you on a Tuesday would be worse.

So the breaks are collected. They wait for a new line, at most every six to eight weeks, and things with a new name
keep answering to the old one for a while. You choose the day you move.

## The rule

From 0.4.0 it holds for every app that depends on `parallax` only.

| Tier | What | Promise within a line |
|---|---|---|
| **A**, Parallax's own | widgets, theme tokens, motion, behaviour table, entry points, CLI commands, plugin points | source-compatible; deprecated first, shims live at least two lines |
| **B**, GPUI | `parallax::gpui`, re-exported not wrapped | unchanged within a line (one exact fork pin) |

- Releases are `0.N.x`. **Any breaking change opens the next line** (`0.N+1.0`), whatever its source. Patch releases
  only add or fix.
- A breaking line opens at most every 6 to 8 weeks and ships a migration guide.
- All crates share one version. `cargo-semver-checks` is run by hand before a release.
- Enums and structs that may grow are `#[non_exhaustive]`: build values with `new` and builders, match with a
  wildcard arm.
- 1.0 waits for a stable upstream GPUI.

| Line | Rust | Min iOS | Min Android |
|---|---|---|---|
| 0.12.x | 1.100.0 | 17 | API 28 |
| 0.11.x | 1.100.0 | 17 | API 28 |

Upgrading from 0.11: `cargo parallax upgrade`, then [what changes](../docs/migrations/0.12.md); older lines: [migration guides](../docs/migrations/). Every release: [CHANGELOG](../CHANGELOG.md).
The pinned GPUI fork per line: [docs/compatibility.md](../docs/compatibility.md).

Plugins (`parallax-inlay`, `parallax-system` and your own) depend on `parallax = "0.N"` only and keep a table of which plugin
release fits which line: [docs/plugins.md](../docs/plugins.md).

Next: [Internals](internals.md). Up: [The facade](facade.md).

---
*Last updated: 2026-12-30 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
