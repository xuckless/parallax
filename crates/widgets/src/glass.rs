// Ported from the owner's glass shader (private) @ 8bba8d9: widgets.ts (`inputs`: `glass.merge = 9`, the marker lens)
// and more.ts (the control centre's slider stretch: `p.h = TALL + pull * 0.28`, `p.w = C - pull * 0.05`,
// `p.y = oy + TALL / 2 - s.over * 0.14`). The owner's own code, Apache-2.0, see third_party/owner-glass/PORTED.md.
//
// Dropped: the DOM (`place`, `adapt`), the pane list (a `GlassGroup` is an element), `spring` (parallax-motion's).

//! Glass behaviours of the widgets: what a look sets on its glass surfaces beyond a material, as data
//! ([`GlassTokens`]), and the pure rules the widgets apply — [`GlassGroup`] (G15's merge), a morph out of its trigger
//! (G15), a sheet's material by detent (G16), the scroll edge's blur mask (G17), the indicator's stretch by
//! velocity (G18) and an unanchored surface's arrival (G19). Glow (G13) is glow.rs. See docs/widgets-glass.md.

use gpui::{
    App, BackdropMaterial, Bounds, BoxShadow, Div, GlassModel, IntoElement, MaterialTier,
    ParentElement, Pixels, RenderOnce, Styled, Window, div, point, px,
};
use parallax_motion::{Arrive, Lerp, settle};

use crate::glass_motion::GlassMotion;
use crate::{ActiveTheme as _, Material};

/// What a look sets on its glass (`MaterialTokens::glass`). Every default keeps today's drawing: a look turns a
/// behaviour on by a row here.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct GlassTokens {
    /// How close glass parts come before they flow together in a [`GlassGroup`] (the source's `glass.merge`, 9 in
    /// its inputs stage).
    pub merge: Pixels,
    /// Pressable glass parts light from within at the press point (G13).
    pub glow: bool,
    /// Popovers and menus grow out of their trigger as they open (G15). Off: they fade in where they are.
    pub morph: bool,
    /// The sheet's material at its largest detent, when it differs from `MaterialTokens::sheet` (G16: glass at the
    /// partial detents, opaque at full). `None`: one material at every detent.
    pub sheet_full: Option<Material>,
    /// How far a bar's blur fades toward its inner edge while content scrolls under it, 0 (not at all) to 1 (to
    /// the sharp backdrop) (G17).
    pub edge_fade: f32,
    /// How much a sliding indicator stretches along its motion, 0 (not at all) to 1 (as the source's sliders) (G18).
    pub stretch: f32,
    /// The springs glass moves on, bounce included. `None`: glass moves as everything else does.
    pub motion: Option<GlassMotion>,
    /// The lens over a segmented control's selection, and what a held slider thumb or switch knob turns into. `None`:
    /// they stay `MaterialTokens::control`.
    pub lens: Option<Material>,
}

impl GlassTokens {
    /// The neutral preset: the source's merge, glow on glass, nothing else.
    pub const NEUTRAL: GlassTokens = GlassTokens {
        merge: px(9.),
        glow: true,
        morph: false,
        sheet_full: None,
        edge_fade: 0.,
        stretch: 0.,
        motion: None,
        lens: None,
    };
}

/// A container whose glass children melt into one piece of glass where they come close: a toolbar's buttons, a
/// segmented control's thumb and track, a tab cluster. The merge radius is the theme's
/// (`theme.material.glass.merge`) unless [`GlassGroup::merge`] sets one. At most 16 members merge. Members' own
/// shadows land above the glass, so give shadows to the group. Two groups that may lie exactly over each other stay two when
/// each is inside an element with an id of its own.
#[derive(IntoElement)]
pub struct GlassGroup {
    base: Div,
    merge: Option<Pixels>,
}

impl GlassGroup {
    /// An empty group with the theme's merge radius.
    pub fn new() -> Self {
        Self {
            base: div(),
            merge: None,
        }
    }

    /// How close members come before they flow together, instead of the theme's.
    pub fn merge(mut self, merge: Pixels) -> Self {
        self.merge = Some(merge);
        self
    }
}

impl Default for GlassGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for GlassGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.base.extend(elements);
    }
}

impl Styled for GlassGroup {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for GlassGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let merge = self.merge.unwrap_or(cx.theme().material.glass.merge);
        self.base.backdrop_group(merge)
    }
}

