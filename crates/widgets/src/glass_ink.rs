// Ported from the owner's glass design (its picture maths' `legible`), Apache-2.0.

//! What to write on stained glass in. See docs/widgets-glass.md.

use gpui::{BackdropMaterial, Hsla, Rgba, hsla};

use crate::surface::{best_on, contrast};

/// Stained glass and the ink its label is readable in ([`stained`]).
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Stained {
    /// The glass, its tint moved as little as its label needs.
    pub material: BackdropMaterial,
    /// The colour of its label and icons.
    pub ink: Hsla,
}

/// What a label needs (WCAG 2 AA).
const READABLE: f32 = 4.5;
/// Near-black and white.
const INKS: [Hsla; 2] = [hsla(0., 0., 0.04, 1.), hsla(0., 0., 1., 1.)];
/// How finely the tint and the cover are tried, and how many steps of each.
const STEP: (f32, usize) = (0.02, 31);
/// The pages a label is tried over: from black to white.
const PAGES: [f32; 5] = [0., 0.25, 0.5, 0.75, 1.];

/// `glass` ([`BackdropMaterial::stained_glass`] or [`BackdropMaterial::frosted_stained_glass`]) with the ink that reads
/// 4.5 : 1 over any grey page: the tint goes darker for white ink or lighter for dark ink, and plain colour covers the
/// page, by the least that is enough. It tries some thousands of colours, so work it out when the theme or the tint
/// changes and keep it, not in `render`.
///
/// ```ignore
/// let blue = stained(BackdropMaterial::stained_glass(window.appearance(), cx.theme().colors.primary));
/// Button::new("go").label("Go").part(ButtonPart::Surface, move |s| s.backdrop(blue.material).text_color(blue.ink))
/// ```
pub fn stained(glass: BackdropMaterial) -> Stained {
    let mut best: Option<(f32, Stained)> = None;
    for ink in INKS {
        for shift in (0..STEP.1).map(|step| step as f32 * STEP.0) {
            let tint = shifted(glass.tint, if ink.l > 0.5 { 0. } else { 1. }, shift);
            for cover in (0..STEP.1).map(|step| step as f32 * STEP.0) {
                let cost = shift * 2. + cover;
                if best.as_ref().is_some_and(|(least, _)| *least <= cost) {
                    break;
                }
                let material = glass.tint(tint).cover(cover);
                let readable = PAGES
                    .iter()
                    .all(|page| contrast(ink, over(&material, *page)) >= READABLE);
                if readable {
                    let material = material.fallback(tint);
                    best = Some((cost, Stained { material, ink }));
                    break;
                }
            }
        }
    }
    best.map_or_else(
        || Stained {
            material: glass.cover(1.),
            ink: best_on(INKS[0], INKS[1], glass.tint),
        },
        |(_, found)| found,
    )
}

/// `tint` moved toward `to` (0 black, 1 white) by `shift`, per channel.
fn shifted(tint: Hsla, to: f32, shift: f32) -> Hsla {
    let c = tint.to_rgb();
    let toward = |v: f32| v + (to - v) * shift;
    Rgba {
        r: toward(c.r),
        g: toward(c.g),
        b: toward(c.b),
        a: c.a,
    }
    .into()
}

/// The middle of the stained pane `m` over a page of grey `page`, as the shader draws it.
fn over(m: &BackdropMaterial, page: f32) -> Hsla {
    let c = m.tint.to_rgb();
    let channel = |tint: f32| {
        let through = page * tint.max(0.02).powf(m.density) * (1. - m.body) + tint * m.body;
        through * (1. - m.cover) + tint * m.cover
    };
    Rgba {
        r: channel(c.r),
        g: channel(c.g),
        b: channel(c.b),
        a: 1.,
    }
    .into()
}
