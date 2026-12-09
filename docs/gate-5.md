# Gate 5 check

Gate 5 ([ROADMAP.md](../ROADMAP.md), Phase 5): a fresh clone runs the example app on every target through `cargo
parallax`, and the docs cover each one. It closes the v0.1.x line (0.1.11). Checked 2026-11-28 on `wave-16` (fork
`0.3.14-parallax.12`, no patch changed this wave).

**Gate 5: PASS.** Every target's `gate5-*` CI job passes from a clean checkout, and every target has a getting-started
page; the owner's checks below are owed, not part of the gate.

## How it is proved

Each job ([ci-gate5.md](ci-gate5.md)) starts from a fresh checkout with no Cargo cache, generates `build/`, installs
the CLI with `cargo install --locked --path crates/cli`, then runs `cargo parallax` in `examples/hello` and
`examples/native-view`. [run-check.sh](../scripts/run-check.sh) (Android: [gate5-android.sh](../scripts/gate5-android.sh))
passes only when the log line below shows in time; native-view's `--no-view` proves app arguments after `--` arrive.

Passing runs: dispatch [46164392658](https://github.com/xuckless/parallax/actions/runs/46164392658) on `2e36ed0`
(all 18 jobs green), and the 0.1.11 release on `main` (`d5be8a6`): dispatch
[46167576992](https://github.com/xuckless/parallax/actions/runs/46167576992) and push
[46167544793](https://github.com/xuckless/parallax/actions/runs/46167544793), 18/18 jobs green each.

| Target | Job | Asserts | Docs |
|---|---|---|---|
| Android debug | `gate5-android` | `run android`, then [android-smoke.sh](../scripts/android-smoke.sh): `android-smoke: all 9 steps passed`; native-view: `native-view: window open`, `no native view: no-view` in logcat | [getting-started-android.md](getting-started-android.md), [cli-android.md](cli-android.md) |
| Android R8 release | `gate5-android` | `run android --release` (R8-shrunk, signed with a throwaway key, installed over debug): `android-smoke: all 9 steps passed` | [getting-started-android.md](getting-started-android.md), [cli-android-release.md](cli-android-release.md) |
| iOS simulator | `gate5-ios` | `run ios --simulator <tallest iPad>`: `window open`; native-view: `native-view: window open`, `no native view: no-view` | [getting-started-ios.md](getting-started-ios.md), [cli-ios.md](cli-ios.md) |
| Web, Chromium + Firefox | `gate5-web` | `run web`: `at http://127.0.0.1:8765/`; native-view `-- offset`: `at http://127.0.0.1:8770/?offset`; `--release` with no `wasm-opt not found`; [web-checks.mjs](../scripts/web-checks.mjs) all ok, headless Chromium and Firefox, desktop and mobile | [getting-started-web.md](getting-started-web.md), [cli-web.md](cli-web.md) |
| macOS | `gate5-macos` | `build macos`: `plutil -lint` and `codesign --verify --strict` pass; `run macos`: `window open`; native-view's two lines | [getting-started-macos.md](getting-started-macos.md), [cli-desktop.md](cli-desktop.md) |
| Linux | `gate5-linux` | `run linux` in a headless GNOME Shell (Wayland, lavapipe): `window open`; native-view's two lines | [getting-started-linux.md](getting-started-linux.md), [cli-desktop.md](cli-desktop.md) |
| Windows | `gate5-windows` | `run windows`: `window open`; native-view's two lines | [getting-started-windows.md](getting-started-windows.md), [cli-desktop.md](cli-desktop.md) |
| Release signing | `gate5-release-signing` | `build android --release` (`.aab`) and `--apk`: `apksigner verify` and `keytool -printcert` show `CN=Parallax CI`; `bundletool validate` passes; a universal APK from the bundle verifies | [cli-android-release.md](cli-android-release.md) |

Shared docs: [getting-started.md](getting-started.md) (toolchain, installing the CLI, `parallax.toml`),
[touch-and-mouse.md](touch-and-mouse.md), [platform-feel.md](platform-feel.md), [credits.md](credits.md).

## Known flake

`android-smoke` on CI's emulator once lost the device mid-run (`adb: device offline`, run
[46156622559](https://github.com/xuckless/parallax/actions/runs/46156622559)); the emulator, not the app. A rerun
passes. One rerun is allowed for it; a second failure is a real failure.

## Owed by the owner (not part of the gate)

- iOS device: `cargo parallax run ios --device` with only the team id in `parallax.toml`, Xcode signing with the
  signed-in account. Prepared on pixl-mac in `/Users/Shared/parallax/w16-ios-device`.
- macOS windows on screen: the `.app`, its icon and both examples' windows, by eye. Steps in
  `/Users/Shared/parallax/w16-desktop-macos/CHECK.md`.

**Verdict:** Gate 5 passes; 0.1.11 ships and closes v0.1.x. v0.2.x (accessibility, Phase 6) is next.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.7.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