/// `a` to `b` at `t`: glass lerps field by field (parallax-motion's table), a solid in colour, glass and solid
/// jump at the middle.
pub(crate) fn lerp_material(a: Material, b: Material, t: f32) -> Material {
    match (a, b) {
        (Material::Backdrop(a), Material::Backdrop(b)) => Material::Backdrop(Lerp::lerp(a, b, t)),
        (Material::Solid(a), Material::Solid(b)) => Material::Solid(Lerp::lerp(a, b, t)),
        (a, _) if t <= 0. => a,
        (_, b) if t >= 1. => b,
        // A solid is a pane of the other's glass nothing shows through, so one turns into the other without a cut.
        (Material::Backdrop(glass), Material::Solid(colour)) => {
            Material::Backdrop(Lerp::lerp(glass, opaque(glass, colour), t))
        }
        (Material::Solid(colour), Material::Backdrop(glass)) => {
            Material::Backdrop(Lerp::lerp(opaque(glass, colour), glass, t))
        }
    }
}

/// Whether `material` has a refracting edge, which is its border.
pub(crate) fn refracts(material: Material) -> bool {
    matches!(material, Material::Backdrop(glass) if glass.model == GlassModel::Liquid && glass.refract > 0.)
}

/// `glass` with a label on it: a clear pane is [`BackdropMaterial::busy`], so words behind it do not run into the
/// label. Frosted glass needs nothing.
pub(crate) fn labelled(glass: BackdropMaterial) -> BackdropMaterial {
    match refracts(Material::Backdrop(glass)) && glass.frost == 0. {
        true => glass.busy(),
        false => glass,
    }
}

/// The shadow of a thumb `held` of the way into a lens: `shadows` without the ring, where the lens has its own edge,
/// coming up with it.
pub(crate) fn held_shadows(shadows: &[BoxShadow], held: f32) -> Vec<BoxShadow> {
    let soft = shadows.iter().filter(|shadow| shadow.blur_radius > px(0.));
    soft.map(|shadow| BoxShadow {
        color: shadow.color.opacity(held),
        ..shadow.clone()
    })
    .collect()
}

/// `glass` as a pane of plain `colour`.
fn opaque(glass: BackdropMaterial, colour: gpui::Hsla) -> BackdropMaterial {
    glass.refract(0.).milk(1.).tint(colour).fallback(colour)
}

/// A thumb of `rest` as it turns into `lens`: `held` 0 is `rest` itself, just above it an opaque pane of the same
/// colour, 1 the lens.
pub(crate) fn held_material(rest: Material, lens: Material, held: f32) -> Material {
    match (rest, lens) {
        (Material::Solid(colour), Material::Backdrop(glass)) if held > 0. => {
            Material::Backdrop(Lerp::lerp(opaque(glass, colour), glass, held.min(1.)))
        }
        _ => rest,
    }
}

/// `lens` over what is selected, `lift` of the way up: 0 nothing at all, 1 the lens.
pub(crate) fn lifted(lens: Material, lift: f32) -> Material {
    match lens {
        Material::Backdrop(glass) => Material::Backdrop(
            glass
                .refract(glass.refract * lift)
                .opacity(glass.opacity * lift),
        ),
        Material::Solid(colour) => Material::Solid(colour.opacity(lift)),
    }
}

/// G16: the sheet's material at `height`, with one material row per detent in `rows` (ascending, as `detents`):
/// between two detents it lerps from the lower's row to the upper's as the sheet is dragged, beyond them it holds.
pub(crate) fn detent_material(rows: &[Material], detents: &[Pixels], height: Pixels) -> Material {
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        return Material::Solid(gpui::transparent_black());
    };
    let Some(above) = detents.iter().position(|d| *d >= height) else {
        return *last;
    };
    if above == 0 {
        return *first;
    }
    let (Some(lower), Some(upper)) = (rows.get(above - 1), rows.get(above)) else {
        return *last;
    };
    let (lo, hi) = (f32::from(detents[above - 1]), f32::from(detents[above]));
    let t = if hi > lo {
        (f32::from(height) - lo) / (hi - lo)
    } else {
        1.
    };
    lerp_material(*lower, *upper, t)
}

