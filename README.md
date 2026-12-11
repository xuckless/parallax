<p align="center"><img src="assets/brand/wordmark.svg" alt="Parallax" height="44"></p>

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

<p align="center"><img src="assets/brand/hero-animated.svg" alt="Platform marks fold into the Parallax mark" width="100%"></p>
<p align="center"><sub>Apple, Android, Windows, Linux and WebAssembly marks belong to their owners; shown to name the platforms Parallax runs on; no affiliation or endorsement.</sub></p>

**One GPUI app. Android, iOS, web, macOS, Windows, Linux.** Parallax takes [GPUI](https://gpui.rs) everywhere, with
each platform's touch, scroll and text-input feel.

| | | | |
|---|---|---|---|
| <img src="assets/brand/icon-platforms.svg" width="48" alt=""><br>**Six targets**<br>one app, one CLI | <img src="assets/brand/icon-touch.svg" width="48" alt=""><br>**Touch first**<br>touch, pen, mouse | <img src="assets/brand/icon-widgets.svg" width="48" alt=""><br>**Widgets**<br>themed as data | <img src="assets/brand/icon-motion.svg" width="48" alt=""><br>**Motion**<br>springs, pages |
| <img src="assets/brand/icon-glass.svg" width="48" alt=""><br>**Glass**<br>backdrop materials | <img src="assets/brand/icon-hdr.svg" width="48" alt=""><br>**HDR**<br>windows and images | <img src="assets/brand/icon-native.svg" width="48" alt=""><br>**Native UI**<br>alerts, pickers, views | <img src="assets/brand/icon-access.svg" width="48" alt=""><br>**Accessible**<br>screen readers |

## Quick start

```sh
cargo install cargo-parallax --version "^0.8"
cargo new --lib myapp && cd myapp   # then: parallax = "0.8" in Cargo.toml, a parallax.toml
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

## Docs

- **Docs site:** https://xuckless.github.io/parallax/ and the [guide](guide/README.md): short pages, live demos
- **For AI agents:** [SKILL.md](skills/parallax/SKILL.md), [llms.txt](guide/llms.txt)
- **API:** [docs.rs/parallax](https://docs.rs/parallax), [api/](api/) snapshots
- [Install and first app](guide/install.md), [Widgets](guide/widgets.md), [Looks](guide/looks.md), [Motion](guide/motion.md)
- [Changelog](CHANGELOG.md), [Roadmap](ROADMAP.md), [Internals](docs/README.md), [Contributing rules](AGENTS.md)

## Status

Pre-alpha, current release 0.7.1: checked on emulators, simulators and CI, not yet on phones or touch PCs. Built on
[GPUI](https://github.com/zed-industries/gpui), shipped with our patched fork (`parallax-gpui*`,
[compatibility](docs/compatibility.md)); not affiliated with Zed Industries or Google. Ports code from Flutter and other
projects: [credits](docs/credits.md).

Copyright 2026 Syed Ali (xuckless). Code under Apache 2.0 with ported code under its own licences:
[LICENSE](LICENSE), [NOTICE](NOTICE). The brand in [assets/brand](assets/brand/README.md) is not under that licence.
