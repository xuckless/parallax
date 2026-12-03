# Code ported from plus_plugins

fluttercommunity's [plus_plugins](https://github.com/fluttercommunity/plus_plugins) packages are BSD-3-Clause (see
`LICENSE` here, share_plus's); `parallax-native-ui` ships it as `LICENSE-PLUS-PLUGINS`. Every file that ports or adapts
their code gets one row, with what it left out (AGENTS.md porting rules 3, 4 and 10 apply as for Flutter). Pinned tag:
`share_plus-v13.3.1` (`53e5ecf38c8775af21c62c2932d07f88bad1a3b2`). When it moves, diff each row's file and port the fixes.

| plus_plugins path | Tag | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `packages/share_plus/share_plus/lib/src/share_plus_web.dart` (`share`: `canShare` first, `AbortError` is a dismissal) | `share_plus-v13.3.1` | `plugins/native-ui/src/web.rs` (`share`) | port (Dart → Rust) | `prepareData`'s file conversion (a `Share`'s files are paths: the web answers `Unavailable` for them) and its "only one of uri or text" rule (the Web Share API takes both), the mailto and download fallbacks (the widgets' share sheet is the fallback), `ShareResult`'s raw status strings |
