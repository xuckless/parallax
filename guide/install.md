# Install and first app

> **AI agents: read SKILL.md first** — https://parallaxrs.dev/skill.md (repo: skills/parallax/SKILL.md).

**In short:** install Rust and one tool, one command to write the app, and run the same app on your desktop, a phone or a
browser. Per-target SDKs are on [Platforms](platforms.md).

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
cargo install cargo-parallax --version "^0.12"
cargo parallax new myapp && cd myapp
```

## Files

`new` wrote them; this is what they hold.

`rust-toolchain.toml` is the line's Rust (1.100.0 on 0.10) plus the mobile and web targets:

```toml
[toolchain]
channel = "1.100.0"
targets = ["aarch64-linux-android", "x86_64-linux-android", "aarch64-apple-ios", "aarch64-apple-ios-sim", "wasm32-unknown-unknown"]
```

`Cargo.toml` depends on the facade only ([The facade](facade.md)):

```toml
[lib]
crate-type = ["cdylib"]   # the Android .so and the web .wasm

[dependencies]
parallax = "0.12"
log = "0.4"
```

`parallax.toml` names the app:

```toml
[app]
name = "My App"
id = "com.example.myapp"
```

## The code

`src/app.rs`, shared by every target (`mod app;` in both `main.rs` and `lib.rs`), so [`cargo parallax dev`](../docs/cli-dev.md)
shows each save in the running app:

```rust
use parallax::prelude::*;

struct Counter { taps: u32 }

impl Render for Counter {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Clear of a phone's status bar, home indicator and cutouts; the background goes on under them.
        let safe = window.insets().safe_area;
        div().size_full().flex().flex_col().gap(px(12.))
            .pt(safe.top + px(24.)).pr(safe.right + px(24.)).pb(safe.bottom + px(24.)).pl(safe.left + px(24.))
            .bg(cx.theme().colors.background).text_color(cx.theme().colors.foreground)
            .child(format!("Tapped {} times", self.taps))
            .child(Button::new("tap").variant(ButtonVariant::Primary).child("Tap").on_click(
                cx.listener(|this, _: &ClickEvent, _, cx| { this.taps += 1; cx.notify(); }),
            ))
    }
}
```

The entry points (`launch`, `open_window`, `main.rs`, Android's `android_main!`, the web's `start`) are in
[docs/new-app-code.md](../docs/new-app-code.md). Then:

```sh
cargo parallax run            # this machine's desktop; add android, ios or web
```

## See it, change it

```sh
cargo parallax dev                              # runs the app and shows each save in it
cargo parallax inspect tree                     # in another terminal: what is on screen, as a screen reader would hear it
cargo parallax inspect tap 'role:button[Tap]'   # and drive it
```

[`dev`](../docs/cli-dev.md) says for each save whether it was shown, patched or built again. [`inspect`](../docs/cli-inspect.md)
also takes screenshots and serves AI agents over MCP. Both are for debug builds. A later release line is one command:
[`cargo parallax upgrade`](../docs/cli-upgrade.md) raises the app's requirements and lists what may need a change.

Next: [Make your own widget](make-a-widget.md), [Widgets](widgets.md), [Platforms](platforms.md).

---
*Last updated: 2026-12-30 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
