# plugin-hello

Parallax's sample plugin, the pilot of the plugin contract ([docs/plugins.md](../../docs/plugins.md)). Made by
`cargo parallax new --plugin plugin-hello`, then moved into the workspace: path dependencies instead of
`parallax = "0.4"`, the workspace's package fields and lints, and none of the files a plugin's own repository needs
(licences, rust-toolchain.toml, `.github/`). Never published. Until the facade's short names land on this branch it
still uses the `parallax::parallax_android` / `parallax_platform` paths where the template has `parallax::android` /
`platform`.

`plugin_hello::greeting(window)` answers from Java on Android, Swift on iOS and Rust elsewhere. Each native answer
includes a value the plugin declared for the app's manifest or Info.plist, so one run proves every metadata path:

| Declared in `[package.metadata.parallax]` | Proved by |
|---|---|
| `android.java` | `PluginHello.greeting` runs: "Hello from Java on Android …" |
| `android.application` | its `<meta-data>` is read back: "… from the manifest" |
| `android.proguard` | the same in a `--release` build, where R8 would drop the class |
| `ios.sources`, `ios.frameworks` | `plugin_hello_greeting` links and runs: "Hello from Swift on iOS …" |
| `ios.info_plist` | its key is read back: "… from Info.plist" |

Run: `cd example && cargo parallax run android` (or `ios`, `web`, none for this desktop); the app logs
`plugin-hello: <greeting>`. The check and its results: [docs/plugins.md](../../docs/plugins.md#pilot).
