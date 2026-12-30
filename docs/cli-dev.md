# cargo parallax dev

Up: [cli.md](cli.md) · See also: [hot reload](hot-reload.md), [theme files](theme-file.md), [dev overlay](dev-overlay.md)

`cargo parallax dev [<target>] [--install-dx] [run's flags] [-- <app args>]` runs a debug build of the app and changes it as its
files are saved. No target: this machine's desktop. Keys: `r` reload (send the data again, build what changed), `R` restart,
`q` quit (on Windows followed by Enter). Each change gives one line: what changed, how it was applied, how long it took.

```text
cargo parallax dev: theme.toml: shown, 24 ms
cargo parallax dev: src/app.rs: patched, 726 ms
```

## What a saved file does

| File | What happens |
|---|---|
| `theme.toml`, next to `parallax.toml` | Its tokens show in the running app ([what it holds](theme-file.md)) |
| `locales/` | Its strings show, if `i18n!` has the `ReloadedStrings` backend ([languages](i18n.md)) |
| A picture in the app's assets (avif, bmp, gif, jpeg, jpg, png, svg, webp) | Every `parallax::asset_image` of it shows the new one ([assets](cli-assets.md)) |
| Rust, in the app or a crate it depends on by path | A hot patch, or a new build (below) |
| `Cargo.toml`, `build.rs`, `parallax.toml`, other assets | A new build |

The first three need no compile and work on every target, through [inspect](cli-inspect.md)'s channel; `dev` opens no other.
On an iPhone nothing reaches the app, so there they wait for a new build. A file that does not parse, or code that does not
build, shows its error in the terminal and over the app (in a window whose view is in `Root`), and the last good one stays.
A token taken out of `theme.toml` keeps its value until a restart. A page reloaded by hand has the built-in data until `r`.

## Code: patched or built again

| Target | A change of code |
|---|---|
| Linux, macOS, Windows | Hot patch by `dx`, state kept; else a new build, then a restart |
| iOS simulator | Hot patch by `dx`, if exactly one is booted; with `--simulator` or `--device` a new build |
| Android, web | A new build, installed again or the page reloaded |

`dx` must be exactly 0.7.10, the version of GPUI's `subsecond`. Without it `dev` stops and prints the install command;
`--install-dx` runs it. **`dx` patches only the modules of the app's own binary**, not its library or other crates, though
it reports success for them. `dev` reads which files `main.rs` reaches by `mod`, and builds again for the rest. An app
from `cargo parallax new` has its code in `src/app.rs`, which `main.rs` and `lib.rs` both declare.

**An app made before 0.11** has its code in `lib.rs` and gets new builds, without `dx`. For patches:

1. Move all of `lib.rs` but `android_main!` and the web's `start` to `src/app.rs`.
2. `lib.rs`: `pub mod app;`, then `parallax::android_main!(app::launch, app::open_window);` and `app::` in `start`.
3. `main.rs`: `mod app;`, and `app::launch`, `app::open_window` for `myapp::…`.
4. `Cargo.toml`: `crate-type = ["cdylib"]`, so that a desktop build does not compile the app twice. Keep `"rlib"` if
   tests in `tests/` or another crate use the library.

A changed struct, enum, signature or static restarts the app ([why](hot-reload.md#limits)). Before a new `dx` build `dev`
deletes what `dx` and Cargo keep of the app's own package in `target/`: `dx` 0.7.10 fails on an unchanged app otherwise.

## Measured

Milliseconds from the save until the app has drawn the change, two runs each, 2026-12-26. One small app; another app's code
takes its own time to compile. Linux, web and Android: Core i7-14700F, 4 build jobs, software rendering (headless Weston,
headless Chromium, Android 16 emulator). iOS: iPhone 17 simulator (iOS 26.5) on an M2 Pro, 4 build jobs.

| Target | Function body | Theme token | String |
|---|---|---|---|
| Linux, patched | 4279, 4971 | 29, 57 | 32, 26 |
| Linux, patched, an app from `new` | 6572, 4073 | not measured | not measured |
| Linux, new build (`examples/widgets`) | 6718, 6631 | 23, 24 | not measured |
| iOS simulator, patched | 1040, 726 | 39, 36 | 51, 42 |
| iOS simulator, patched, an app from `new` | 660, 950 | not measured | not measured |
| iOS simulator, new build | 8119, 6174 | 24, 47 | 58, 49 |
| Android emulator | 21845, 21000 | 130, 32 | 42, 35 |
| Web | 11997, 14460 | 30, 26 | 33, 35 |

macOS, Windows and real phones are not measured. The first build of all dependencies took 100 to 200 seconds.

---
*Last updated: 2026-12-26 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
