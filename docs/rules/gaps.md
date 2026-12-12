# What Parallax adds, and what upstream GPUI already has

Up: [AGENTS.md](../../AGENTS.md) · See also: [upstream and patches](patches.md), [upstream.md](../upstream.md), [the facade](../facade.md)

Upstream GPUI already covers a lot. Parallax fills only the gaps:

| Area | Upstream GPUI has | Parallax adds |
|---|---|---|
| iOS | `gpui_platform_ios` (UIKit, Metal, CoreText, text input, safe area) | Nothing new. Patches only for gaps found. |
| Touch + gestures | `TouchEvent`, `gestures.rs` (tap→mouse, long press, pan, drag), `ScrollPhysics`, `SpringConfig` | Flutter's velocity tracker, scroll simulations, recognizer tuning, scale (pinch) and overscroll maths, ported into the fork; one platform behaviour table |
| Web | `gpui_platform_web` (WebGPU/WebGL2, touch, IME mirror) | `parallax-web`: semantics DOM for screen readers, other gaps |
| Android | Nothing | `parallax-android`: whole backend, built on Flutter's ported Android embedding |
| Desktop touch | Nothing on Windows, Linux, macOS | Patches feeding `TouchEvent` from each OS |
| Accessibility | AccessKit tree in core; macOS, Windows and Linux adapters | Android adapter, iOS adapter (`parallax-ios`), web semantics DOM, gaps elsewhere |
| Native views | macOS only | Native views under GPUI on Wayland, Windows, iOS, Android and the web (patches plus backend code) |
| Motion | Animation element, `SpringConfig` | `parallax-motion`: retargetable values, drivers, chains, page stack and per-platform transitions |
| Widgets | Nothing | `parallax-widgets`: stylable everyday widgets, theme as data; OS looks as presets over them |
| Tooling | Nothing for mobile builds | `cargo-parallax` CLI, plugin template |

Upstream's text-scale hook (`Platform::text_scale_factor`, Zed ec7624f) is filled by upstream on Linux and by Parallax
on Android, iOS and the web. Re-check this table against upstream at every sync. Upstream moves fast; never assume a gap is still a gap.

---
*Last updated: 2026-12-12 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