/// G15: `material` growing out of a trigger. `trigger` and `content` are in window coordinates; `progress` runs from
/// 0 (the trigger's rect) to 1 (the content's own bounds), as the reveal does. Only glass morphs: a solid is
/// returned as it is, and so is glass at rest (progress 1).
pub(crate) fn morph_material(
    material: Material,
    trigger: Bounds<Pixels>,
    content: Bounds<Pixels>,
    radius: Pixels,
    progress: f32,
) -> Material {
    match material {
        Material::Backdrop(glass) if progress < 1. => {
            let from = Bounds::new(
                point(
                    trigger.origin.x - content.origin.x,
                    trigger.origin.y - content.origin.y,
                ),
                trigger.size,
            );
            Material::Backdrop(glass.morph_from(from, radius, progress.max(0.)))
        }
        Material::Solid(_) | Material::Backdrop(_) => material,
    }
}

/// How an unanchored surface shows at one `presence` (G19).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Arrival {
    /// The surface's material this frame.
    pub material: Material,
    /// Opacity of the whole surface (its material included).
    pub surface: f32,
    /// Opacity of what is written on it, on top of `surface`.
    pub content: f32,
    /// Strength of its shadow, on top of `surface`: glass that is not there yet casts none.
    pub shadow: f32,
}

impl Arrival {
    /// `shadows` at this frame's strength.
    pub fn shadows(&self, mut shadows: Vec<BoxShadow>) -> Vec<BoxShadow> {
        for shadow in &mut shadows {
            shadow.color = shadow.color.opacity(self.shadow);
        }
        shadows
    }
}

/// G19: an unanchored surface's arrival at `presence` (0 gone, 1 settled): a toast, a centred dialog. Glass arrives
/// (parallax-motion's `Arrive`: a clear bead frosting over as it lands), never fading as a whole, its saturation,
/// stain and luminosity coming in with it, and its content arrives a beat later (`settle`). A solid fades as before,
/// and so does glass in a window that draws backdrops as their fallback colour (`tier` Solid: nothing would arrive).
/// Its frames are the presence motion's, so it asks for none once arrived.
pub(crate) fn arrive_material(material: Material, presence: f32, tier: MaterialTier) -> Arrival {
    match (material, tier) {
        (Material::Backdrop(glass), MaterialTier::Blur | MaterialTier::Full) => {
            let frame = Arrive::new(glass, 1.).frame(presence, gpui::Point::default());
            // `Arrive` thins the frost and the milk and leaves what changes the backdrop's own colour, so a pane
            // that is barely there would show it at the full boost, sharp: that goes to neutral on the milk's curve.
            let at = presence.clamp(0., 1.);
            let material = frame
                .material
                .saturation(1. + (glass.saturation - 1.) * at)
                .stain(glass.stain * at)
                .luminosity(glass.luminosity * at);
            Arrival {
                material: Material::Backdrop(material),
                surface: 1.,
                content: settle(presence).opacity,
                shadow: presence,
            }
        }
        // MaterialTier is non-exhaustive: any tier below Blur (Solid) fades like a solid.
        (Material::Backdrop(_) | Material::Solid(_), _) => Arrival {
            material,
            surface: presence,
            content: 1.,
            shadow: 1.,
        },
    }
}

/// G17: a bar's glass with its blur fading from the bar's outer edge (full) toward its inner edge as content scrolls
/// under it: `under` is 0 (content at rest) to 1 (scrolled under), `edge_fade` the token. A bar below its content
/// (`inner_at_bottom` false) fades toward its top. Only glass is masked, and only when there is something to fade.
pub(crate) fn scroll_edge_material(
    material: Material,
    bar_height: Pixels,
    inner_at_bottom: bool,
    edge_fade: f32,
    under: f32,
) -> Material {
    let fade = (edge_fade * under).clamp(0., 1.);
    match material {
        Material::Backdrop(glass) if fade > 0. => {
            let (outer, inner) = match inner_at_bottom {
                true => (px(0.), bar_height),
                false => (bar_height, px(0.)),
            };
            Material::Backdrop(glass.mask(
                point(px(0.), outer),
                point(px(0.), inner),
                1.,
                1. - fade,
            ))
        }
        Material::Solid(_) | Material::Backdrop(_) => material,
    }
}

/// The source's slider stretch (`more.ts`): per pixel of pull the glass grows `GROWTH` along its motion and thins
/// `THIN` across it, and its centre moves back half the growth so the head stays where it is going.
const STRETCH: (f32, f32) = (0.28, 0.05);
/// The distance an indicator is pulled, in seconds of its speed: this is the one Parallax's own constant (the source
/// pulls by how far a drag overshoots, which a sliding indicator has no counterpart of): its speed times this.
const PULL_SECONDS: f32 = 0.06;
/// An indicator never thins across its motion below this share of its width.
const THIN_LIMIT: f32 = 0.25;

