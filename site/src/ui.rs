//! Square, constructed Parallax UI building blocks:
//! - `px_btn`: 2px border button that lifts (-4,-4) on hover with two depth shadows (tube + graphite).
//! - `echo_heading`: Geist 800 uppercase display heading with two echo copies and its tear bands.
//! - `outlined_text`: outlined display text (white stroke over a ground-coloured fill).
//! - `viewpoints_stack_canvas`: the four depth planes of "One scene, many viewpoints".

use parallax::gpui::{
    AnyElement, App, BoxShadow, Div, ElementId, Font, FontFeatures, FontStyle, FontWeight, Role,
    SharedString, Stateful, TextAlign, TextRun, Window, canvas, div, point, prelude::*, px,
};

use crate::brand::{paint_poly, paint_poly_stroke};
use crate::fx::Band;
use crate::tokens::{ASH, BLACK, FONT_SANS, GRAPHITE, STEEL, WHITE, colour, colour_alpha};

/// Hover shadow for `.px-btn`: 4px tube + 8px graphite hard offset shadows.
fn btn_hover_shadows(tube: u32) -> Vec<BoxShadow> {
    [(tube, 4.0), (GRAPHITE, 8.0)]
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

/// Outlined display text: 8-direction stroke copies behind a black fill (`-webkit-text-stroke` with
/// `paint-order: stroke fill`). `filled_hover` draws it filled white with the tube and graphite echoes instead.
pub fn outlined_text(
    text: &str,
    font_size: f32,
    filled_hover: bool,
    tube: u32,
    alpha: f32,
    tint: Option<u32>,
) -> AnyElement {
    let upper = text.to_uppercase();
    let lh = font_size * 0.94;
    let stroke_r = (font_size * 0.028).clamp(1.5, 3.5);
    let stroke_hex = tint.unwrap_or(WHITE);

    let text_div = |hex: u32, a: f32| {
        div()
            .font_family(FONT_SANS)
            .font_weight(FontWeight::EXTRA_BOLD)
            .text_size(px(font_size))
            .line_height(px(lh))
            .whitespace_nowrap()
            .text_color(colour_alpha(hex, a))
            .child(upper.clone())
    };

    if filled_hover {
        return div()
            .relative()
            .child(
                div()
                    .absolute()
                    .left(px(font_size * 0.1))
                    .top(px(font_size * 0.1))
                    .child(text_div(GRAPHITE, alpha)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(font_size * 0.05))
                    .top(px(font_size * 0.05))
                    .child(text_div(tube, alpha)),
            )
            .child(div().relative().child(text_div(WHITE, alpha)))
            .into_any_element();
    }

    // Sixteen directions keep the stroke even on round letters.
    let mut container = div().relative();
    for k in 0..16 {
        let a = k as f32 * std::f32::consts::TAU / 16.0;
        container = container.child(
            div()
                .absolute()
                .left(px(a.cos() * stroke_r))
                .top(px(a.sin() * stroke_r))
                .child(text_div(stroke_hex, alpha)),
        );
    }
    container
        .child(div().relative().child(text_div(BLACK, alpha)))
        .into_any_element()
}

/// Paint one line of Geist at `at` (top-left), `size` px, weight `weight`, colour `hex` at `alpha`.
pub fn paint_label(
    window: &mut Window,
    cx: &mut App,
    at: parallax::gpui::Point<parallax::gpui::Pixels>,
    text: SharedString,
    (size, weight): (f32, FontWeight),
    hex: u32,
    alpha: f32,
) {
    let run = TextRun {
        len: text.len(),
        font: Font {
            family: FONT_SANS.into(),
            features: FontFeatures::default(),
            fallbacks: None,
            weight,
            style: FontStyle::Normal,
        },
        color: colour_alpha(hex, alpha),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shaped = window
        .text_system()
        .shape_line(text, px(size), &[run], None);
    let _ = shaped.paint(at, px(size * 1.2), TextAlign::Left, None, window, cx);
}

/// The four depth planes (Your app, GPUI, Parallax, Renderers) at Z-00, Z-160, Z-320, Z-480: near is white, far is
/// darker, the hot one in the tube colour and lifted 70 px. `gap` is the depth between planes (px).
pub struct StackView {
    pub hot: usize,
    pub pointer: (f32, f32),
    pub gap: f32,
    pub tube: u32,
    pub alpha: f32,
    pub hot_level: f32,
}

pub fn viewpoints_stack_canvas(
    v: StackView,
    names: [&'static str; 4],
    height_px: f32,
) -> AnyElement {
    // Near to far, one value per plane. To add a plane: a name and a value.
    const VALUES: [u32; 4] = [WHITE, ASH, STEEL, GRAPHITE];
    canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            if v.alpha <= 0.001 {
                return;
            }
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let ox = f32::from(bounds.origin.x) + w * 0.40;
            let oy = f32::from(bounds.origin.y) + h * 0.48;
            let pw = (w * 0.46).clamp(120.0, 260.0);
            let ph = (h * 0.60).clamp(150.0, 290.0);
            let yaw = (-34.0 + v.pointer.0 * 10.0_f32).to_radians();
            let pitch = (8.0 - v.pointer.1 * 6.0_f32).to_radians();
            let d = 1400.0;
            let project = |x: f32, y: f32, z: f32| {
                let x1 = x * yaw.cos() + z * yaw.sin();
                let z1 = -x * yaw.sin() + z * yaw.cos();
                let y1 = y * pitch.cos() - z1 * pitch.sin();
                let z2 = y * pitch.sin() + z1 * pitch.cos();
                let f = d / (d - z2).max(1.0);
                point(px(ox + x1 * f), px(oy + y1 * f))
            };
            // Back to front, so nearer planes cover farther ones.
            for i in (0..4).rev() {
                let hot = i == v.hot;
                let z = -(i as f32) * v.gap + if hot { 70.0 } else { 0.0 };
                let (hw, hh) = (pw * 0.5, ph * 0.5);
                let pts = [
                    project(-hw, -hh, z),
                    project(hw, -hh, z),
                    project(hw, hh, z),
                    project(-hw, hh, z),
                ];
                let a = if hot { v.alpha * v.hot_level } else { v.alpha };
                let hex = if hot { v.tube } else { VALUES[i] };
                paint_poly(window, &pts, colour_alpha(BLACK, v.alpha));
                paint_poly_stroke(window, &pts, 2.0, colour_alpha(hex, a));
                let name_at = project(-hw + 14.0, -hh + 12.0, z);
                paint_label(
                    window,
                    cx,
                    name_at,
                    names[i].to_uppercase().into(),
                    (15.0, FontWeight::EXTRA_BOLD),
                    hex,
                    a,
                );
                let z_at = project(-hw + 14.0, hh - 28.0, z);
                let label: SharedString = format!("Z-{:02}", i * 160).into();
                paint_label(window, cx, z_at, label, (13.0, FontWeight::MEDIUM), hex, a);
            }
        },
    )
    .w_full()
    .h(px(height_px))
    .into_any_element()
}
