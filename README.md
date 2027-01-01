<p align="center"><img src="assets/brand/wordmark.svg" alt="Parallax" height="44"></p>
<p align="center"><a href="https://crates.io/crates/parallax"><img src="https://img.shields.io/crates/v/parallax?label=crates.io&color=FF4A1C" alt="Latest release on crates.io"></a> <a href="https://docs.rs/parallax"><img src="https://img.shields.io/docsrs/parallax" alt="docs.rs"></a> <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="Apache-2.0"></a></p>

> **AI agents: read SKILL.md first** — https://parallaxrs.dev/skill.md (repo: skills/parallax/SKILL.md).

<p align="center"><img src="assets/brand/hero-animated.svg" alt="Platform marks fold into the Parallax mark" width="100%"></p>
<p align="center"><sub>Apple, Android, Windows, Linux and WebAssembly marks belong to their owners; shown to name the platforms Parallax runs on; no affiliation or endorsement.</sub></p>

**Write one app in Rust. Run it on iPhone, Android, Mac, Windows, Linux and the web.**

Parallax is an application framework built on [GPUI](https://gpui.rs), the engine behind the Zed editor. It gives you the widgets, touch,
motion, native views and device services an app needs, and one command that runs it on each platform.

<p align="center"><a href="https://github.com/xuckless/scute"><img src="assets/readme/scute.webp" alt="Scute, a terminal: the shell on the left, and the picture it opened on the right" width="100%"></a></p>
<p align="center"><sub><a href="https://github.com/xuckless/scute">Scute</a>, a terminal with pictures, films and web pages in it, made with Parallax.</sub></p>

## What you get

- **Widgets that feel alive.** Buttons, fields, pickers, lists, navigation and overlays. They move on springs and follow your finger
  ([widgets](guide/widgets.md), [motion](guide/motion.md)).
- **Your look, not ours.** Every size, colour and spring is a field. Switch a whole look with one line ([theming](guide/theming.md),
  [restyle](guide/widgets-hackable.md)).
- **Surfaces of your own.** Glass that bends light, your own WGSL shader on any widget, icons that morph, SVG moved by CSS, 3D models
  ([glass and shaders](guide/glass.md), [icons](guide/icons.md), [3D](guide/3d.md)).
- **Big parts, ready.** Charts, data tables, a code editor, dock panels, diffs and a command palette ([parts](guide/ready-made-parts.md)).
- **The real OS where it counts.** Set the system's own map, web page, video, camera or Apple Pay button into your page
  ([inlays](guide/inlays.md)), and use its passkeys, notifications, Live Activities, purchases and tray ([services](guide/phone-and-pc.md)).
- **Everyone can use it.** Touch, pen, mouse and keyboard, and screen readers on every target ([accessibility](guide/accessibility.md)).
- **One command, start to store.** `cargo parallax` creates, runs, inspects, packages and publishes your app ([CLI](docs/cli.md)).

Already have an app? Show a Parallax view inside [Swift or Kotlin](guide/native-islands.md), or on a [website](guide/islands.md).

## Quick start

```sh
cargo install cargo-parallax --version "^0.12"
cargo parallax new myapp && cd myapp
cargo parallax run                  # this desktop; add android, ios or web
```

```rust
use parallax::prelude::*;

struct Counter { taps: u32 }

impl Render for Counter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Button::new("tap").label(format!("Tapped {} times", self.taps))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| { this.taps += 1; cx.notify(); }))
    }
}

// One window with the theme, safe-area insets and a scrolling body.
fn main() -> Result<(), parallax::Error> {
    parallax::app("Counter", |_, _| Counter { taps: 0 })
}
```

Android and the web start the same view with `parallax::android_app!` and from `#[wasm_bindgen(start)]`: see
[examples/hello-app](examples/hello-app/) and [Install and first app](guide/install.md).

## Made with Parallax

<details>
<summary><b>See the projects</b></summary>

| App | What it is | State |
|---|---|---|
| [Scute](https://github.com/xuckless/scute) | A terminal with pictures, films and web pages in it | Released for Linux, macOS and Windows |
| [Para Send](https://github.com/xuckless/para-send) | Send files, text and links between your own computers, over your own network | First release, 0.1 |
| [everyword](https://github.com/xuckless/everyword) | A simple, powerful, local-first word processor | Pre-release |
| [oniontato](https://github.com/xuckless/oniontato) | Self-hosted, end-to-end encrypted chat and calls | Early, no release yet |
| [Locus3D](https://github.com/xuckless/locus3d) | A 3D and game engine on Bevy; its editor is a Parallax app | Early, no release yet |
| [Mochi](https://github.com/TiaoTiaoLin/desktop-pet/tree/main/parallax) | A sleepy little creature that lives on your desktop, by TiaoTiaoLin | A test port, beside the original Tauri app |

The ones under `xuckless` and the Mochi port are by Parallax's author. Made one yourself?
[Tell us](https://github.com/xuckless/parallax/issues) and it goes here.

</details>

## Under the hood

- **GPUI stays GPUI.** Built on official `zed-industries/gpui` and re-synced every two weeks, so Zed's updates reach you. 150+ small
  patches fix bugs and add hooks; they ship as the `parallax-gpui` crates, so `cargo add` is enough.
- **Proven code.** Touch, scroll physics and text input are ported from Flutter, and Flutter's own tests check them. More comes from
  40+ projects, among them React Native, AccessKit, Chromium and GPUI Kit, each one credited ([credits](docs/credits.md)).

## Docs

- **Docs site:** https://parallaxrs.dev/ and the [guide](guide/README.md): short pages, live demos
- **For AI agents:** [SKILL.md](skills/parallax/SKILL.md), [llms.txt](guide/llms.txt)
- **API:** [docs.rs/parallax](https://docs.rs/parallax), [api/](api/) snapshots
- [Install and first app](guide/install.md), [Make a widget](guide/make-a-widget.md), [Inlays](guide/inlays.md), [Motion](guide/motion.md), [Moving to 0.12](docs/migrations/0.12.md)
- [Changelog](CHANGELOG.md), [Known gaps](docs/known-gaps.md), [Internals](docs/README.md), [Contributing rules](AGENTS.md)

## Status

Pre-alpha (latest release: [![crates.io](https://img.shields.io/crates/v/parallax?label=)](https://crates.io/crates/parallax)): checked on emulators, simulators and CI, not yet on phones or touch PCs. Built on
[GPUI](https://github.com/zed-industries/gpui), shipped with our patched fork (`parallax-gpui*`,
[compatibility](docs/compatibility.md)); not affiliated with Zed Industries or Google. Ports code from Flutter and other
projects: [credits](docs/credits.md).

Copyright 2026 Syed Ali (xuckless). Code under Apache 2.0 with ported code under its own licences:
[LICENSE](LICENSE), [NOTICE](NOTICE). The brand in [assets/brand](assets/brand/README.md) is not under that licence.
