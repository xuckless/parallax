//! A window of glass panels over coloured stripes, for scripts/windows-backdrop-check.sh (docs/material-directx.md):
//! the screenshot shows what the Direct3D 11 renderer draws of a backdrop material on the machine's GPU.
//!
//! Usage: backdrop-demo [panels]   (default 1; up to 10, in two rows of five)

use gpui::{
    App, AppContext as _, BackdropMaterial, Bounds, Context, IntoElement, ParentElement, Render,
    Styled, Window, WindowBounds, WindowOptions, div, hsla, px, size,
};
use gpui_platform::application;

const WIDTH: f32 = 800.;
const HEIGHT: f32 = 480.;
/// The stripes under the glass, 16 px each, repeating. Change a colour here and in the check script together.
const STRIPES: [(f32, f32, f32); 4] = [
    (0., 1., 0.5),
    (2. / 3., 1., 0.5),
    (1. / 6., 1., 0.5),
    (1. / 3., 1., 0.5),
];

struct Demo {
    panels: usize,
    logged: bool,
}

impl Render for Demo {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if !self.logged {
            self.logged = true;
            eprintln!(
                "backdrop-demo: window open, {} panels, tier {:?}",
                self.panels,
                window.material_tier()
            );
        }
        let stripes = (0..(WIDTH / 16.) as usize).map(|i| {
            let (h, s, l) = STRIPES[i % STRIPES.len()];
            div().w(px(16.)).h_full().bg(hsla(h, s, l, 1.))
        });
        let panels = (0..self.panels).map(|i| {
            let (column, row) = ((i % 5) as f32, (i / 5) as f32);
            div()
                .absolute()
                .left(px(24. + column * 154.))
                .top(px(60. + row * 200.))
                .w(px(136.))
                .h(px(160.))
                .rounded(px(24.))
                .backdrop(BackdropMaterial::glass())
        });
        div()
            .size_full()
            .relative()
            .flex()
            .flex_row()
            .children(stripes)
            .children(panels)
    }
}

fn main() {
    let panels = std::env::args()
        .nth(1)
        .and_then(|arg| arg.parse().ok())
        .unwrap_or(1usize)
        .min(10);
    application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(WIDTH), px(HEIGHT)), cx);
        let opened = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_, cx| {
                cx.new(|_| Demo {
                    panels,
                    logged: false,
                })
            },
        );
        // The window opens asynchronously; the detached task keeps the request alive. A failure goes to the log the
        // check script prints, rather than leaving it to time out waiting for "window open".
        cx.spawn(async move |_| {
            if let Err(error) = opened.await {
                eprintln!("backdrop-demo: cannot open the window: {error:#}");
            }
        })
        .detach();
        cx.activate(true);
    });
}
