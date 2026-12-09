// Ported from material-foundation/material-color-utilities typescript/utils/color_utils.ts (`yFromLstar`,
// `lstarFromY`, `labF`, `labInvf`), typescript/contrast/contrast.ts (`Contrast.ratioOfYs`, `lighter`, `darker`) and
// typescript/dynamiccolor/color_spec_2021.ts (the `surface` and `surfaceContainer*` tones at standard contrast)
// @ fac5217. Copyright 2021 - 2025 Google LLC. Apache-2.0, see third_party/material-color-utilities/LICENSE.
//
// Dropped: HCT (a role keeps its HSL hue and saturation while its tone moves; for the neutral palette, chroma 0, the
// two agree), `ContrastCurve` (standard contrast only), the scheme and palette machinery.

//! Surface depth: inside a card, sheet, popover or sidebar the ground steps up a tier, and controls, borders and
//! muted text inside resolve their colours against that tier. The tier is a plain value the app hands down: a
//! container takes the tier it sits on (`.tier(…)`) and paints the next one; a control takes the tier it sits on and
//! reads [`Theme::colors_on`]. See docs/widgets-surface.md.

use gpui::{Hsla, hsla};

use crate::{Appearance, Theme, theme_tokens::ColorTokens, theme_tokens::Material};

/// Where something sits: the window's ground, or a surface stepped up from it. Containers step one tier
/// ([`SurfaceTier::up`]); a control drawn inside one takes the container's inner tier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SurfaceTier {
    /// The window's background: every control's look before tiers existed.
    #[default]
    Ground,
    /// A surface on the ground: a card, a sheet, a popover, a sidebar (Material's surfaceContainerLow).
    Raised1,
    /// A surface on a raised one: a card in a card (surfaceContainer).
    Raised2,
    /// surfaceContainerHigh.
    Raised3,
    /// The highest step; going up from here stays here (surfaceContainerHighest).
    Raised4,
}

impl SurfaceTier {
    /// Every tier, lowest first: the order of [`SurfaceTokens::tones`].
    pub const ALL: [SurfaceTier; 5] = [
        SurfaceTier::Ground,
        SurfaceTier::Raised1,
        SurfaceTier::Raised2,
        SurfaceTier::Raised3,
        SurfaceTier::Raised4,
    ];

    /// The tier a container drawn on `self` paints and hands to its children.
    pub fn up(self) -> SurfaceTier {
        match self {
            SurfaceTier::Ground => SurfaceTier::Raised1,
            SurfaceTier::Raised1 => SurfaceTier::Raised2,
            SurfaceTier::Raised2 => SurfaceTier::Raised3,
            SurfaceTier::Raised3 | SurfaceTier::Raised4 => SurfaceTier::Raised4,
        }
    }

    fn index(self) -> usize {
        match self {
            SurfaceTier::Ground => 0,
            SurfaceTier::Raised1 => 1,
            SurfaceTier::Raised2 => 2,
            SurfaceTier::Raised3 => 3,
            SurfaceTier::Raised4 => 4,
        }
    }
}

/// Material 3's surface tones (color_spec_2021.ts, standard contrast): surface, then surfaceContainerLow, Container,
/// High, Highest. Light containers darken from the surface, dark ones lighten. A row per appearance.
const MATERIAL3_LIGHT: [f32; 5] = [98., 96., 94., 92., 90.];
const MATERIAL3_DARK: [f32; 5] = [6., 10., 12., 17., 22.];

/// How far each tier's ground sits from the window's background, and what muted text keeps against it. Part of the
/// theme (`theme.surfaces`); a look changes the tones (all zero: flat surfaces, one ground).
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct SurfaceTokens {
    /// Tone (CIELAB L*, 0–100) added to the background per tier, in [`SurfaceTier::ALL`] order; Ground is 0.
    pub tones: [f32; 5],
    /// The contrast ratio muted text keeps against its tier's ground: WCAG 2 1.4.3's 4.5:1 for body text.
    pub muted_contrast: f32,
}

impl SurfaceTokens {
    /// Material 3's steps for `appearance`: each container tone less the surface tone (light 0, −2, −4, −6, −8;
    /// dark 0, +4, +6, +11, +16).
    pub fn material3(appearance: Appearance) -> Self {
        let row = match appearance {
            Appearance::Light => MATERIAL3_LIGHT,
            Appearance::Dark => MATERIAL3_DARK,
        };
        Self {
            tones: row.map(|tone| tone - row[0]),
            muted_contrast: 4.5,
        }
    }
}

