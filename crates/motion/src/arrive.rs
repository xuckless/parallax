// Ported from the owner's glass shader (private) @ 8bba8d9: widgets.ts (`arrive`, `settle`). The owner's own code,
// Apache-2.0, see third_party/owner-glass/PORTED.md.
//
// Dropped: the pane's centre and size (the element's own bounds and the paint transform take them), `p.r` and the DOM
// side of `settle` (`style.opacity`, `filter`, `pointerEvents` become [`Settle`]'s fields for the widget to apply),
// `Look.w/h` (the element's size).

//! G19: glass arrives, it does not fade. A small clear bead with a thick edge swells from where it was called to where
//! it belongs, thinning its edge and frosting over as it lands; run `k` back to 0 and it leaves the same way. One
//! pure function of `k`, so any driver (a [`Motion`](crate::Motion), a controller, a sheet's drag) feeds it. See
//! docs/motion-arrive.md.

use gpui::{BackdropMaterial, GlassModel, Pixels, Point, point, px};

/// How much thicker the bead's edge is than the settled glass: `arrive`'s `to.bezel + 20` and `to.depth + 26`.
const BEAD: (f32, f32) = (20., 26.);

/// What glass arrives to (`arrive`'s `to` and `from`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrive {
    /// The settled glass.
    pub to: BackdropMaterial,
    /// The settled shadow strength, 0..=1 (`Look.shadow`): GPUI's box shadows are the element's own, so the frame
    /// returns the factor to scale their alpha by.
    pub shadow: f32,
    /// The bead's size as a fraction of the settled size (`from`).
    pub from_scale: f32,
}

/// One moment of an arrival: the material to paint, the scale about the element's centre, how far the element is
/// from its place, and the shadow strength.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArriveFrame {
    /// The material at `k`.
    pub material: BackdropMaterial,
    /// The size relative to the settled size; `k` past 1 overshoots it (a spring's bounce).
    pub scale: f32,
    /// Where the element's centre is, as an offset from its place: the call point's offset, closing as it lands.
    pub offset: Point<Pixels>,
    /// The shadow strength: scale the box shadow's alpha by it.
    pub shadow: f32,
}

/// What is written on a pane at `k`: it arrives a beat after the glass and leaves a beat before it (`settle`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settle {
    /// Opacity of the content.
    pub opacity: f32,
    /// Blur radius of the content, in pixels, while it is not yet there.
    pub blur: Pixels,
    /// Whether the content takes input (`pointerEvents`): from `k` 0.8.
    pub interactive: bool,
}

impl Arrive {
    /// Glass arriving to `to` as the owner's `arrive(…, from = 0.35)` does.
    pub const fn new(to: BackdropMaterial, shadow: f32) -> Self {
        Self {
            to,
            shadow,
            from_scale: 0.35,
        }
    }

    /// The glass at `k` (0 gone, 1 settled), called from `origin`: where the bead starts, as an offset from the
    /// element's place (the source's `ox - cx`, `oy - cy`).
    pub fn frame(&self, k: f32, origin: Point<Pixels>) -> ArriveFrame {
        let e = k.clamp(0., 1.);
        let to = self.to;
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let material = to.frost(to.frost * e * e).milk(to.milk * e);
        let material = match to.model {
            GlassModel::Bezel => material
                .shine(to.shine * (0.3 + 0.7 * e))
                .edge(to.edge * e)
                .bezel(lerp(to.bezel + BEAD.0, to.bezel, e))
                .depth(lerp(to.depth + BEAD.1, to.depth, e)),
            // Liquid glass has no bezel: its bead is the refracting edge. It comes from nothing, so no empty outline
            // shows; a refracting pane keeps it, a flat one has lost it again when it lands.
            _ => material
                .refract(lerp(2. * e * (1. - e), e, to.refract))
                .density(to.density * e)
                .body(to.body * e)
                .cover(to.cover * e),
        };
        ArriveFrame {
            material,
            // `s = lerp(from, 1, k)`: not clamped, so a spring overshoots.
            scale: lerp(self.from_scale, 1., k),
            offset: point(origin.x * (1. - e), origin.y * (1. - e)),
            shadow: self.shadow * e,
        }
    }
}

/// `settle`: the content's opacity rises over `k` 0.45 to 0.95, blurred up to 8 px until then, and takes input from 0.8.
pub fn settle(k: f32) -> Settle {
    let a = ((k - 0.45) / 0.5).clamp(0., 1.);
    Settle {
        opacity: a,
        blur: px(if a < 0.99 { (1. - a) * 8. } else { 0. }),
        interactive: k > 0.8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    /// The owner's `arrive` at k = 0, 0.5, 1 and past 1. (name, k, frost, milk, bezel, depth, scale, shadow)
    #[test]
    fn the_glass_arrives_by_its_optics() {
        let to = BackdropMaterial::glass();
        let arrive = Arrive::new(to, 0.22);
        let rows = [
            ("gone", 0., 0., 0., to.bezel + 20., to.depth + 26., 0.35, 0.),
            (
                "half",
                0.5,
                to.frost * 0.25,
                to.milk * 0.5,
                to.bezel + 10.,
                to.depth + 13.,
                0.675,
                0.11,
            ),
            (
                "settled", 1., to.frost, to.milk, to.bezel, to.depth, 1., 0.22,
            ),
            (
                "a spring overshoots the size only",
                1.2,
                to.frost,
                to.milk,
                to.bezel,
                to.depth,
                1.13,
                0.22,
            ),
        ];
        for (name, k, frost, milk, bezel, depth, scale, shadow) in rows {
            let frame = arrive.frame(k, point(px(0.), px(0.)));
            let m = frame.material;
            assert!(close(m.frost, frost), "{name}: frost {}", m.frost);
            assert!(close(m.milk, milk), "{name}: milk");
            assert!(close(m.bezel, bezel), "{name}: bezel");
            assert!(close(m.depth, depth), "{name}: depth");
            assert!(close(frame.scale, scale), "{name}: scale {}", frame.scale);
            assert!(close(frame.shadow, shadow), "{name}: shadow");
        }
    }

    #[test]
    fn the_bead_closes_in_on_its_place() {
        let arrive = Arrive::new(BackdropMaterial::glass(), 0.);
        let from = point(px(40.), px(-20.));
        let rows = [
            ("called", 0., 40., -20.),
            ("half", 0.5, 20., -10.),
            ("home", 1., 0., 0.),
        ];
        for (name, k, x, y) in rows {
            let offset = arrive.frame(k, from).offset;
            assert!(
                close(f32::from(offset.x), x) && close(f32::from(offset.y), y),
                "{name}"
            );
        }
    }

    /// `settle`: (name, k, opacity, blur px, interactive)
    #[test]
    fn writing_arrives_a_beat_after_the_glass() {
        let rows = [
            ("before", 0.3, 0., 8., false),
            ("midway", 0.7, 0.5, 4., false),
            ("input from 0.8", 0.85, 0.8, 1.6, true),
            ("there", 1., 1., 0., true),
        ];
        for (name, k, opacity, blur, interactive) in rows {
            let s = settle(k);
            assert!(close(s.opacity, opacity), "{name}: opacity");
            assert!(close(f32::from(s.blur), blur), "{name}: blur");
            assert_eq!(s.interactive, interactive, "{name}");
        }
    }
}
