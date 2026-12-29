// Ported from material-foundation/material-color-utilities typescript/utils/color_utils.ts (`yFromLstar`,
// `lstarFromY`, `labF`, `labInvf`), typescript/contrast/contrast.ts (`Contrast.ratioOfYs`, `lighter`, `darker`) and
// typescript/dynamiccolor/color_spec_2021.ts (the `surface` and `surfaceContainer*` tones at standard contrast)
// @ fac5217. Copyright 2021 - 2025 Google LLC. Apache-2.0, see third_party/material-color-utilities/LICENSE.
//
// Dropped: HCT (a role keeps its HSL hue and saturation while its tone moves; for the neutral palette, chroma 0, the
// two agree), `ContrastCurve` (standard contrast only), the scheme and palette machinery.

//! Surface depth: a card on the page paints the theme's `surface`; inside it, a card, sheet or popover steps a tone
//! further, and the controls, borders and muted text inside resolve their colours against the tier they sit on. The
//! tier is a plain value handed down: a container takes the tier it sits on (`.tier(…)`), paints the next one and
//! passes it to its `.content(|tier, window, cx| …)` closures; a control takes the tier it sits on and reads
//! [`Theme::colors_on`]. See docs/widgets-surface.md.

use gpui::{AnyElement, App, GlassModel, Hsla, IntoElement, Window, hsla};

use crate::{Appearance, Theme, theme_tokens::ColorTokens, theme_tokens::Material};

/// Where something sits: the window's ground, or a surface stepped up from it. Containers step one tier
/// ([`SurfaceTier::up`]); a control drawn inside one takes the container's inner tier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SurfaceTier {
    /// The window's background: every control's look before tiers existed.
    #[default]
    Ground,
    /// A surface on the ground: a card, a sheet, a popover on the page, in the theme's own `surface` colours.
    Raised1,
    /// A surface on a raised one: a card in a card, a sheet over a card (Material's surfaceContainerLow step).
    Raised2,
    /// One step more (surfaceContainer).
    Raised3,
    /// The highest step; going up from here stays here (surfaceContainerHigh).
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
/// High. Light containers darken from the surface, dark ones lighten. A row per appearance.
const MATERIAL3_LIGHT: [f32; 4] = [98., 96., 94., 92.];
const MATERIAL3_DARK: [f32; 4] = [6., 10., 12., 17.];

/// How far each tier steps from the theme's own colours, and what muted text keeps against it. Part of the theme
/// (`theme.surfaces`); a look changes the tones (all zero: every surface in the theme's `surface`).
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct SurfaceTokens {
    /// Tone (CIELAB L*, 0–100) added to the theme's colours per tier, in [`SurfaceTier::ALL`] order. Ground and
    /// Raised1 are 0: the page and a container on it are the theme as approved; stepping starts at Raised2.
    pub tones: [f32; 5],
    /// The contrast ratio muted text keeps against its tier's surface: WCAG 2 1.4.3's 4.5:1 for body text.
    pub muted_contrast: f32,
}

impl SurfaceTokens {
    /// Material 3's steps for `appearance`: Ground and Raised1 0, then each container tone less the surface tone
    /// (light −2, −4, −6; dark +4, +6, +11).
    pub fn material3(appearance: Appearance) -> Self {
        let row = match appearance {
            Appearance::Light => MATERIAL3_LIGHT,
            Appearance::Dark => MATERIAL3_DARK,
        };
        let step = |i: usize| row[i] - row[0];
        Self {
            tones: [0., 0., step(1), step(2), step(3)],
            muted_contrast: 4.5,
        }
    }
}

/// Every tier's colour roles, worked out once from a theme's `colors` and `surfaces` ([`Theme::resolve`]): every
/// text and tiered control reads them each render, and a stepped tier costs a tone search and a contrast solve.
/// `from` is what they were worked out from, so a theme changed in place after is never read stale.
#[derive(Clone, Debug)]
pub(crate) struct ResolvedTiers {
    from: (ColorTokens, SurfaceTokens),
    tiers: [ColorTokens; 5],
}

impl ResolvedTiers {
    /// The tiers of `colors` stepped by `surfaces`.
    pub(crate) fn of(colors: ColorTokens, surfaces: SurfaceTokens) -> Self {
        Self {
            from: (colors, surfaces),
            tiers: SurfaceTier::ALL.map(|tier| solve_tier(colors, surfaces, tier)),
        }
    }
}

