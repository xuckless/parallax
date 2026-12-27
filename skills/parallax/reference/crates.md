# Crates

Up: [SKILL.md](../SKILL.md) · See also: [the facade](../../../guide/facade.md), [versions](../../../guide/stability.md), [plugins](../../../docs/plugins.md)

| Crate | Tier | Is |
|---|---|---|
| `parallax` | Core | the facade; entry points `app`, `app_fixed`, `android_app!`, `android_app_fixed!`, `run`, `android_main!`; `parallax::{gpui, widgets, motion, router, platform, ext, icons, prelude}` |
| `parallax-gpui*` (our patched [GPUI](https://github.com/zed-industries/gpui)), `parallax-platform`, `parallax-android`, `parallax-ios`, `parallax-web`, `parallax-ext` | Core | the GPUI fork and backends, behind the facade |
| `cargo-parallax` | Core | the CLI |
| `parallax-inspect` | Core | what [`cargo parallax inspect`](../../../docs/cli-inspect.md) and a debug build say to each other, behind `parallax`'s `inspect` feature |
| `parallax-inlay-code-generator` | Core | inlay TOML specs to Rust, Swift and Kotlin, behind `cargo parallax inlays` |
| `parallax-widgets`, `parallax-motion`, `parallax-router`, `parallax-icons` | Essentials | widgets, layout and theme; motion and navigator; typed pages with addresses ([router](../../../docs/router.md)); Lucide icons (all via the facade) |
| `parallax-looks` (was `parallax-presets`) | Essentials | `Look` and `LOOKS`: themes as data (own dependency) |
| `parallax-inlay` | Plugin | `Inlay`, `NativeObject`, `InlayScrollGroup`: OS views as elements (own dependency) |
| `parallax-inlay-controls`, `-app-bars`, `-web-view`, `-video`, `-map`, `-camera`, `-pdf`, `-pay-button` | Plugin | the ready-made inlays (each its own dependency) |
| `parallax-system` (was `parallax-native-ui`) | Plugin | `alert`, `action_sheet`, `popup_menu`, `pick_date`, `share`, `pick_files`, `pick_images`, `save_file`, `pick_colour` (own dependency) |
| `parallax-passkeys` | Plugin | `create_passkey`, `sign_in_with_passkey`, `passkeys_are_supported`: the OS's own passkey sheet ([passkeys](../../../docs/passkeys.md); own dependency) |
| `parallax-3d` | Plugin | `Viewport3d`: glTF [models](../../../docs/plugin-3d-models.md) or your wgpu renderer in a native-view hole, every target but X11 (own dependency) |
| `parallax-style` | Plugin | CSS `transition`, Tailwind variants and animations, Framer `layoutId`, stagger, keyframes, scroll timelines (own dependency) |
| `parallax-animated-svg` | Plugin | `Stylesheet`, `Drawing`, `animated_svg`: SVG drawings styled and animated by CSS ([animated-svg](../../../docs/animated-svg.md); own dependency) |
| services (`parallax-notifications`, ..) and parts (`parallax-data-table`, ..) | Plugin | [which to add](../app/services.md) (each own dependency) |
