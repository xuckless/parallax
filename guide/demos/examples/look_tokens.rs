//! Prints every look's key theme tokens as CSS-ready JSON, for the site's pages to style themselves like the looks:
//! `cargo run -p guide-demos --example look_tokens > tokens.json`. Keyed by each `parallax_presets::LOOKS` name, then
//! the islands' appearance names (`guide_demos::host::APPEARANCES`); colours are `#rrggbb` (or `rgba()` when
//! translucent), sizes `px` strings. The behaviour row is the web's on Linux, as the docs site runs.

use guide_demos::host::APPEARANCES;
use parallax::gpui::{Pixels, Rgba};
use parallax::platform::{Target, behaviour::web_behaviour};
use parallax::widgets::ControlSize;
use parallax_presets::LOOKS;
use serde_json::{Map, Value, json};

fn css_px(size: Pixels) -> String {
    format!("{}px", f32::from(size))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let behaviour = web_behaviour(Target::Linux)?;
    let mut looks = Map::new();
    for (name, look) in LOOKS {
        let mut appearances = Map::new();
        for (key, appearance) in APPEARANCES {
            let theme = look.theme(appearance, &behaviour);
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
            .map(|(name, color)| {
                // `#rrggbb` when opaque, `rgba(r, g, b, a)` otherwise.
                let Rgba { r, g, b, a } = Rgba::from(color);
                let [r, g, b] = [r, g, b].map(|channel| (channel * 255.).round() as u8);
                let css = match a >= 1. {
                    true => format!("#{r:02x}{g:02x}{b:02x}"),
                    false => format!("rgba({r}, {g}, {b}, {a:.3})"),
                };
                (name.to_string(), css.into())
            })
            .collect();
            let (t, r) = (&theme.text, &theme.radius);
            let tokens = json!({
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
            });
            appearances.insert(key.to_string(), tokens);
        }
        looks.insert(name.to_string(), Value::Object(appearances));
    }
    println!("{}", serde_json::to_string_pretty(&looks)?);
    Ok(())
}