/// G18: `bounds` stretched along the direction of `velocity` (px per second of its origin; the axis it moves most
/// along) by `strength` (`GlassTokens::stretch`): longer along the motion, thinner across it, the head where the
/// indicator is going and the tail trailing. A strength of 0, or no speed, returns `bounds`.
pub(crate) fn stretch(
    bounds: Bounds<Pixels>,
    velocity: gpui::Point<Pixels>,
    strength: f32,
) -> Bounds<Pixels> {
    let (vx, vy) = (f32::from(velocity.x), f32::from(velocity.y));
    let horizontal = vx.abs() >= vy.abs();
    let (speed, sign) = match horizontal {
        true => (vx.abs(), vx.signum()),
        false => (vy.abs(), vy.signum()),
    };
    let pull = speed * PULL_SECONDS * strength;
    if pull <= 0. {
        return bounds;
    }
    let cross = match horizontal {
        true => f32::from(bounds.size.height),
        false => f32::from(bounds.size.width),
    };
    let grow = STRETCH.0 * pull;
    let thin = (STRETCH.1 * pull).min(cross * THIN_LIMIT);
    // The head stays where the indicator is going: growing toward the motion's start moves the origin back.
    let back = if sign > 0. { -grow } else { 0. };
    let (dx, dy, dw, dh) = match horizontal {
        true => (back, thin / 2., grow, -thin),
        false => (thin / 2., back, -thin, grow),
    };
    Bounds::new(
        point(bounds.origin.x + px(dx), bounds.origin.y + px(dy)),
        gpui::size(bounds.size.width + px(dw), bounds.size.height + px(dh)),
    )
}

#[cfg(test)]
#[allow(clippy::panic, reason = "a table row that fails names itself")]
mod tests {
    use super::*;
    use gpui::{BackdropMaterial, size};

    fn glass(frost: f32) -> Material {
        Material::Backdrop(BackdropMaterial::glass().frost(frost))
    }

    fn frost(material: Material) -> f32 {
        match material {
            Material::Backdrop(glass) => glass.frost,
            Material::Solid(_) => f32::NAN,
        }
    }

    /// G16, the table row per detent: heights 100, 300, 600 with glass, glass, a clearer glass at full. (name, height,
    /// frost shown)
    #[test]
    fn a_sheet_blends_between_its_detents_rows() {
        let rows = [glass(10.), glass(10.), glass(40.)];
        let detents = [px(100.), px(300.), px(600.)];
        let cases = [
            ("below the first holds its row", 40., 10.),
            ("at the partial detent", 300., 10.),
            ("half way to full", 450., 25.),
            ("at full", 600., 40.),
            ("past full holds", 700., 40.),
        ];
        for (name, height, expected) in cases {
            let got = frost(detent_material(&rows, &detents, px(height)));
            assert!((got - expected).abs() < 1e-3, "{name}: {got}");
        }
    }

    /// G19: glass arrives unfaded, clear at first and settled at 1, its content a beat after; a solid fades, and so
    /// does glass where nothing blurs. (name, material, tier, presence, frost shown, surface opacity, content opacity)
    #[test]
    fn an_unanchored_surface_arrives() {
        let solid = Material::Solid(gpui::red());
        let rows = [
            (
                "glass, gone: a clear bead",
                glass(20.),
                MaterialTier::Full,
                0.,
                0.,
                1.,
                0.,
            ),
            (
                "glass, half: a quarter of its frost",
                glass(20.),
                MaterialTier::Blur,
                0.5,
                5.,
                1.,
                0.1,
            ),
            (
                "glass, settled",
                glass(20.),
                MaterialTier::Full,
                1.,
                20.,
                1.,
                1.,
            ),
            (
                "a solid fades",
                solid,
                MaterialTier::Full,
                0.5,
                f32::NAN,
                0.5,
                1.,
            ),
            (
                "glass without blur fades",
                glass(20.),
                MaterialTier::Solid,
                0.5,
                f32::NAN,
                0.5,
                1.,
            ),
        ];
        for (name, material, tier, presence, want_frost, want_surface, want_content) in rows {
            let Arrival {
                material: shown,
                surface,
                content,
                ..
            } = arrive_material(material, presence, tier);
            let frost_ok = match want_frost.is_nan() {
                true => shown == material,
                false => (frost(shown) - want_frost).abs() < 1e-3,
            };
            assert!(
                frost_ok && surface == want_surface && (content - want_content).abs() < 1e-3,
                "{name}: {surface} {content}"
            );
        }
    }

