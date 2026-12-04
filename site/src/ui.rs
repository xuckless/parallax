//! Square, constructed Parallax UI building blocks:
//! - `px_btn`: 2px border button that lifts (-4,-4) on hover with two depth shadows (tube + graphite).
//! - `echo_heading`: Geist 800 uppercase display heading with two echo copies and its tear bands.

use parallax::gpui::{
    AnyElement, BoxShadow, Div, ElementId, FontWeight, Role, SharedString, Stateful, div, point,
    prelude::*, px,
};

use crate::fx::Band;
use crate::tokens::{BLACK, FONT_SANS, GRAPHITE, STEEL, WHITE, colour, colour_alpha};

/// Hover shadow for `.px-btn`: 8px graphite at the back, 4px tube above it, hard offsets. GPUI paints shadows in
/// list order (a later one covers an earlier one), the reverse of CSS `box-shadow`, so the back one comes first.
fn btn_hover_shadows(tube: u32) -> Vec<BoxShadow> {
    [(GRAPHITE, 8.0), (tube, 4.0)]
        .map(|(hex, d)| BoxShadow {
            color: colour(hex),
            offset: point(px(d), px(d)),
            blur_radius: px(0.0),
            spread_radius: px(0.0),
            inset: false,
        })
        .to_vec()
}

/// Square 2px-bordered Parallax button (`.px-btn`, `.px-solid`, `.px-small`). `link` gives it the link role.
pub fn px_btn(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    (solid, small, link): (bool, bool, bool),
    tube: u32,
    alpha: f32,
) -> Stateful<Div> {
    let label_str: SharedString = label.into();
    let (bg, fg) = if solid {
        (WHITE, BLACK)
    } else {
        (BLACK, WHITE)
    };
    let (py_px, px_px, fs) = if small {
        (12.0, 18.0, 15.0)
    } else {
        (18.0, 28.0, 16.0)
    };
    let shadows = btn_hover_shadows(tube);
    let visible = alpha > 0.01;
    div()
        .id(id)
        .role(if link { Role::Link } else { Role::Button })
        .aria_label(label_str.clone())
        .when(visible, |d| d.cursor_pointer())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_h(px(44.0))
        .px(px(px_px))
        .py(px(py_px))
        .border_2()
        .border_color(colour_alpha(WHITE, alpha))
        .bg(colour_alpha(bg, alpha))
        .text_color(colour_alpha(fg, alpha))
        .font_family(FONT_SANS)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(fs))
        .line_height(px(fs))
        .whitespace_nowrap()
        .when(visible, move |d| {
            d.hover(move |style| {
                style
                    .shadow(shadows)
                    .mt(px(-4.0))
                    .mb(px(4.0))
                    .ml(px(-4.0))
                    .mr(px(4.0))
            })
        })
        .child(label_str)
}

/// What an `echo_heading` shows besides its text: pointer/scroll motion for the echoes, its strike, tear and twitch.
pub struct HeadingFx<'a> {
    /// Pointer x (-1..1) and scroll velocity offset (px): the echoes trail by them.
    pub motion: (f32, f32),
    pub alpha: f32,
    pub tint: Option<u32>,
    pub tear: &'a [Band],
    pub tube: u32,
}

/// Display heading with two depth echoes (`#8A8A8A`, `#3D3D3D`) trailing by pointer and scroll velocity, and the
/// bands of a tear over it (the first in the tube colour).
pub fn echo_heading(
    id: impl Into<ElementId>,
    lines: &[&'static str],
    font_size: f32,
    level: usize,
    fx: HeadingFx,
) -> AnyElement {
    let (mx, vy) = fx.motion;
    let lh = font_size * 0.94;
    let height = lh * lines.len() as f32;
    let text_joined = lines.join(" ");
    let alpha = fx.alpha;

    let render_lines = |hex: u32, a: f32| {
        div()
            .flex()
            .flex_col()
            .font_family(FONT_SANS)
            .font_weight(FontWeight::EXTRA_BOLD)
            .text_size(px(font_size))
            .line_height(px(lh))
            .whitespace_nowrap()
            .text_color(colour_alpha(hex, a))
            .children(lines.iter().map(|l| div().child(l.to_uppercase())))
    };
    // Echo offsets: (.045em, .09em) at rest, trailing further by pointer and scroll speed. Far echo first.
    let echoes =
        [(0.09, 6.0, 2.0, GRAPHITE), (0.045, 3.0, 1.0, STEEL)].map(|(em, mxk, vyk, hex)| {
            div()
                .absolute()
                .left(px(font_size * em - mx * mxk))
                .top(px(font_size * em + vy * vyk))
                .child(render_lines(hex, alpha))
        });
    let bands = fx.tear.iter().map(|b| {
        div()
            .absolute()
            .left_0()
            .right(px(-60.0))
            .top(px(b.top * height))
            .h(px(b.height * height))
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .left(px(b.dx))
                    .top(px(-b.top * height))
                    .child(render_lines(if b.tube { fx.tube } else { WHITE }, alpha)),
            )
    });

    div()
        .id(id)
        .relative()
        .role(Role::Heading)
        .aria_level(level)
        .aria_label(text_joined)
        .children(echoes)
        .child(
            div()
                .relative()
                .child(render_lines(fx.tint.unwrap_or(WHITE), alpha)),
        )
        .children(bands)
        .into_any_element()
}
