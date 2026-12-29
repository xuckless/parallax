# Known gaps: widgets

What the widgets still get wrong, seen on screen before 0.11.1. The rest: [known-gaps.md](known-gaps.md).

- A masked field refuses text typed or pasted before its last character when the raw edit doesn't fit the mask (`text_field.rs`).
- A button disabled while held keeps its pressed fill once enabled again, until the next click.

---
*Last updated: 2026-12-28 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
