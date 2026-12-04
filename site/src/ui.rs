//! Square, constructed Parallax UI building blocks:
//! - `px_btn`: 2px border button that lifts (-4,-4) on hover with two depth shadows (tube + graphite).
//! - `echo_heading`: Geist 800 uppercase display heading with 2 scroll/pointer-reactive echo copies.
//! - `outlined_display`: Simulated outlined display text (white stroke effect over black fill).
//! - `viewpoints_stack`: 3D isometric depth planes canvas (`Z-00`, `Z-160`, `Z-320`, `Z-480`).

use parallax::gpui::{
    AnyElement, BoxShadow, Div, ElementId, FontWeight, Role, SharedString, Stateful, canvas, div,
    point, prelude::*, px,
};

use crate::brand::{paint_poly, paint_poly_stroke};
use crate::tokens::{BLACK, FONT_SANS, GRAPHITE, STEEL, WHITE, colour, colour_alpha};

/// Hover shadow for `.px-btn`: 4px tube + 8px graphite hard offset shadows.
pub fn btn_hover_shadows(tube: u32) -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: colour(tube),
            offset: point(px(4.0), px(4.0)),
            blur_radius: px(0.0),
            spread_radius: px(0.0),
            inset: false,
        },
        BoxShadow {
            color: colour(GRAPHITE),
            offset: point(px(8.0), px(8.0)),
            blur_radius: px(0.0),
            spread_radius: px(0.0),
            inset: false,
        },
    ]
}

/// Square 2px-bordered Parallax button (`.px-btn`, `.px-solid`, `.px-small`).
pub fn px_btn(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    solid: bool,
    small: bool,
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
        (20.0, 30.0, 16.0)
    };
    let shadows = btn_hover_shadows(tube);
    let visible = alpha > 0.01;
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label_str.clone())
        .when(visible, |d| d.cursor_pointer())
        .flex()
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

/// Display heading with two depth echoes (`#8A8A8A`, `#3D3D3D`) trailing by pointer & scroll velocity.
pub fn echo_heading(
    id: impl Into<ElementId>,
    lines: &[&'static str],
    font_size: f32,
    motion: (f32, f32),
    alpha: f32,
    tint: Option<u32>,
    level: usize,
) -> AnyElement {
    let (mx, vy) = motion;
    let e1_x = font_size * 0.045 - mx * 3.0;
    let e1_y = font_size * 0.045 + vy;
    let e2_x = font_size * 0.09 - mx * 6.0;
    let e2_y = font_size * 0.09 + vy * 2.0;
    let lh = font_size * 0.94;
    let main_hex = tint.unwrap_or(WHITE);
    let text_joined = lines.join(" ");

    let render_lines = |hex: u32, a: f32| {
        div()
            .flex()
            .flex_col()
            .font_family(FONT_SANS)
            .font_weight(FontWeight::EXTRA_BOLD)
            .text_size(px(font_size))
            .line_height(px(lh))
            .text_color(colour_alpha(hex, a))
            .children(lines.iter().map(|l| div().child(l.to_uppercase())))
    };

    div()
        .id(id)
        .relative()
        .role(Role::Heading)
        .aria_level(level)
        .aria_label(text_joined)
        // Far echo (#3D3D3D)
        .child(
            div()
                .absolute()
                .left(px(e2_x))
                .top(px(e2_y))
                .child(render_lines(GRAPHITE, alpha)),
        )
        // Mid echo (#8A8A8A)
        .child(
            div()
                .absolute()
                .left(px(e1_x))
                .top(px(e1_y))
                .child(render_lines(STEEL, alpha)),
        )
        // Front face
        .child(div().relative().child(render_lines(main_hex, alpha)))
        .into_any_element()
}

/// Outlined display text: draws 8-direction white stroke copies behind a black fill
/// (matching `-webkit-text-stroke: 4px #FFF; color: #000; paint-order: stroke fill`).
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
    let stroke_r = (font_size * 0.025).clamp(1.5, 3.0);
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

    let offsets = [
        (-stroke_r, 0.0),
        (stroke_r, 0.0),
        (0.0, -stroke_r),
        (0.0, stroke_r),
        (-stroke_r * 0.7, -stroke_r * 0.7),
        (stroke_r * 0.7, -stroke_r * 0.7),
        (-stroke_r * 0.7, stroke_r * 0.7),
        (stroke_r * 0.7, stroke_r * 0.7),
    ];

    let mut container = div().relative();
    for (dx, dy) in offsets {
        container = container.child(
            div()
                .absolute()
                .left(px(dx))
                .top(px(dy))
                .child(text_div(stroke_hex, alpha)),
        );
    }
    container
        .child(div().relative().child(text_div(BLACK, alpha)))
        .into_any_element()
}

/// 3D isometric stack of the 4 architecture planes (`Your app`, `GPUI`, `Parallax`, `Renderers`).
pub fn viewpoints_stack_canvas(
    hot: usize,
    mx: f32,
    my: f32,
    tube: u32,
    alpha: f32,
    height_px: f32,
) -> AnyElement {
    let labels = ["YOUR APP", "GPUI", "PARALLAX", "RENDERERS"];
    let plane_colors = [WHITE, 0xD4D4D4, STEEL, GRAPHITE];

    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            if alpha <= 0.001 {
                return;
            }
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let ox = f32::from(bounds.origin.x) + w * 0.42;
            let oy = f32::from(bounds.origin.y) + h * 0.50;
            let pw = (w * 0.46).clamp(110.0, 220.0);
            let ph = (h * 0.62).clamp(150.0, 260.0);
            let yaw = (-34.0 + mx * 10.0).to_radians();
            let pitch = (8.0 - my * 6.0).to_radians();
            let d = 1100.0;
            let gap = (w * 0.22).clamp(72.0, 140.0);

            let project = |x: f32, y: f32, z: f32| {
                let cy = yaw.cos();
                let sy = yaw.sin();
                let cp = pitch.cos();
                let sn = pitch.sin();
                let x1 = x * cy + z * sy;
                let z1 = -x * sy + z * cy;
                let y1 = y * cp - z1 * sn;
                let z2 = y * sn + z1 * cp;
                let f = d / (d - z2).max(1.0);
                point(px(ox + x1 * f), px(oy + y1 * f))
            };

            // Paint back-to-front so nearer planes occlude farther ones.
            for i in (0..4).rev() {
                let is_hot = i == hot;
                let z = -(i as f32) * gap + if is_hot { 52.0 } else { 0.0 };
                let hw = pw * 0.5;
                let hh = ph * 0.5;
                let pts = [
                    project(-hw, -hh, z),
                    project(hw, -hh, z),
                    project(hw, hh, z),
                    project(-hw, hh, z),
                ];
                let border_hex = if is_hot { tube } else { plane_colors[i] };
                paint_poly(window, &pts, colour_alpha(BLACK, alpha));
                paint_poly_stroke(window, &pts, 2.0, colour_alpha(border_hex, alpha));

                // Inner depth tick bar along the right edge to echo the vertical label.
                let tick_pts = [
                    project(hw - 14.0, -hh + 14.0, z),
                    project(hw - 10.0, -hh + 14.0, z),
                    project(hw - 10.0, -hh + 14.0 + (labels[i].len() as f32 * 8.0), z),
                    project(hw - 14.0, -hh + 14.0 + (labels[i].len() as f32 * 8.0), z),
                ];
                paint_poly(window, &tick_pts, colour_alpha(border_hex, alpha * 0.85));
            }
        },
    )
    .w_full()
    .h(px(height_px))
    .into_any_element()
}
