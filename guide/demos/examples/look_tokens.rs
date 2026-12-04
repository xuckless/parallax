//! Prints every look's key theme tokens as CSS-ready JSON, for the site's pages to style themselves like the looks:
//! `cargo run -p guide-demos --example look_tokens > tokens.json`. Keyed by each `parallax_presets::LOOKS` name, then
//! `light` and `dark`; colours are `#rrggbb` (or `rgba()` when translucent), sizes `px` strings. The behaviour row is
//! the web's on Linux, as the docs site runs.

use parallax::gpui::{Hsla, Pixels, Rgba};
use parallax::platform::{Target, behaviour::web_behaviour};
use parallax::widgets::{ControlSize, Theme};
use parallax_presets::LOOKS;
use serde_json::{Map, Value, json};

/// The appearances each look prints, by JSON key. To add one: a row.
const APPEARANCES: [(&str, parallax::widgets::Appearance); 2] = [
    ("light", parallax::widgets::Appearance::Light),
    ("dark", parallax::widgets::Appearance::Dark),
];

/// `#rrggbb` when opaque, `rgba(r, g, b, a)` otherwise.
fn css_color(color: Hsla) -> String {
    let Rgba { r, g, b, a } = Rgba::from(color);
    let [r, g, b] = [r, g, b].map(|channel| (channel * 255.).round() as u8);
    match a >= 1. {
        true => format!("#{r:02x}{g:02x}{b:02x}"),
        false => format!("rgba({r}, {g}, {b}, {a:.3})"),
    }
}

fn css_px(size: Pixels) -> String {
    format!("{}px", f32::from(size))
}

/// One theme's tokens.
fn tokens(theme: &Theme) -> Value {
    let c = &theme.colors;
    // (CSS name, colour): the colours the site reads. To add one: a row.
    let colors: Map<String, Value> = [
        ("background", c.background),
        ("foreground", c.foreground),
        ("surface", c.surface),
        ("primary", c.primary),
        ("primary-foreground", c.primary_foreground),
        ("secondary", c.secondary),
        ("accent", c.accent),
        ("muted", c.muted),
        ("border", c.border),
        ("danger", c.danger),
        ("ring", c.ring),
    ]
    .into_iter()
    .map(|(name, color)| (name.to_string(), css_color(color).into()))
    .collect();
    let t = &theme.text;
    let r = &theme.radius;
    json!({
        "colors": colors,
        "radius": { "sm": css_px(r.sm), "md": css_px(r.md), "lg": css_px(r.lg), "full": css_px(r.full) },
        "control-height": css_px(theme.size.control(ControlSize::Medium).height),
        "font-family": t.font_family.as_ref().map(|family| family.to_string()),
        "font-size": {
            "display": css_px(t.display.size),
            "title": css_px(t.title.size),
            "body": css_px(t.body.size),
            "label": css_px(t.label.size),
            "caption": css_px(t.caption.size),
        },
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let behaviour = web_behaviour(Target::Linux)?;
    let looks: Map<String, Value> = LOOKS
        .iter()
        .map(|(name, look)| {
            let appearances: Map<String, Value> = APPEARANCES
                .iter()
                .map(|(key, appearance)| {
                    (
                        key.to_string(),
                        tokens(&look.theme(*appearance, &behaviour)),
                    )
                })
                .collect();
            (name.to_string(), Value::Object(appearances))
        })
        .collect();
    println!("{}", serde_json::to_string_pretty(&looks)?);
    Ok(())
}
