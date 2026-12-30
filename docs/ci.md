# CI

A check is in [ci.yml](../.github/workflows/ci.yml) only if users would get a framework that does not build, open or
install without it. Everything else is run by hand: [ci-local.md](ci-local.md).

## When it runs

On pull requests and by hand (`gh workflow run ci.yml --ref <branch or tag>`). Never on a push or a schedule, so a
release commit is checked only when you start it ([releasing.md](releasing.md)). A newer run for the same ref and
event cancels the older one. Runs: [GitHub Actions](https://github.com/xuckless/parallax/actions).

## Jobs

| Job | Runner | Runs | Without it users could get |
|---|---|---|---|
| `linux` | ubuntu-latest | `cargo check --workspace`; hello opens | a crate or plugin that does not build on Linux, or an app with no window |
| `windows` | windows-latest | `cargo check --workspace`; hello opens | the same on Windows |
| `macos` | macos-latest | `cargo check --workspace`; the plugins' Swift ([inlay-native-code-build.sh](../scripts/inlay-native-code-build.sh) `macos`); hello opens | the same on macOS |
| `ios` | macos-latest | `cargo check --workspace` for device and simulator; the plugins' Swift (`ios`); hello opens on an iPad simulator | the same on iOS |
| `android` | ubuntu-latest + KVM | `cargo check --workspace`; the plugins' Java and Kotlin (`android`); hello opens on an emulator, debug and R8-shrunk release | the same on Android, or a release build that crashes |
| `web` | ubuntu-latest | `cargo check --workspace` for wasm32 (without the CLI and the push sender); hello opens in Chrome, debug and release | the same in a browser |
| `package` | ubuntu-latest | `cargo package` of `PUBLISHED_LIBS` for Linux (with `cargo-parallax`), Android and wasm | a crate crates.io refuses, or one that does not build once installed |

How "hello opens" is judged on each target: [ci-gate5.md](ci-gate5.md). `build/` (patched GPUI and the
[fork crates](gpui-fork-crates.md)) is generated in every job and never committed. Cargo caches are saved only by a
run on `main`, so start one by hand when pull requests build from nothing. The Linux system libraries are listed once,
in `LINUX_PACKAGES` at the top of `ci.yml`.

`package` needs the pinned `parallax-gpui*` version on crates.io: until it is published the job only warns, except on a
`v*` tag, where it fails ([gpui-fork-crates.md](gpui-fork-crates.md#ci)).

## Add a target

Add its rustup target to [rust-toolchain.toml](../rust-toolchain.toml), then a job to `ci.yml` that checks the workspace
for it and opens hello, and its row above.

---
*Last updated: 2026-12-27 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
