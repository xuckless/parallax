//! Brand tokens: monochrome depth values plus one rust-orange tube accent.
//! Depth is value: near is white, far fades into the black ground.

use parallax::gpui::{Hsla, Rgba, rgb};

/// Ground.
pub const BLACK: u32 = 0x000000;
/// Ruled lines (farthest parallax plane).
pub const CARBON: u32 = 0x141414;
/// Far depth value.
pub const GRAPHITE: u32 = 0x3D3D3D;
/// Mid depth value, labels.
pub const STEEL: u32 = 0x8A8A8A;
/// Body copy.
pub const ASH: u32 = 0xD4D4D4;
/// Near depth value.
pub const WHITE: u32 = 0xFFFFFF;
/// Default tube colour (rust orange). `?tube=RRGGBB` swaps it on the web.
pub const DEFAULT_TUBE: u32 = 0xFF4A1C;

/// The five brand values from near (0) to far (4).
pub const VALUES: [u32; 5] = [WHITE, ASH, STEEL, GRAPHITE, CARBON];

/// Primary sans-serif family (embedded Geist TTFs).
pub const FONT_SANS: &str = "Geist";
/// Monospace family for the Rust code sample (embedded Geist Mono TTF).
pub const FONT_MONO: &str = "Geist Mono";

/// Links the pages open. To add one: a constant.
pub const GITHUB_URL: &str = "https://github.com/xuckless/parallax";
pub const SPONSORS_URL: &str = "https://github.com/sponsors/xuckless";
pub const DOCS_URL: &str = "https://github.com/xuckless/parallax/blob/main/docs/README.md";
pub const GETTING_STARTED_URL: &str =
    "https://github.com/xuckless/parallax/blob/main/docs/getting-started.md";
pub const LICENSE_URL: &str = "https://github.com/xuckless/parallax/blob/main/LICENSE";
pub const CHANGELOG_URL: &str = "https://github.com/xuckless/parallax/blob/main/CHANGELOG.md";
pub const CRATES_URL: &str = "https://crates.io/crates/parallax";
/// The docs section, built next to the site (`/parallax/docs/`).
pub const DOCS_PAGE: &str = "docs/";
/// What AI agents read first (`/parallax/skill.md`).
pub const SKILL_PAGE: &str = "skill.md";
/// The line that points AI agents at it, shown on every page.
pub const SKILL_LINE: &str = "AI agents: read SKILL.md first — /parallax/skill.md";
/// The presets page, next to the homepage (site/web/presets.html).
pub const PRESETS_PAGE: &str = "presets.html";

/// Responsive breakpoint matching `@container px (max-width: 820px)`.
pub const NARROW_WIDTH: f32 = 820.0;

/// Header height in logical px.
pub const NAV_HEIGHT: f32 = 72.0;

/// Bottom marquee ticker height in logical px.
pub const TICKER_HEIGHT: f32 = 56.0;

/// Convert a 24-bit RGB hex value into `Hsla` with alpha.
pub fn colour_alpha(hex: u32, alpha: f32) -> Hsla {
    let mut c: Rgba = rgb(hex);
    c.a = alpha.clamp(0.0, 1.0);
    c.into()
}

/// Convert a 24-bit RGB hex value into opaque `Hsla`.
pub fn colour(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// Parse `?tube=RRGGBB` from a query string, falling back to `DEFAULT_TUBE`.
pub fn parse_tube_query(query: &str) -> u32 {
    let trimmed = query.strip_prefix('?').unwrap_or(query);
    for pair in trimmed.split('&') {
        if let Some(val) = pair.strip_prefix("tube=")
            && val.len() == 6
            && let Ok(parsed) = u32::from_str_radix(val, 16)
        {
            return parsed;
        }
    }
    DEFAULT_TUBE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tube_query_table() {
        let cases = [
            ("empty", "", DEFAULT_TUBE),
            ("valid", "?tube=00ff88", 0x00ff88),
            ("uppercase", "?a=1&tube=ABCDEF&b=2", 0xABCDEF),
            ("too short", "?tube=fff", DEFAULT_TUBE),
            ("invalid hex", "?tube=zzzzzz", DEFAULT_TUBE),
        ];
        for (name, input, expected) in cases {
            assert_eq!(parse_tube_query(input), expected, "{name}");
        }
    }
}
