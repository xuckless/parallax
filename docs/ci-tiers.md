# CI tiers

[ci.yml](../.github/workflows/ci.yml) runs only what a change can break. Its first job, `changes`, pipes the changed
paths into [ci-tiers.py](../scripts/ci-tiers.py), which maps them to tiers through two tables, and every other job
runs when its tier is on. Jobs per tier: [ci.md](ci.md).

| Tier | Paths (first row wins) | Runs |
|---|---|---|
| core | `upstream/`, `third_party/accesskit/`, and anything no other row names: `patches/`, the fork and sync scripts, `crates/{parallax, platform, android, ios, web, ext, cli, touch-inject, a11y-table}`, `examples/{hello, native-view}`, `.github/`, `Cargo.*`, the toolchain | the full matrix: builds with their core rows, java-tests, patch tests, touch, android-smoke, Gate 5 |
| essentials | `crates/{motion, widgets}`, `examples/{motion, widgets}`, `api/`, the widget, motion-idle, back-button, semver and snapshot scripts | the six builds (host tests, clippy per target), `api`, `essentials-*` (motion idle and widget checks per target), cached fork build |
| plugin:`<name>` | the plugin's directory (a `PLUGINS` row) | that plugin's `plugin` row |
| docs | `docs/`, every other `*.md` (ROADMAP, AGENTS, CHANGELOG, READMEs, ledgers), `scripts/ci-docs-check.py` | `docs`: links, index, lean limit |

**Cascade** (`CASCADE`): a core change runs core, essentials and every plugin; an essentials change runs essentials and
every plugin; a plugin change runs that plugin; a docs-only change runs docs. A change touching two tiers runs both.
Unknown paths are core, so a new directory runs everything until a row moves it.

**Everything runs** on `main`, `release/*`, tags and `workflow_dispatch`, and when there is no diff to read.

**Devices.** The jobs that drive emulators, simulators, compositors and browsers, or build from nothing (touch,
android-smoke, `gate5-*`, `essentials-*`), run with their tier on pull requests and on the refs above, never on plain
branch pushes; start them on a branch with `gh workflow run ci.yml --ref <branch>`. This keeps the slow widget checks
(Windows about an hour, iOS, web about 90 minutes) to core and essentials changes and to main and tags.

**The diff.** Pull requests: from where the branch left its base (`base...HEAD`). Pushes: from the commit the branch
moved from; a new branch or a force push without that commit diffs from where it left `main`. A push run cancelled by a
newer push is not made up: the newer run tests only its own commits, so a pull request (which diffs the whole
branch) is where merges are decided.

## Required checks

One job per tier, `tier core`, `tier essentials`, `tier plugins` and `tier docs`, needs every job of its tier and
passes when each passed or was skipped (tier off), failing when one failed or was cancelled, or when `changes` failed.
Branch protection names these four; adding a job means adding it to its tier's `needs`.

## Plugins

A plugin crate in this repository is one row in `PLUGINS` (`name → directory`, a workspace member). Its matrix row
runs check-facade-deps.sh, clippy and tests on the host, clippy for Android, `cargo check` for wasm, then the
plugin's own `ci.sh` when it has one (Java or Swift checks, cargo-semver-checks). Plugins outside this repository use
the CI the plugin template makes (`docs/plugins.md`).

## Docs

[ci-docs-check.py](../scripts/ci-docs-check.py): every relative link and `#anchor` in the repository's own Markdown
resolves (pristine copies under `upstream/` and `third_party/accesskit/upstream/`, and the templates under
`crates/cli/templates/`, which link inside the repository they are written to, excepted), every `docs/*.md` is
listed in [README.md](README.md), and none is over 80 lines (the index excepted). `--test` runs its slug rows. The
publish hook: on `main`, `scripts/ci-docs-publish.sh` runs once it exists (a site or wiki build).

## Change the tables

- Move a path: add a row to `PATHS` above the catch-all, and a row to the table above.
- Add a job: give it `needs: changes` and its tier's `if:`, and add it to its `tier-*` job's `needs`.
- `scripts/ci-tiers.py --test` runs the rows of `TESTS` (one per path class and full ref); the `changes` job runs it
  first. Add a row with every new path row.
