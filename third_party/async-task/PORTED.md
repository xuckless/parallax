# Code ported from async-task

async-task ([smol-rs/async-task](https://github.com/smol-rs/async-task)) is `Apache-2.0 OR MIT` (see `LICENSE-APACHE` and
`LICENSE-MIT` here). Parallax uses it under Apache-2.0, the fork crates' own licence, so their licence expression is
unchanged; the credit is in `NOTICE`. Pinned: the fork GPUI builds on,
[Veykril/async-task](https://github.com/Veykril/async-task) @ `e91a66cfe9fbdbebe189d86a30d7957cececdc71` (4.8.0 plus `WeakWaker`).

Why it is a copy: GPUI's scheduler needs `WeakWaker`, which no release on crates.io has, and a published crate cannot
depend on a git repository. Sync rule: delete patch 0239 and this folder once async-task releases `WeakWaker`; until
then, when GPUI moves its fork to another commit, copy the files again.

| async-task path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `src/header.rs`, `raw.rs`, `runnable.rs`, `state.rs`, `task.rs`, `utils.rs`, `weak.rs` | `e91a66c` | `patches/0239-scheduler-async-task.patch` (`gpui_scheduler/src/async_task/`, the same names) | port | the `no_std` and `portable-atomic` branches. Changed: `crate::` paths to the module's, the source comment on top |
| `src/lib.rs` | `e91a66c` | `patches/0239-scheduler-async-task.patch` (`gpui_scheduler/src/async_task/mod.rs`) | port | the crate attributes; the documentation, module list and re-exports stay |