impl Theme {
    /// The colour roles for something sitting on `tier`: Ground is `self.colors` unchanged; above it every role
    /// measured from the ground (background, surface, secondary, muted, accent, border, input) moves by the tier's
    /// tone step, so a control keeps the same step from what it sits on, and muted text is pushed to
    /// `surfaces.muted_contrast` against the new ground. Accents and text on fills stay.
    pub fn colors_on(&self, tier: SurfaceTier) -> ColorTokens {
        let c = self.colors;
        let delta = self.surfaces.tones[tier.index()] - self.surfaces.tones[0];
        if tier == SurfaceTier::Ground || delta == 0. {
            return c;
        }
        let step = |role: Hsla| with_tone(role, tone(role) + delta);
        let background = step(c.background);
        // Muted text moves with its ground, then keeps the ratio (Material's DynamicColor contrast solve).
        let muted = step(c.muted_foreground);
        let muted_foreground = match contrast(muted, background) >= self.surfaces.muted_contrast {
            true => muted,
            false => {
                let (ground, ratio) = (tone(background), self.surfaces.muted_contrast);
                let solved = match tone(muted) > ground {
                    true => lighter(ground, ratio),
                    false => darker(ground, ratio),
                };
                solved.map_or(c.foreground, |t| with_tone(muted, t))
            }
        };
        // The roles measured from the ground. Add a role here when it is drawn relative to what it sits on.
        ColorTokens {
            background,
            surface: step(c.surface),
            secondary: step(c.secondary),
            secondary_hover: step(c.secondary_hover),
            secondary_active: step(c.secondary_active),
            muted: step(c.muted),
            muted_foreground,
            accent: step(c.accent),
            border: step(c.border),
            input: step(c.input),
            ..c
        }
    }

    /// The material a container sitting on `tier` paints: `material` with its colour (a solid's, a backdrop's tint
    /// and fallback) replaced by the inner tier's ground. Glass keeps its optics and its tint's strength.
    pub fn material_on(&self, material: Material, tier: SurfaceTier) -> Material {
        let ground = self.colors_on(tier.up()).background;
        match material {
            Material::Solid(tint) => Material::Solid(Hsla {
                a: tint.a,
                ..ground
            }),
            Material::Backdrop(mut m) => {
                m.tint = Hsla {
                    a: m.tint.a,
                    ..ground
                };
                m.fallback = Hsla {
                    a: m.fallback.a,
                    ..ground
                };
                Material::Backdrop(m)
            }
        }
    }
}

/// WCAG 2 relative luminance (0–1) of a colour's sRGB.
fn luminance(c: Hsla) -> f32 {
    let c = c.to_rgb();
    let lin = |v: f32| {
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

/// WCAG 2 contrast ratio of two colours (1–21).
pub fn contrast(a: Hsla, b: Hsla) -> f32 {
    ratio_of_ys(100. * luminance(a), 100. * luminance(b))
}

/// A colour's tone: CIELAB L* (0–100) of its luminance.
pub fn tone(c: Hsla) -> f32 {
    lstar_from_y(100. * luminance(c))
}

/// `c` at `tone`, its hue, saturation and alpha kept: HSL lightness found by bisection (luminance rises with it).
pub fn with_tone(c: Hsla, tone: f32) -> Hsla {
    let target = y_from_lstar(tone.clamp(0., 100.)) / 100.;
    let (mut lo, mut hi) = (0_f32, 1_f32);
    // 24 halvings: below one 8-bit step.
    for _ in 0..24 {
        let mid = (lo + hi) / 2.;
        match luminance(hsla(c.h, c.s, mid, 1.)) < target {
            true => lo = mid,
            false => hi = mid,
        }
    }
    hsla(c.h, c.s, (lo + hi) / 2., c.a)
}

// material-color-utilities color_utils.ts.
fn y_from_lstar(lstar: f32) -> f32 {
    100. * lab_invf((lstar + 16.) / 116.)
}

fn lstar_from_y(y: f32) -> f32 {
    lab_f(y / 100.) * 116. - 16.
}

const E: f32 = 216. / 24389.;
const KAPPA: f32 = 24389. / 27.;

fn lab_f(t: f32) -> f32 {
    if t > E {
        t.powf(1. / 3.)
    } else {
        (KAPPA * t + 16.) / 116.
    }
}

fn lab_invf(ft: f32) -> f32 {
    let ft3 = ft * ft * ft;
    if ft3 > E {
        ft3
    } else {
        (116. * ft - 16.) / KAPPA
    }
}

// material-color-utilities contrast.ts; `-1` for "cannot" becomes None.
fn ratio_of_ys(y1: f32, y2: f32) -> f32 {
    let (lighter, darker) = (y1.max(y2), y1.min(y2));
    (lighter + 5.) / (darker + 5.)
}

/// A tone ≥ `tone` with `ratio` against it.
fn lighter(tone: f32, ratio: f32) -> Option<f32> {
    let dark_y = y_from_lstar(tone);
    let light_y = ratio * (dark_y + 5.) - 5.;
    let real = ratio_of_ys(light_y, dark_y);
    if real < ratio && (real - ratio).abs() > 0.04 {
        return None;
    }
    // "Ensure gamut mapping … will still result the correct ratio by darkening slightly."
    let value = lstar_from_y(light_y) + 0.4;
    (0. ..=100.).contains(&value).then_some(value)
}

/// A tone ≤ `tone` with `ratio` against it.
fn darker(tone: f32, ratio: f32) -> Option<f32> {
    let light_y = y_from_lstar(tone);
    let dark_y = (light_y + 5.) / ratio - 5.;
    let real = ratio_of_ys(light_y, dark_y);
    if real < ratio && (real - ratio).abs() > 0.04 {
        return None;
    }
    let value = lstar_from_y(dark_y) - 0.4;
    (0. ..=100.).contains(&value).then_some(value)
}