/// `colors` for something on `tier`, stepped by `surfaces` ([`Theme::colors_on`] says how).
fn solve_tier(colors: ColorTokens, surfaces: SurfaceTokens, tier: SurfaceTier) -> ColorTokens {
    let c = colors;
    let delta = surfaces.tones[tier.index()];
    if delta == 0. {
        return c;
    }
    let step = |role: Hsla| with_tone(role, tone(role) + delta);
    let surface = step(c.surface);
    // Muted text moves with its surface, then keeps the ratio (Material's DynamicColor contrast solve).
    let muted = step(c.muted_foreground);
    let muted_foreground = match contrast(muted, surface) >= surfaces.muted_contrast {
        true => muted,
        false => {
            let (under, ratio) = (tone(surface), surfaces.muted_contrast);
            let solved = match tone(muted) > under {
                true => lighter(under, ratio),
                false => darker(under, ratio),
            };
            solved.map_or(c.foreground, |t| with_tone(muted, t))
        }
    };
    // The roles measured from what they sit on. Add a role here when it is drawn relative to its surface.
    ColorTokens {
        background: step(c.background),
        surface,
        secondary: step(c.secondary),
        secondary_hover: step(c.secondary_hover),
        secondary_active: step(c.secondary_active),
        muted: step(c.muted),
        muted_foreground,
        disabled_foreground: step(c.disabled_foreground),
        accent: step(c.accent),
        border: step(c.border),
        input: step(c.input),
        slider_track: step(c.slider_track),
        thumb: step(c.thumb),
        ..c
    }
}

impl Theme {
    /// The colour roles for something sitting on `tier`. Where the tier's tone step is 0 (Ground and Raised1 by
    /// default) that is `self.colors` unchanged; above it every role measured from what it sits on (background,
    /// surface, secondary, muted, accent, border, input) moves by the step, so a control keeps the same step from
    /// its surface, and muted text is pushed to `surfaces.muted_contrast` against the stepped surface. Accents and
    /// text on fills stay. A lookup in the tiers [`Theme::resolve`] worked out; worked out on the spot if `colors`
    /// or `surfaces` changed since.
    pub fn colors_on(&self, tier: SurfaceTier) -> ColorTokens {
        let r = &self.resolved;
        match r.from == (self.colors, self.surfaces) {
            true => r.tiers[tier.index()],
            false => solve_tier(self.colors, self.surfaces, tier),
        }
    }

    /// Works out every tier's colours ([`Theme::colors_on`]) from `colors` and `surfaces`. The presets,
    /// [`Theme::set`] and [`Theme::set_for_window`] call it; call it yourself after changing `colors` or `surfaces`
    /// on an installed theme in place (`cx.global_mut::<Theme>()`), or every `colors_on` works them out per call.
    pub fn resolve(&mut self) {
        self.resolved = ResolvedTiers::of(self.colors, self.surfaces);
    }

    /// The colour a control on `tier` actually sits on: the background on Ground, the tier's surface above it.
    pub fn ground(&self, tier: SurfaceTier) -> Hsla {
        match tier {
            SurfaceTier::Ground => self.colors.background,
            SurfaceTier::Raised1
            | SurfaceTier::Raised2
            | SurfaceTier::Raised3
            | SurfaceTier::Raised4 => self.colors_on(tier).surface,
        }
    }

    /// The material a container sitting on `tier` paints: `material` itself where the inner tier does not step (a
    /// container on the page), else with its colour (a solid's, a backdrop's tint and fallback) replaced by the inner
    /// tier's surface. Glass keeps its optics and its tint's strength.
    pub fn material_on(&self, material: Material, tier: SurfaceTier) -> Material {
        let inner = tier.up();
        if self.surfaces.tones[inner.index()] == 0. {
            return material;
        }
        let ground = self.colors_on(inner).surface;
        match material {
            Material::Solid(tint) => Material::Solid(Hsla {
                a: tint.a,
                ..ground
            }),
            Material::Backdrop(mut m) => {
                let wash = match m.model {
                    GlassModel::Bezel => ground,
                    _ => Material::wash(ground),
                };
                m.tint = Hsla {
                    a: m.tint.a,
                    ..wash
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

/// A container's content built when the container renders, given the tier it hands down.
pub(crate) type OnTier = Box<dyn FnOnce(SurfaceTier, &mut Window, &mut App) -> AnyElement>;

/// One child of a container: built by the app already, or built at render with the container's inner tier.
pub(crate) enum Child {
    Built(AnyElement),
    OnTier(OnTier),
}

impl Child {
    /// A `.content(…)` closure as a child.
    pub(crate) fn on_tier<E: IntoElement>(
        f: impl FnOnce(SurfaceTier, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        Child::OnTier(Box::new(move |tier, window, cx| {
            f(tier, window, cx).into_any_element()
        }))
    }

    /// The element, building a closure's on `tier`.
    pub(crate) fn build(self, tier: SurfaceTier, window: &mut Window, cx: &mut App) -> AnyElement {
        match self {
            Child::Built(element) => element,
            Child::OnTier(f) => f(tier, window, cx),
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

/// The higher-contrast of two colours on `against` (the first on a tie).
pub fn best_on(a: Hsla, b: Hsla, against: Hsla) -> Hsla {
    if contrast(a, against) >= contrast(b, against) {
        a
    } else {
        b
    }
}

/// Ink on a fill: the higher-contrast of the roles' background and foreground on `on` (WCAG 1.4.3), for text and
/// icons drawn on a coloured fill.
pub fn ink_on(c: &ColorTokens, on: Hsla) -> Hsla {
    best_on(c.background, c.foreground, on)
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
