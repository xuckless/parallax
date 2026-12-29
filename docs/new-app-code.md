# Your first app: the code

The three source files of [new-app.md](new-app.md)'s crate. Every target runs the same `launch` and `open_window`; only
the entry point differs, and applies [the platform's feel](platform-feel.md) before your code.

`src/app.rs`, the app, a button that counts taps:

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

/// Once per process: the widgets.
pub fn launch(cx: &mut App) {
    parallax::widgets::init(cx);
}

pub fn open_window(cx: &mut App) {
    // The window opens asynchronously: detach the task (dropping it cancels the request); failures are logged.
    cx.open_window(WindowOptions::default(), |window, cx| {
        // The look (no default theme: the app picks): neutral, light or dark as the OS is, sized for the input and the screen.
        match parallax::platform::behaviour::device_behaviour() {
            Ok(row) => Theme::sync_window(window, cx, row, move |appearance, sizing| {
                Theme::neutral_sized(appearance, &row, &sizing)
            })
            .detach(),
            Err(error) => log::error!("no behaviour row: {error}"),
        }
        let view = cx.new(|_| Counter { taps: 0 });
        cx.new(|cx| Root::new(view, window, cx))
    })
    .detach_and_log_err(cx);
}
```

`Root` draws what lies over the view: dialogs, toasts, the inspector ([widgets.md](widgets.md)). `src/main.rs`, the desktop and iOS entry point. It declares the app's modules itself (a new one goes in
both files, or in app.rs): [`cargo parallax dev`](cli-dev.md) patches a running app only in the modules of its binary:

```rust
mod app;
fn main() -> Result<(), parallax::Error> {
    // `new` also writes the lines that set up env_logger here.
    parallax::run(|cx| {
        app::launch(cx);
        app::open_window(cx);
    })
}
```

`src/lib.rs`, the library Android ([once per Activity](android-multi-window.md)) and the web load:

```rust
pub mod app;

parallax::android_main!(app::launch, app::open_window);

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    parallax::platform::web_init(); // panic hook and console logger
    if let Err(error) = parallax::run(|cx| {
        // A browser gives an app no fonts. Yours: `cx.text_system().add_fonts` before this line, which then adds none.
        parallax::load_web_fallback_font(cx);
        app::launch(cx);
        app::open_window(cx);
    }) { log::error!("no web platform: {error}"); }
}
```

Without any font the first text drawn panics. `load_web_fallback_font` adds the facade's Geist Regular (126 KB), or
`cx.text_system().add_fonts(vec![include_bytes!("../fonts/MyFont.ttf").as_slice().into()])`.

---
*Last updated: 2026-12-26 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
