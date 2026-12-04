//! The Materials screen (docs/examples-widgets.md, docs/material-shaders.md): two material shaders of the app's own
//! on widget parts. A ripple on a button's surface that spreads from its centre when pressed, and a gradient that
//! reads the backdrop on a slider's track, over coloured stripes. Every node named by a stable id for
//! a11y/expected.json.

use web_time::{Duration, Instant};

use parallax::gpui::{
    AnyElement, Context, CustomMaterial, Entity, FocusHandle, Hsla, ShaderId, Window, div,
    prelude::*, px, rgb,
};
use parallax::widgets::{ActiveTheme, Button, ButtonPart, Slider, SliderPart, SliderState};

use crate::{Demo, screens::column};

/// Rings spreading from params[0].xy (a fraction of the size) over params[1], params[2].x seconds after the press.
const RIPPLE: &str = "// material prelude 1
fn material(i: MaterialInput) -> vec4<f32> {
    let base = i.params[1];
    let age = i.params[2].x;
    let d = distance(i.local, i.params[0].xy * i.size);
    let front = age * 240.0;
    let ring = exp(-abs(d - front) / 8.0) * clamp(1.0 - age / 0.8, 0.0, 1.0);
    return vec4<f32>(mix(base.rgb, vec3<f32>(1.0), ring * 0.6), base.a);
}
";

/// A vertical gradient (params[0] at the top, params[1] at the bottom) over what is behind, blurred by params[2].x.
const GRADIENT: &str = "// material prelude 1
fn material(i: MaterialInput) -> vec4<f32> {
    let t = clamp(i.local.y / i.size.y, 0.0, 1.0);
    let tint = mix(i.params[0], i.params[1], t);
    let behind = backdrop(i.local, i.params[2].x);
    return vec4<f32>(mix(behind, tint.rgb, tint.a), 1.0);
}
";

/// How long the ripple runs after a press.
const RIPPLE_TIME: Duration = Duration::from_millis(800);
/// How far the gradient blurs what is behind the track, logical pixels: also its reach.
const GRADIENT_BLUR: f32 = 6.;

/// The stripes behind the slider, so the gradient has something to read. Add one with a row.
const STRIPES: [u32; 4] = [0xef4444, 0x22c55e, 0x3366cc, 0xeab308];

/// The Materials screen's state: the two shaders (none where registration failed: the parts then draw as the theme
/// does), when the ripple button was last pressed, and the slider.
pub struct Materials {
    ripple: Option<ShaderId>,
    gradient: Option<ShaderId>,
    pressed: Option<Instant>,
    level: Entity<SliderState>,
    pub(crate) first: FocusHandle,
}

impl Materials {
    pub fn new(cx: &mut Context<Demo>) -> Self {
        let mut register = |name, source| {
            cx.register_material_shader(source)
                .inspect_err(|error| log::error!("widgets: the {name} material: {error}"))
                .ok()
        };
        let ripple = register("ripple", RIPPLE);
        let gradient = register("gradient", GRADIENT);
        let level = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(10.)
                .step(1.)
                .default_value(6.)
        });
        Self {
            ripple,
            gradient,
            pressed: None,
            level,
            first: cx.focus_handle(),
        }
    }
}

fn row(color: Hsla) -> [f32; 4] {
    let rgba = parallax::gpui::Rgba::from(color);
    [rgba.r, rgba.g, rgba.b, rgba.a]
}

/// "Ripple": a primary button whose surface is the ripple material; "Level": a slider whose track is the gradient.
pub fn materials(demo: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let s = &demo.screens.materials;
    let accent = cx.theme().colors.accent;
    // Frames only while the ripple spreads.
    let age = s
        .pressed
        .map(|pressed| pressed.elapsed())
        .filter(|age| *age < RIPPLE_TIME);
    if age.is_some() {
        window.request_animation_frame();
    }
    let ripple = s.ripple.map(|shader| {
        CustomMaterial::new(shader, accent)
            .param(0, [0.5, 0.5, 0., 0.])
            .param(1, row(accent))
            .param(2, [age.map_or(1., |age| age.as_secs_f32()), 0., 0., 0.])
    });
    let gradient = s.gradient.map(|shader| {
        CustomMaterial::new(shader, accent)
            .param(0, [1., 1., 1., 0.2])
            .param(1, row(accent.opacity(0.6)))
            .param(2, [GRADIENT_BLUR, 0., 0., 0.])
            .reach(GRADIENT_BLUR)
    });

    let button = Button::new("material-ripple")
        .accessibility_id("material-ripple")
        .accessibility_label("Ripple")
        .track_focus(&s.first)
        .child("Ripple")
        .on_click(cx.listener(|demo, _, _, cx| {
            demo.screens.materials.pressed = Some(Instant::now());
            cx.notify();
        }));
    let button = match ripple {
        Some(ripple) => button.part(ButtonPart::Surface, |style| style.backdrop(ripple)),
        None => button,
    };

    let slider = Slider::new(&s.level)
        .accessibility_id("material-level")
        .accessibility_label("Level")
        .value_text(|level| format!("{level} of 10").into());
    let slider = match gradient {
        Some(gradient) => slider.part(SliderPart::Track, |style| style.backdrop(gradient)),
        None => slider,
    };
    let stripes = STRIPES.iter().fold(
        div().absolute().inset_0().flex().flex_row(),
        |stripes, color| stripes.child(div().flex_1().h_full().bg(rgb(*color))),
    );

    column("screen-materials", "Materials", cx)
        .child(button)
        .child(div().relative().p(px(12.)).child(stripes).child(slider))
        .into_any_element()
}
