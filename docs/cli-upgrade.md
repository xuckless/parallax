# cargo parallax upgrade

Up: [cli.md](cli.md) · See also: [API stability](api-stability.md), [migration template](migration-template.md)

`cargo parallax upgrade [--dry-run]` moves an app to the release line of the `cargo parallax` that runs it, so update
the CLI first: `cargo install cargo-parallax`. Run it in the app's directory ([upgrade.rs](../crates/cli/src/upgrade.rs)).

1. It reads every manifest of the workspace: the root and each member.
2. Each requirement on one of Parallax's own crates (the `CRATES` table in upgrade.rs) whose first bound is below the CLI's `0.N` becomes `"0.N"`, in
   `[dependencies]`, `[dev-dependencies]`, `[build-dependencies]`, `[target.*]` and `[workspace.dependencies]`, renamed
   ones too. Comments and formatting stay. An exact pin such as `"=0.9.0"` becomes `"0.N"` as well.
3. It runs `cargo update -p` for those crates, as far as `Cargo.lock` takes them from a registry.
4. It prints what the app may have to change between the oldest line it left and the new one, from the table in
   [migrations.rs](../crates/cli/src/migrations.rs), which follows the guides in [migrations/](migrations/).

`--dry-run` prints steps 2 and 4 and writes nothing.

Left alone, and named in the output: path and git dependencies, requirements newer than the CLI, requirements that do
not parse, and any other `parallax-*` crate, which is someone else's and has its own versions. Not looked at: `[patch]`,
and the forks `parallax-gpui*` and `parallax-accesskit*`, which have their own versions too. An app that pins a fork
exactly raises that pin by hand first ([compatibility.md](compatibility.md) has the versions): with the old pin, step 3
stops at a version conflict, and step 4 prints nothing.

---
*Last updated: 2026-12-26 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
