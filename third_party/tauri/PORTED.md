# Code ported from Tauri

Tauri ([tauri-apps/tauri](https://github.com/tauri-apps/tauri)) is `Apache-2.0 OR MIT` (see `LICENSE-APACHE` and
`LICENSE-MIT` here, its root licence files). Parallax uses it under Apache-2.0, cargo-parallax's own licence, so the
crate's licence expression is unchanged; the credit is in `NOTICE`. Only files whose own SPDX header is
`Apache-2.0` / `MIT` are ported: `crates/tauri-macos-sign` as a crate is also `MPL-2.0` (its `apple_codesign`
module), which is copyleft and never read for a port (AGENTS.md porting rule 11). Every file that ports Tauri code
gets one row (AGENTS.md porting rules 3, 4 and 10 apply as for Flutter). Pinned commit:
`bd9e9fd08f9339e5d32aaf9147d3eed768d1a72c` (`dev`, 2026-12-02).

Sync rule: when a Tauri release changes a source path below, diff it between the pinned commit and the release and
port the fixes (new nested-code folders, notarytool output changes).

| Tauri path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `crates/tauri-bundler/src/bundle/macos/app.rs` | `bd9e9fd` | `crates/cli/src/macos_sign.rs` (`NESTED_CODE_FOLDER`, `NESTED_BUNDLES`, `nested_code`, the `xattr -crs` step) | port | everything but the nested-code walk (`add_nested_code_sign_path`, `add_framework_sign_path`, `add_executable_bundle_sign_path`, joined into one walk and a bundle-extension table), its inside-out order and `remove_extra_attr`: bundling (Info.plist, icons, `Assets.car`, frameworks copied from the system, resources, sidecar binaries, custom files: cargo-parallax's macos.rs makes the bundle), the `--no-sign` flag (`macos.codesign = false`), `walkdir` (`std::fs::read_dir`, sorted), the source/destination path pair (the walk runs in the finished bundle). Changed: notarization runs only when asked for (`--notarize`, `macos.notarize`), never by finding credentials in the environment |
| `crates/tauri-bundler/src/bundle/macos/dmg/mod.rs` | `bd9e9fd` | `crates/cli/src/macos_sign.rs` (`plan`'s dmg steps) | port | everything but the rule that a dmg is signed only with a real identity (tauri-apps/tauri#12288): `bundle_dmg.sh` and its window layout, background, icon positions and `/Applications` link (`hdiutil create -srcfolder` makes a plain dmg), the Finder automation hint. Added: a notarized bundle's dmg is notarized, stapled and assessed too |
| `crates/tauri-macos-sign/src/keychain.rs` | `bd9e9fd` | `crates/cli/src/macos_sign.rs` (`codesign`) | port | everything but `Keychain::sign`'s codesign arguments (`--force`, `--options runtime` for executables, `--entitlements`): temporary keychains and certificate import from `APPLE_CERTIFICATE` (credentials never pass through cargo-parallax; the certificate is in the developer's own keychain), `--keychain`, team-based identity lookup. Added: `--timestamp`, which notarization requires |
| `crates/tauri-macos-sign/src/lib.rs` | `bd9e9fd` | `crates/cli/src/macos_sign.rs` (`notarize`, `execute`, `Submission`) | port | everything but `notarize_inner` and `staple_app`: the `ditto -c -k --keepParent --sequesterRsrc` zip, `notarytool submit --output-format json --wait`, `NotarytoolSubmitOutput` and its Accepted check, `notarytool log <id>` on rejection, `stapler staple -v`. Dropped: Apple ID / app-specific password / API key credentials (`AppleNotarizationCredentials`, `notarytool_args`: cargo-parallax passes only `--keychain-profile <name>`), signing the zip, the temp dir, notarizing without waiting. Added: `stapler validate` and `spctl --assess` after stapling, and stapling's exit status is checked |
| `crates/tauri-plugin/src/build/mod.rs` (`Builder::android_path`, `ios_path`) | `bd9e9fd` | `crates/cli/src/plugin.rs` (`android.java`, `ios.sources`) | pattern (no code copied) | the build script that passes the folders through Cargo `links` metadata (→ `[package.metadata.parallax]`, read by cargo-parallax from `cargo metadata`); the Android library and Swift package projects in those folders (→ plain Java and Swift sources compiled into the app); the command and permission schemas |

Wave 21 pin (Phase 9, lane 0, 2026-12-03): tauri-apps/plugins-workspace `dialog-v3.0.0-alpha.4` (`3d836244bcb97cb1620405e8d1887da285a793d4`) for `plugins/dialog` (`DialogPlugin.kt`, `FilePickerUtils.kt`, `FilePickerController.swift`).
