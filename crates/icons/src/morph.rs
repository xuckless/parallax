//! Morph pairs: two icons drawn ORIGINALLY on one skeleton (the same segment kinds in the same order, in the same
//! number of paths), so every point has a partner and [`morph`] slides one into the other. This is the owner's
//! "morph over teleport" rule (a state change reshapes what is on screen, it never jumps), and what the owner's
//! design does with its Morph icons (+ to x, arrow to tick). Any other pair is matched stroke by stroke (between.rs).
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

/// Lucide's play, its round apex in two halves.
const PLAY: &str = "M5 5A2 2 0 0 1 8.008 3.272L20.005 10.27A2 2 0 0 1 21.001 12L21.001 12A2 2 0 0 1 20.008 13.728L8.008 20.728A2 2 0 0 1 5 19Z";
/// The tray under upload and download.
const TRAY: &str = "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4";

/// The pairs, each end drawn as the icon itself is. Add a row per pair (module doc).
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
        to: &["M5 12L12 5", "M5 12L19 12", "M5 12L12 19"],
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
        from: &[PLAY, PLAY],
        to: &[
            "M5 4A1 1 0 0 1 6 3L9 3A1 1 0 0 1 10 4L10 20A1 1 0 0 1 9 21L6 21A1 1 0 0 1 5 20Z",
            "M14 4A1 1 0 0 1 15 3L18 3A1 1 0 0 1 19 4L19 20A1 1 0 0 1 18 21L15 21A1 1 0 0 1 14 20Z",
        ],
    },
    // The head slides along the shaft and turns over on its way; the tray stays.
    MorphPair {
        a: "upload",
        b: "download",
        from: &["M12 3L12 15", "M7 8L12 3L17 8", TRAY],
        to: &["M12 3L12 15", "M7 10L12 15L17 10", TRAY],
    },
    // The pieces of the crossed-out camera lie on the whole one; what they lack draws back into them, the slash grows out.
    MorphPair {
        a: "video",
        b: "video-off",
        from: &[
            "M8 6L14 6A2 2 0 0 1 16 8L16 10.5L21.248 7.438A0.5 0.5 0 0 1 22 7.87L22 16.066A0.5 0.5 0 0 1 21.223 16.482L16 13",
            "M16 10.5L16 16A2 2 0 0 1 14 18L4 18A2 2 0 0 1 2 16L2 8A2 2 0 0 1 4 6L8 6",
            "M16 16L16 16",
        ],
        to: &[
            "M10.66 6L14 6A2 2 0 0 1 16 8L16 10.5L21.248 7.438A0.5 0.5 0 0 1 22 7.87L22 16.066A0.5 0.5 0 0 1 22 16.066L22 16.066",
            "M16 16L16 16A2 2 0 0 1 14 18L4 18A2 2 0 0 1 2 16L2 8A2 2 0 0 1 4 6L6 6",
            "M2 2L22 22",
        ],
    },
    // Each tile flattens into its row's dot or line; the middle row slides out from under the upper tiles.
    MorphPair {
        a: "layout-grid",
        b: "list",
        from: &[
            "M3 4A1 1 0 0 1 4 3L9 3A1 1 0 0 1 10 4L10 9A1 1 0 0 1 9 10L4 10A1 1 0 0 1 3 9Z",
            "M14 4A1 1 0 0 1 15 3L20 3A1 1 0 0 1 21 4L21 9A1 1 0 0 1 20 10L15 10A1 1 0 0 1 14 9Z",
            "M4 10L9 10",
            "M15 10L20 10",
            "M3 15A1 1 0 0 1 4 14L9 14A1 1 0 0 1 10 15L10 20A1 1 0 0 1 9 21L4 21A1 1 0 0 1 3 20Z",
            "M14 15A1 1 0 0 1 15 14L20 14A1 1 0 0 1 21 15L21 20A1 1 0 0 1 20 21L15 21A1 1 0 0 1 14 20Z",
        ],
        to: &[
            "M3 5A0.01 0.01 0 0 1 3 5L3.01 5A0.01 0.01 0 0 1 3.01 5L3.01 5A0.01 0.01 0 0 1 3.01 5L3 5A0.01 0.01 0 0 1 3 5Z",
            "M8 5A0.01 0.01 0 0 1 8 5L21 5A0.01 0.01 0 0 1 21 5L21 5A0.01 0.01 0 0 1 21 5L8 5A0.01 0.01 0 0 1 8 5Z",
            "M3 12L3.01 12",
            "M8 12L21 12",
            "M3 19A0.01 0.01 0 0 1 3 19L3.01 19A0.01 0.01 0 0 1 3.01 19L3.01 19A0.01 0.01 0 0 1 3.01 19L3 19A0.01 0.01 0 0 1 3 19Z",
            "M8 19A0.01 0.01 0 0 1 8 19L21 19A0.01 0.01 0 0 1 21 19L21 19A0.01 0.01 0 0 1 21 19L8 19A0.01 0.01 0 0 1 8 19Z",
        ],
    },
];

fn parse(d: &[&str]) -> Option<Paths> {
    d.iter().map(|s| parse_path(s).ok()).collect()
}

/// Whether `drawing` is the built-in icon `name`: an app's set may give the name to another.
pub(crate) fn is_icon(name: &str, drawing: &[Vec<Seg>]) -> bool {
    let own = crate::lookup(name).and_then(|data| parse(data.paths));
    own.is_some_and(|own| *own == *drawing)
}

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

    /// Its two drawings, from `a` to `b`, if these are the drawings of its icons (an app's set may give a name to another).
    pub(crate) fn of_drawings(&self, a: &[Vec<Seg>], b: &[Vec<Seg>]) -> Option<[Paths; 2]> {
        let ends = match (
            is_icon(self.a, a) && is_icon(self.b, b),
            is_icon(self.b, a) && is_icon(self.a, b),
        ) {
            (true, _) => [parse(self.from)?, parse(self.to)?],
            (_, true) => [parse(self.to)?, parse(self.from)?],
            _ => return None,
        };
        morph(&ends[0], &ends[1], 0.).is_ok().then_some(ends)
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
