# Values taken from fluent_ui

[bdlukaa/fluent_ui](https://github.com/bdlukaa/fluent_ui) is BSD-3-Clause (see `LICENSE` here). Parallax takes the
Windows 11 type ramp and animation durations from it; a crate carrying them declares `BSD-3-Clause` and ships
`LICENSE-FLUENT-UI`. Rows follow AGENTS.md porting rules 4 and 10. Pinned commit: `56d624507574fe909eff9590de8d595d8f8f1b65`.

| Source path | Commit | Parallax path | Kind (port / oracle / pattern) | Dropped parts |
|---|---|---|---|---|
| `lib/src/styles/typography.dart` (size / line height per style: 40/52, 20/28, 14/20, 12/16), `lib/src/styles/theme.dart` (`fasterAnimationDuration` 83 ms, `fastAnimationDuration` 167 ms, `mediumAnimationDuration` 250 ms) | `56d6245` | `plugins/presets/src/doors11.rs` | values | the Flutter `TextStyle` plumbing, colours, the Caption weight (WinUI's resource says Normal) |
