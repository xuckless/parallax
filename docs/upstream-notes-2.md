# Upstream notes (continued)

The rows after [upstream-notes.md](upstream-notes.md), which reached its length limit; same rules: add a row, with
the upstream commit, when upstream surprises you ([AGENTS.md](../AGENTS.md), Workflow), and read both at every sync
([upstream.md](upstream.md)).

| Date | Source | Note |
|---|---|---|
| 2026-12-03 | zed `0ad6d70` | `gpui_apple`'s lib tests don't build with the features its own test build turns on: they need `test-support,objc2-core-video/CVBase` (and `objc2-metal/objc2-core-foundation` for the renderer's), so [material-metal.md](material-metal.md) gives the full command. |
| 2026-12-03 | gpui-pre 0.3.16 snapshot of zed `0ad6d70` | `gpui_apple`'s `build.rs` runs cbindgen over the crate's own `vendor/gpui` copy of gpui's `scene.rs`, `geometry.rs`, `window.rs`… (marked `Modified for gpui-pre`), not over the gpui crate it links: a type the Metal shaders share must be declared in the apple crate's own sources (patch 0152's `metal_backdrop.rs`), or the vendored copy patched too. |
| 2026-12-03 | naga 30 | naga's HLSL backend binds samplers through a sampler heap (shader model 5.1+ descriptor heaps), which Direct3D 11 lacks: material shaders read the blur pyramid with `textureLoad` and filter by hand (patch 0154, [material-shaders-renderers.md](material-shaders-renderers.md)). |
| 2026-12-03 | zed `0ad6d70` | Zed's workspace pins `wgpu` by git revision, not by a crates.io release, and has no `naga` entry: patch 0154's Zed manifest patch names naga's version itself (30, the one that revision uses), and a wgpu bump must bump it too. |
| 2026-12-03 | zed `0ad6d70` | `Styled` has no `font_fallbacks` builder (only the text style's field): parallax-widgets' `Root` sets `text_style().font_fallbacks` itself. The test contexts' `test_window` (`app/test_context.rs`) is `pub(crate)`, so a test outside gpui can't reach its `TestWindow`. |
| 2026-12-03 | zed `0ad6d70` | `Window::window_handle()` (GPUI's `AnyWindowHandle`) shadows raw-window-handle's `HasWindowHandle::window_handle`: call it fully qualified. The test window answers `HandleError::NotSupported`, a real one a handle or (Android, surface gone) `Unavailable`, so the system-colour code tells test from OS by the error. |
| 2026-12-03 | zed `0ad6d70` | `gpui_web` updates `window.appearance()` from its `prefers-color-scheme` listener, after the page's own change: a read straight after a scheme switch can still see the old one, so the web system-colour checks wait for the snapshot. |
| 2026-12-03 | zed `0ad6d70` | `HeadlessAppContext`'s windows render at scale factor 2: a 420 × 720 window's golden is 840 × 1440 ([presets-checks.md](presets-checks.md)). |
| 2026-12-03 | zed `0ad6d70` | iOS: `gpui_ios`'s view is the delegate of its own gesture recognizers, and its `gestureRecognizerShouldBegin` also gates the trackpad scroll recognizer and any an app adds; patch 0135 lets recognizers GPUI does not own begin. |
| 2026-12-03 | iPadOS 26.5 | The iPad menu bar is in the accessibility tree only while one of its menus is open: idb's `describe-all` sees the bar's items after a menu opens by its place ([native-ui-ios.md](native-ui-ios.md)). |
| 2026-12-03 | Windows Server 2022 (CI) | DXGI enumerates WARP ("Microsoft Basic Render Driver", vendor `0x1414`, device `0x8C`) without `DXGI_ADAPTER_FLAG_SOFTWARE`, so the flag alone calls it hardware; patch 0153's tier rule also matches its ids ([material-directx.md](material-directx.md#gpu-tier)). |
| 2026-12-03 | zed `0ad6d70` | `use gpui::*` brings in gpui's `test` attribute macro, which shadows the built-in `#[test]` in that module: import gpui's names one by one in code with plain tests (as [backdrop-demo.rs](../scripts/backdrop-demo.rs) does). |
| 2026-12-04 | zed `0ad6d70`, wgpu 30.0.2 | gpui_web allows one window per page (`WebWindowError::AlreadyOpen`), and GPUI asks for frames whatever a window's visibility; browsers don't throttle a canvas scrolled out of view, so a live animation off screen ran at 60 rAF/s. wgpu-hal's WebGL2 surface presents through the adapter's own GL context, so a second canvas can't share a WebGL2 device. Patches 0164–0167 ([web-islands.md](web-islands.md)). |
| 2026-12-04 | zed `0ad6d70` | gpui_web's `wheel` listener on the canvas is non-passive and calls `preventDefault` on every wheel event, so the page cannot scroll with the wheel while the pointer is over a GPUI canvas, even where the window does not scroll. Kept as upstream for islands (a demo that scrolls needs it); a page shows islands short enough to scroll past. |

---
*Last updated: 2026-12-04 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
