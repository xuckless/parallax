# GPUI fork crate versions

How the [`parallax-gpui*` fork crates](gpui-fork-crates.md) are versioned, so every published version sorts where it
should on crates.io and never changes content.

One rule, `fork_forms` in [`fork-version.sh`](../scripts/fork-version.sh) (`scripts/fork-version.sh` prints it), one
row per upstream version form; the revision is in [`patches/FORK_REVISION`](../patches/FORK_REVISION):

| Upstream (`upstream/UPSTREAM`) | Fork crates | Example |
|---|---|---|
| gpui-pre release `X.Y.Z` | `X.Y.Z-parallax.<revision>` | `0.3.14-parallax.1` |
| Zed-main snapshot `X.Y.Z-zed.<YYYYMMDD>.g<rev>` ([vendor-zed.md](vendor-zed.md)) | `X.Y.Z-parallax.0.zed.<YYYYMMDD>.<revision>.g<rev>` | `0.3.15-parallax.0.zed.20261128.1.gec7624f` |

A snapshot's `X.Y.Z` is the next gpui-pre patch after the last release, its date the Zed commit's. Cargo and crates.io
order versions by [SemVer §11](https://semver.org/#spec-item-11): numeric identifiers numerically, below alphanumeric
ones. So the `0` puts every snapshot below the real gpui-pre fork of its base, snapshots sort by date then revision,
and the `g` keeps the Zed rev alphanumeric (a rev of only digits would otherwise compare as a number, or have a
leading zero, which SemVer rejects). Lowest first, as [`fork-version-order.py`](../scripts/fork-version-order.py)
checks (CI's patch-tests job runs it on the computed version):

| # | Version | Why it sorts here |
|---|---|---|
| 1 | `0.3.14-parallax.1` | gpui-pre 0.3.14, revision 1 |
| 2 | `0.3.14-parallax.12` | same base, revision 12 (numeric: 12 > 1) |
| 3 | `0.3.15-parallax.0.zed.20261128.1.gec7624f` | snapshot after 0.3.14 |
| 4 | `0.3.15-parallax.0.zed.20261128.2.gec7624f` | same snapshot, revision 2 |
| 5 | `0.3.15-parallax.0.zed.20261205.1.g0a1b2c3` | later snapshot: date before revision and rev |
| 6 | `0.3.15-parallax.1` | the real gpui-pre 0.3.15 fork, above every snapshot on its base (0 < 1) |
| 7 | `0.3.15-parallax.2` | its revision 2 |
| 8 | `0.3.16-parallax.0.zed.20261219.1.gfedcba9` | snapshot after 0.3.15 |
| 9 | `0.3.16` | a release, above its pre-releases (Parallax never publishes one) |

Two snapshots of one day at the same revision fall back to comparing revs (ASCII): sync at most one Zed commit a day.

Parallax pins it exactly (`version = "=0.3.15-parallax.0.zed.20261128.1.gec7624f"`): an `=` requirement matches a
pre-release, which a `^` one would not. crates.io lists these as pre-releases; build metadata (`+zed.ec7624f`) can't
carry the rev, crates.io rejects versions that differ only in it.

- **New upstream version:** [`sync-upstream.sh`](../scripts/sync-upstream.sh) runs `fork-version.sh reset` (revision 1).
  Rerunning the sync after rebasing patches bumps the revision; reset it to 1 if that version was never published.
- **Patches changed between syncs:** `scripts/fork-version.sh bump` raises the revision and rewrites the three
  `parallax-gpui*` pins in [`Cargo.toml`](../Cargo.toml). `fork-crates.sh` refuses to run while pins and revision disagree.
- **Content drift:** `FORK_REVISION` also records a sha256 of `upstream/UPSTREAM` + the sorted patches. Change either
  without a bump and `fork-crates.sh` fails, so a published version never gets new content. `bump` records the hash.
- **A patch upstream fixed:** delete it at the next sync ([upstream.md](upstream.md#when-a-patch-stops-applying)).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.7.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
