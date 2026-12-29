//! The homepage's theme (site/home/src/parallax/parallax.css), laid over an island's look when its element says
//! `data-theme="site"`: the page's six values of grey and its tube as colour roles, its square corners and its hard
//! echo shadow, set in Geist. The page is dark only, so there is one palette.

use parallax::gpui::{BoxShadow, Hsla, point};
use parallax::prelude::*;
use parallax::widgets::theme_feedback::FeedbackTokens;
use parallax::widgets::theme_tokens::{ColorTokens, MaterialTokens};

/// parallax.css's values, near to far: `#FFF` is near, `#3D3D3D` far, `#141414` the ground's grid lines.
const WHITE: u32 = 0xFFFFFF;
const NEAR: u32 = 0xD4D4D4;
const MID: u32 = 0x8A8A8A;
const FAR: u32 = 0x3D3D3D;
const GRID: u32 = 0x141414;
const BLACK: u32 = 0x000000;
/// `--tube`: the page's one colour (selection, focus, the hot row).
const TUBE: u32 = 0xFF4A1C;

fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn ca(hex: u32, alpha: f32) -> Hsla {
    Hsla { a: alpha, ..c(hex) }
}

/// Role → the page's value. The page's own controls read the same way: a solid button is white with black text
/// (`.px-solid`), a dropdown row lights white with black text (`.px-pop button:hover`), labels are `#8A8A8A`
/// (`.px-label`), echoes are `#8A8A8A` then `#3D3D3D`, focus and selection are the tube. Danger keeps neutral's.
fn colors() -> ColorTokens {
    let mut k = ColorTokens::NEUTRAL_DARK;
    k.background = c(BLACK);
    k.foreground = c(WHITE);
    k.surface = c(BLACK);
    k.surface_foreground = c(WHITE);
    k.primary = c(WHITE);
    k.primary_foreground = c(BLACK);
    k.primary_hover = c(NEAR);
    k.primary_active = c(MID);
    k.secondary = c(FAR);
    k.secondary_foreground = c(WHITE);
    k.secondary_hover = c(MID);
    k.secondary_active = c(MID);
    k.muted = c(GRID);
    k.muted_foreground = c(MID);
    k.accent = c(WHITE);
    k.accent_foreground = c(BLACK);
    k.border = c(FAR);
    k.input = c(MID);
    k.ring = c(TUBE);
    k.overlay = ca(BLACK, 0.6);
    k.selection = ca(TUBE, 0.45);
    k.shadow = c(FAR);
    k
}

/// The page's echo: a hard copy one value darker, offset down and right, never blurred (`.px-pop`'s
/// `6px 6px 0 #3D3D3D`); smaller elevations step back by 2 px.
fn echo(offset: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: c(FAR),
        offset: point(px(offset), px(offset)),
        blur_radius: px(0.),
        spread_radius: px(0.),
        inset: false,
    }]
}

/// `theme` in the homepage's palette, type, corners and shadow. Sizes, motion and every widget's feel stay the
/// look's own.
pub fn site(mut theme: Theme) -> Theme {
    let colors = colors();
    theme.colors = colors;
    theme.text.font_family = Some("Geist".into());
    // The page draws every frame, button and control square (`border-radius: 0`); circles stay circles.
    (theme.radius.sm, theme.radius.md, theme.radius.lg) = (px(0.), px(0.), px(0.));
    (theme.shadow.sm, theme.shadow.md, theme.shadow.lg) = (echo(2.), echo(4.), echo(6.));
    // The echo is no outline: raised surfaces keep the page's frame.
    theme.shadow.outline = false;
    theme.material = MaterialTokens::frosted(&colors);
    theme.feedback = FeedbackTokens::neutral(theme.appearance, &colors);
    // Information is the page's solid white with black ink (`.px-solid`), not the neutral look's blue; success,
    // warning and danger keep their meaning colours.
    (
        theme.feedback.status.info.fill,
        theme.feedback.status.info.foreground,
    ) = (c(WHITE), c(BLACK));
    // No field on the page shows helper text, so none keeps an empty row for it: a form's rows sit evenly.
    theme.parts.elastic_field.metrics.reserve_helper = false;
    theme.parts.elastic_select.metrics.field.reserve_helper = false;
    theme
}
