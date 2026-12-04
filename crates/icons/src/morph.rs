//! Morph pairs: two icons drawn ORIGINALLY on one skeleton (the same segment kinds in the same order, in the same
//! number of paths), so every point has a partner and [`morph`] slides one into the other. This is the owner's
//! "morph over teleport" rule (a state change reshapes what is on screen, it never jumps), and what the owner's
//! design does with its Morph icons (+ to x, arrow to tick). Reduced motion may pass t = 0 or 1 straight.
//! To add a pair: draw both with the same commands (a line that has no partner doubles another line of the same
//! drawing, hidden under it), add a row to [`MORPHS`].

use crate::{
    Error,
    path::{ArcSeg, Seg, parse_path},
    set::Paths,
};

/// Two drawings that share a skeleton.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorphPair {
    /// Name of the icon at t = 0.
    pub a: &'static str,
    /// Name of the icon at t = 1.
    pub b: &'static str,
    /// The drawing at t = 0 (SVG path strings, 24 grid).
    pub from: &'static [&'static str],
    /// The drawing at t = 1: the same commands in the same order.
    pub to: &'static [&'static str],
}

/// The pairs. Add a row per pair (module doc).
pub const MORPHS: &[MorphPair] = &[
    // The plus turned a quarter-eighth: each stroke's ends travel to an x stroke's ends.
    MorphPair {
        a: "plus",
        b: "x",
        from: &["M5 12L19 12", "M12 5L12 19"],
        to: &["M6 6L18 18", "M18 6L6 18"],
    },
    // Three bars: the top and bottom become the two diagonals; the middle bar slides onto one (no stray dot).
    MorphPair {
        a: "menu",
        b: "x",
        from: &["M4 5L20 5", "M4 12L20 12", "M4 19L20 19"],
        to: &["M6 6L18 18", "M6 6L18 18", "M6 18L18 6"],
    },
    // Menu to back: the bars fold into the arrow's shaft and two head strokes (round caps make the join smooth).
    MorphPair {
        a: "menu",
        b: "arrow-left",
        from: &["M4 5L20 5", "M4 12L20 12", "M4 19L20 19"],
        to: &["M4 12L11 5", "M4 12L20 12", "M4 12L11 19"],
    },
    MorphPair {
        a: "chevron-down",
        b: "chevron-up",
        from: &["M6 9L12 15L18 9"],
        to: &["M6 15L12 9L18 15"],
    },
    // The head folds into the tick's short and long arms; the shaft lies down along the long arm.
    MorphPair {
        a: "arrow-right",
        b: "check",
        from: &["M5 12L19 12", "M12 5L19 12L12 19"],
        to: &["M9 17L20 6", "M20 6L9 17L4 12"],
    },
    // The triangle's apex splits into the left bar's two right corners; its twin slides out as the right bar.
    MorphPair {
        a: "play",
        b: "pause",
        from: &["M6 4L19 12L19 12L6 20Z", "M6 4L19 12L19 12L6 20Z"],
        to: &["M6 4L10 4L10 20L6 20Z", "M14 4L18 4L18 20L14 20Z"],
    },
];

impl MorphPair {
    /// The drawing at `t`, from `a` (0) to `b` (1).
    pub fn at(&self, t: f32) -> Result<Paths, Error> {
        let parse = |d: &[&str]| {
            d.iter()
                .map(|s| parse_path(s))
                .collect::<Result<Vec<_>, _>>()
        };
        morph(&parse(self.from)?, &parse(self.to)?, t)
    }

    /// The drawing at `t` when going from icon `from` to icon `to` (either order of the pair); None for another pair.
    pub fn at_named(&self, from: &str, to: &str, t: f32) -> Option<Result<Paths, Error>> {
        match (
            from == self.a && to == self.b,
            from == self.b && to == self.a,
        ) {
            (true, _) => Some(self.at(t)),
            (_, true) => Some(self.at(1. - t)),
            _ => None,
        }
    }
}

fn mix<const N: usize>(a: &[f32; N], b: &[f32; N], t: f32) -> [f32; N] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// One segment between two of the same kind (flags of an arc follow the nearer end).
fn lerp(a: &Seg, b: &Seg, t: f32) -> Option<Seg> {
    Some(match (a, b) {
        (Seg::Move(a), Seg::Move(b)) => Seg::Move(mix(a, b, t)),
        (Seg::Line(a), Seg::Line(b)) => Seg::Line(mix(a, b, t)),
        (Seg::Quad(a), Seg::Quad(b)) => Seg::Quad(mix(a, b, t)),
        (Seg::Cubic(a), Seg::Cubic(b)) => Seg::Cubic(mix(a, b, t)),
        (Seg::Arc(a), Seg::Arc(b)) => {
            let near = if t < 0.5 { a } else { b };
            Seg::Arc(ArcSeg {
                r: mix(&a.r, &b.r, t),
                rot: a.rot + (b.rot - a.rot) * t,
                large: near.large,
                sweep: near.sweep,
                to: mix(&a.to, &b.to, t),
            })
        }
        (Seg::Close, Seg::Close) => Seg::Close,
        (
            Seg::Move(_) | Seg::Line(_) | Seg::Quad(_) | Seg::Cubic(_) | Seg::Arc(_) | Seg::Close,
            _,
        ) => {
            return None;
        }
    })
}

/// The drawing between `a` and `b` at `t` (not clamped: a spring may overshoot). Both must share a skeleton:
/// the same number of paths, each with the same segment kinds in the same order.
pub fn morph(a: &[Vec<Seg>], b: &[Vec<Seg>], t: f32) -> Result<Paths, Error> {
    if a.len() != b.len() {
        return Err(Error::Skeleton {
            index: a.len().min(b.len()),
        });
    }
    a.iter()
        .zip(b)
        .map(|(pa, pb)| {
            if pa.len() != pb.len() {
                return Err(Error::Skeleton {
                    index: pa.len().min(pb.len()),
                });
            }
            pa.iter()
                .zip(pb)
                .enumerate()
                .map(|(index, (sa, sb))| lerp(sa, sb, t).ok_or(Error::Skeleton { index }))
                .collect()
        })
        .collect()
}
