# Release size and speed

What a `--release` build of an app is made of, which settings make it smaller or faster, and what each one costs.

## The settings

Cargo reads profiles from the workspace root's `Cargo.toml` only, so Parallax's crates cannot set them for an app.
`cargo parallax new` writes them ([Cargo.toml.tmpl](../crates/cli/templates/app/Cargo.toml.tmpl)); an app made before
that copies these lines into its own:

```toml
[profile.release]
lto = "fat"            # optimise across every crate, and drop what no crate uses
codegen-units = 1      # one unit per crate: smaller and faster code, slower builds
strip = "symbols"      # no symbol table; a crash's backtrace then has no function names
```

To keep names for crash reports, leave `strip` out and strip a copy.

## What they give

`hello-app` (Rust 1.100, arm64). Zipped is `gzip -9`, closer to a download. "Redraw" is `full-refresh` of GPUI's
`realistic_ui` benchmark on an Apple silicon Mac.

| Profile | macOS | Zipped | Android `.so`, stripped | Zipped | Redraw |
|---|---|---|---|---|---|
| Cargo's defaults | 15.8 MB | 4.7 MB | 20.0 MB | 7.9 MB | 1.71 ms |
| the lines above | 9.3 MB | 4.1 MB | 15.5 MB | 7.0 MB | 1.57 ms |
| and `opt-level = 2` | 8.9 MB | 3.9 MB | | | 1.64 ms |
| and `opt-level = "s"` | 7.8 MB | 3.4 MB | 12.5 MB | 5.6 MB | 2.09 ms |
| and `opt-level = "z"` | 6.2 MB | 3.1 MB | 11.1 MB | 5.4 MB | 3.34 ms |

The Android rows from the second on include packed relocations (below). A clean release build of the app took 156 s, not
92 s. Take `"s"` when the download matters more than frame time; `"z"` doubles the frame time for little more.

On the web the size level matters most, after `wasm-opt` (which `--release` runs when it is installed): 4.8 MB zipped
with Cargo's defaults, 4.1 MB with the lines above and `"s"`. `wasm-opt -Oz` gains under 1 % over its `-O`.

## What cargo-parallax adds

- **Android:** the app library is linked with packed relocations (`PACKED_RELOCATIONS` in
  [android.rs](../crates/cli/src/android.rs)), about 1 MB less, which the NDK's clang does not turn on by itself.

## `panic = "abort"`

It saves about another 15 % on macOS, but a panic then ends the app where it stands. Leave it out if the app shows
Markdown with `parallax-rich-text`, which catches a known panic of its parser
([markdown.rs](../plugins/rich-text/src/text/format/markdown.rs)). The web always aborts.

## Profile-guided optimisation

rustc can optimise for what the app was seen doing. On GPUI's benchmarks this took the redraw from 1.57 to
1.20 ms; that is the best case, since the same benchmark made the profile. Use absolute paths, and the same flags in both builds:

```sh
rustup component add llvm-tools
RUSTFLAGS="-Cprofile-generate=/tmp/pgo" cargo parallax run macos --release     # use the app, then quit it
"$(rustc --print sysroot)"/lib/rustlib/*/bin/llvm-profdata merge -o /tmp/app.profdata /tmp/pgo
RUSTFLAGS="-Cprofile-use=/tmp/app.profdata" cargo parallax build macos --release
```

Rust 1.100 also takes a sampling profiler's data (`-Cprofile-sample-use`), which needs no special build but needs
LLVM's `llvm-profgen`; not tried here. See [rustc's chapter](https://doc.rust-lang.org/rustc/profile-guided-optimization.html).

---
*Last updated: 2026-12-23 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
