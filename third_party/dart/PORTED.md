# Code ported from the Dart SDK

The Dart SDK is BSD-3-Clause (see `LICENSE` here, shipped as `LICENSE-DART` by `parallax-motion`). Every file that
ports or adapts Dart SDK code gets one row, with what it left out (AGENTS.md porting rules 3, 4 and 10 apply as for
Flutter). Pinned commit: the Dart SDK of Flutter 3.50.1 (`dart_revision` in Flutter's `DEPS`),
`fa8c1270c374c1346931583a17c3b7f278d3822d`.

Sync rule: when the pinned Flutter tag moves, take its `dart_revision` and diff each source path.

| Dart SDK path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `sdk/lib/_internal/vm/lib/math_patch.dart` (`Random`, `_Random`) | `fa8c1270c3` | `crates/motion/src/curves/catmull_rom.rs` (`DartRandom`) | port (Rust translation) | everything but the seeded constructor (`_setupSeed`, four `_nextState` cranks), `_nextState` and `nextDouble` with `nextInt`'s power-of-two case (the only one `nextDouble` takes); unseeded and secure `Random`, `nextBool`, the rest of the file |
