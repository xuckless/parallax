# Workflow: changes, waves, releases, machines

Up: [AGENTS.md](../../AGENTS.md) · See also: [CI](../ci.md), [releasing](../releasing.md), [known gaps](../known-gaps.md), [code style](code-style.md)

- The plan is the owner's, in `drafts/ROADMAP.md` (git-ignored, like all plans, research and evidence; older ones are in
  `drafts/archive/`). Tick a box only when its work is merged and verified. A phase ends only when its gate passes.
- Before finishing a change: `cargo fmt --all`, `cargo clippy --workspace --all-targets`, `cargo test --workspace`.
- New targets get a CI row ([ci.md](../ci.md)) in the same change.
- Commits: one concern each, imperative subject line.
- **Waves.** Work runs in waves of parallel agents, each in its own git worktree (and its own emulator port): one wave
  per phase, up to 8 agents (owner decision, 2026-11-26), split into two batches where running all at once looks unsafe or overloading. Every wave gets two independent
  reviews before merge: a Caveman Code review and a correctness review; their fixes land before the merge.
- **Releases** ([releasing.md](../releasing.md) has the steps). Every wave that changes what an app can see ships a release (dry-run, CI green, changelog, publish,
  tag): a patch on the current line if it only adds or fixes, the next 0.N line if it breaks anything
  ([api-stability.md](../api-stability.md) says what breaks). Internal-only waves (audits, CI, docs) don't. A change
  that breaks Tier A API deprecates first where it can, and writes its CHANGELOG "Migration" lines in the same
  commit; a new line also ships `docs/migrations/0.N.md` ([migration-template.md](../migration-template.md)) and
  its row in [compatibility.md](../compatibility.md). Patch releases of the current line ship from `release/0.N`.
- **Audit first, scope frozen** (owner, 2026-12-02): a wave starts with its parity table (port source, Flutter, React
  Aria and React Native libraries where they apply) in every lane brief; new ideas mid-wave go to the next wave.
- **Memory budget** (the owner's machine has 31 GB; the Claude session is capped at 24 GB). Every agent runs builds
  with `CARGO_BUILD_JOBS=6` (`CARGO_BUILD_JOBS=4` in an 8-agent phase wave, where agents take turns on heavy builds)
  and Gradle with `-Dorg.gradle.workers.max=4 -Dorg.gradle.jvmargs=-Xmx2g`. At most two
  emulators run at once (check `adb devices` first), each started with `-memory 2048 -cores 2 -no-snapshot-save -gpu host`,
  and each agent shuts its emulator down as soon as its check is done and stops its Gradle daemon (`./gradlew --stop`).
  Over budget, wait for another agent to finish rather than start more.
- **Owner's Mac.** All files on `pixl-mac` live under `/Users/Shared/parallax/` (readable by the owner's account).
  Waves that change iOS or macOS code `cargo check` there and run `examples/hello` on the iOS simulator through
  `cargo parallax run ios`. Interactive checks (IME, windows) are prepared there for the owner to run.
- When upstream behaviour surprises you, add a row to [upstream-notes.md](../upstream-notes.md) with the upstream commit.

---
*Last updated: 2026-12-12 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
