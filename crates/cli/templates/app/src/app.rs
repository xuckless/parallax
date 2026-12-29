//! {{class}}: a button that counts taps. The app itself, the same on every target: main.rs starts it on desktop and iOS,
//! lib.rs on Android and the web. Both declare it with `mod app;`, and so your next modules: `cargo parallax dev` patches a
//! running app only in code main.rs reaches this way.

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
        // What dialogs, menus, the inspector and `cargo parallax dev` draw over the view.
        cx.new(|cx| Root::new(view, window, cx))
    })
    .detach_and_log_err(cx);
}