    /// G15: the trigger's rect from the content's corner, and none once at rest or for a solid.
    #[test]
    fn a_morph_starts_from_the_trigger() {
        let trigger = Bounds::new(point(px(20.), px(10.)), size(px(80.), px(30.)));
        let content = Bounds::new(point(px(10.), px(50.)), size(px(200.), px(120.)));
        let solid = Material::Solid(gpui::black());
        let cases = [
            (
                "opening",
                glass(10.),
                0.25,
                Some((10., -40., 80., 30., 0.25)),
            ),
            ("at rest", glass(10.), 1., None),
            ("a solid", solid, 0.25, None),
        ];
        for (name, material, progress, expected) in cases {
            let got = morph_material(material, trigger, content, px(8.), progress);
            match (got, expected) {
                (Material::Backdrop(g), Some((x, y, w, h, p))) => {
                    assert_eq!(
                        (g.morph_x, g.morph_y, g.morph_width, g.morph_height, g.morph),
                        (x, y, w, h, p),
                        "{name}"
                    );
                    assert_eq!(g.morph_radius, 8., "{name}: radius");
                }
                (got, None) => assert_eq!(got, material, "{name}"),
                (got, expected) => panic!("{name}: {got:?} {expected:?}"),
            }
        }
    }

    /// G17: the mask runs from the bar's outer edge, full, to its inner edge, faded by `edge_fade * under`.
    #[test]
    fn a_bar_fades_its_blur_toward_its_scroll_edge() {
        let bar = px(56.);
        // (name, inner edge at the bottom, edge_fade, under, mask start y, end y, end alpha)
        let cases = [
            ("top bar scrolled under", true, 1., 1., 0., 56., 0.),
            ("half way under", true, 1., 0.5, 0., 56., 0.5),
            ("bottom bar", false, 1., 1., 56., 0., 0.),
            ("a gentler look", true, 0.4, 1., 0., 56., 0.6),
        ];
        for (name, bottom, fade, under, y0, y1, end) in cases {
            let got = scroll_edge_material(glass(10.), bar, bottom, fade, under);
            let Material::Backdrop(g) = got else {
                panic!("{name}: {got:?}");
            };
            assert_eq!((g.mask_start_y, g.mask_end_y), (y0, y1), "{name}");
            assert_eq!((g.mask_start, g.mask_end), (1., end), "{name}");
        }
        let untouched = [
            (
                "at rest",
                scroll_edge_material(glass(10.), bar, true, 1., 0.),
            ),
            (
                "no token",
                scroll_edge_material(glass(10.), bar, true, 0., 1.),
            ),
        ];
        for (name, got) in untouched {
            assert_eq!(got, glass(10.), "{name}");
        }
    }

    /// G18: stretch along the faster axis, head first. (name, velocity px/s, strength, expected bounds)
    #[test]
    fn an_indicator_stretches_along_its_motion() {
        let rest = Bounds::new(point(px(100.), px(10.)), size(px(60.), px(30.)));
        // pull = 500 · 0.06 = 30: grows 8.4, thins 1.5; the head stays, the tail trails 8.4.
        let cases = [
            (
                "moving right",
                point(px(500.), px(0.)),
                1.,
                (91.6, 10.75, 68.4, 28.5),
            ),
            (
                "moving left",
                point(px(-500.), px(0.)),
                1.,
                (100., 10.75, 68.4, 28.5),
            ),
            (
                "moving down",
                point(px(0.), px(500.)),
                1.,
                (100.75, 1.6, 58.5, 38.4),
            ),
            ("at rest", point(px(0.), px(0.)), 1., (100., 10., 60., 30.)),
            (
                "no strength",
                point(px(500.), px(0.)),
                0.,
                (100., 10., 60., 30.),
            ),
        ];
        for (name, velocity, strength, (x, y, w, h)) in cases {
            let got = stretch(rest, velocity, strength);
            let close = |a: Pixels, b: f32| (f32::from(a) - b).abs() < 1e-2;
            assert!(
                close(got.origin.x, x)
                    && close(got.origin.y, y)
                    && close(got.size.width, w)
                    && close(got.size.height, h),
                "{name}: {got:?}"
            );
        }
    }
}
