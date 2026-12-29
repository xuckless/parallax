//! The filled form of an outline icon, for a chosen item: Lucide draws outlines only, so it is derived. A closed outline
//! fills; what stood inside it as lines stays readable as gaps (a letter's flap, a clock's hands), a closed shape inside
//! it as a hole (a gear's middle); what stands outside stays a line (a bell's clapper). Where that hides or breaks the
//! drawing there is no filled form, and the caller draws thicker lines ([`Icon::chosen`](crate::Icon::chosen)).
//!
//! To correct an icon: a row in [`FORMS`].

use std::{cell::RefCell, collections::HashMap, f32::consts::PI, rc::Rc};

use gpui::FillRule;

use crate::{
    path::{Seg, arc_sweep, parse_path, subpaths},
    set::Paths,
    svg::{Look, Mark, Marks},
};

/// What an icon's filled form is when the rule does not give the right one.
enum Form {
    /// None: filled, it would no longer be read.
    Lines,
    /// The rule on this drawing instead: outlines closed, a door open.
    Drawn(&'static [&'static str]),
}

/// The icons the rule gets wrong, by Lucide name (an alias, and any name an app gives the same drawing, follows).
const FORMS: &[(&str, Form)] = &[
    // A filled lens is a paddle.
    ("search", Form::Lines),
    // The door stays open, down to the ground.
    (
        "house",
        Form::Drawn(&[
            "M9 21H5a2 2 0 0 1-2-2v-9a2 2 0 0 1 .709-1.528l7-6a2 2 0 0 1 2.582 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H15v-5a3 3 0 0 0-6 0z",
        ]),
    ),
    (
        "user",
        Form::Drawn(&[
            "M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2z",
            "M8 7a4 4 0 1 0 8 0a4 4 0 1 0 -8 0Z",
        ]),
    ),
    (
        "user-round",
        Form::Drawn(&[
            "M7 8a5 5 0 1 0 10 0a5 5 0 1 0 -10 0Z",
            "M20 21a8 8 0 0 0-16 0z",
        ]),
    ),
    // Its shoulders cross its head.
    (
        "circle-user-round",
        Form::Drawn(&[
            "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z",
            "M8.5 9.5a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0 -7 0Z",
            "M17.4 19.6a5.9 4.6 0 0 0-10.8 0",
        ]),
    ),
    (
        "users",
        Form::Drawn(&[
            "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2z",
            "M5 7a4 4 0 1 0 8 0a4 4 0 1 0 -8 0Z",
            "M16 3.128a4 4 0 0 1 0 7.744",
            "M22 21v-2a4 4 0 0 0-3-3.87",
        ]),
    ),
    (
        "users-round",
        Form::Drawn(&[
            "M18 21a8 8 0 0 0-16 0z",
            "M5 8a5 5 0 1 0 10 0a5 5 0 1 0 -10 0Z",
            "M22 20c0-3.37-2-6.5-4-8a5 5 0 0 0-.45-8.3",
        ]),
    ),
    (
        "shopping-cart",
        Form::Drawn(&[
            "M4.563 5h16.435a1 1 0 0 1 .981 1.204l-1.026 6.226A2 2 0 0 1 18.962 14H6.25z",
            "m2.05 2.05 1.099-.028a1 1 0 0 1 1.008.815l2.69 14.347A1 1 0 0 0 7.83 18H18",
            "M16 20a2 2 0 1 0 4 0a2 2 0 1 0 -4 0Z",
            "M6 20a2 2 0 1 0 4 0a2 2 0 1 0 -4 0Z",
        ]),
    ),
    (
        "wallet",
        Form::Drawn(&[
            "M3 5a2 2 0 0 1 2-2h13a1 1 0 0 1 1 1v3h1a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H5a2 2 0 0 1-2-2z",
            "M5 7H19",
            "M17 14h.01",
        ]),
    ),
    (
        "mic",
        Form::Drawn(&[
            "M12 19v3",
            "M19 10v2a7 7 0 0 1-14 0v-2",
            "M12 2a3 3 0 0 1 3 3v7a3 3 0 0 1-6 0V5a3 3 0 0 1 3-3Z",
        ]),
    ),
    // Two lines that cross cannot both be gaps: the plus is one shape.
    (
        "circle-plus",
        Form::Drawn(&[
            "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z",
            "M11 7h2v4h4v2h-4v4h-2v-4H7v-2h4z",
        ]),
    ),
    (
        "square-plus",
        Form::Drawn(&[
            "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2Z",
            "M11 7h2v4h4v2h-4v4h-2v-4H7v-2h4z",
        ]),
    ),
];

/// The least of its box an icon's closed outlines cover for the rule to fill them: below, most of it would stay lines
/// (a sun's rays round a small disc).
const LEAST_AREA: f32 = 0.35;
/// How far apart two points are still the same one: a drawing that ends where it began without saying so.
const SAME: f32 = 0.1;
/// Half the outline's stroke, grid units: how far a gap may reach past the outline's middle and stay under it.
const HALF: f32 = 1.;
/// The width of a gap where a line was, grid units: a little finer than the line, as a gap looks wider than a line.
const GAP: f32 = 1.75;
/// A closed shape no larger than this is a dot; its hole is as large as the dot was drawn.
const DOT: f32 = 2.;

type Point = [f32; 2];

/// A filled form, on the drawing's grid.
pub(crate) struct Filled {
    /// Closed polygons, filled by the even-odd rule in one go: outlines, holes and gaps.
    pub(crate) fill: Vec<Vec<Point>>,
    /// What is stroked: the outlines, and the lines outside them.
    pub(crate) lines: Paths,
    /// Both as one drawing, to go into another's.
    pub(crate) whole: (Paths, Marks),
    /// Both as one shape, and the lines outside it, to be seen through as it fades: a line over a fill would show darker.
    pub(crate) flat: (Paths, Marks),
}

thread_local! {
    /// The forms worked out so far, by the drawing's content.
    static FORMS_FOUND: RefCell<HashMap<u64, Option<Rc<Filled>>>> = RefCell::default();
}

/// The filled form of the drawing `paths`, if it has one; `fingerprint` is the drawing's content.
pub(crate) fn filled(fingerprint: u64, paths: &[Vec<Seg>]) -> Option<Rc<Filled>> {
    if let Some(found) = FORMS_FOUND.with_borrow(|found| found.get(&fingerprint).cloned()) {
        return found;
    }
    // By the drawing, not its name: an app's set may give the name to another.
    let row = FORMS.iter().find(|(name, _)| {
        let drawn = crate::lookup(name).map(|data| data.paths.iter().map(|d| parse_path(d)));
        let drawn: Option<Vec<Vec<Seg>>> =
            drawn.and_then(|drawn| drawn.collect::<Result<_, _>>().ok());
        drawn.is_some_and(|drawn| drawn == paths)
    });
    let form = match row {
        Some((_, Form::Lines)) => None,
        Some((_, Form::Drawn(drawn))) => {
            let drawn: Result<Vec<_>, _> = drawn.iter().map(|d| parse_path(d)).collect();
            drawn.ok().and_then(|drawn| derive(&drawn, 0.))
        }
        None => derive(paths, LEAST_AREA),
    }
    .map(Rc::new);
    FORMS_FOUND.with_borrow_mut(|found| {
        // Drawings made on the way (a morph's frames) must not pile up.
        if found.len() >= 256 {
            found.clear();
        }
        found.insert(fingerprint, form.clone())
    });
    form
}

/// The rule: `None` when no closed outline covers `least` of the drawing's box, or gaps would cross.
fn derive(paths: &[Vec<Seg>], least: f32) -> Option<Filled> {
    let subpaths: Vec<(Vec<Seg>, Vec<Point>)> = paths
        .iter()
        .flat_map(|path| subpaths(path))
        .map(|segs| {
            let points = flatten(&segs);
            (segs, points)
        })
        .filter(|(_, points)| !points.is_empty())
        .collect();
    let closed = |points: &[Point]| match points {
        [first, .., last] => points.len() > 3 && distance(*first, *last) <= SAME,
        _ => false,
    };
    let is_outline = |ix: usize| {
        let (_, points) = &subpaths[ix];
        closed(points)
            && !subpaths.iter().enumerate().any(|(other, (_, around))| {
                other != ix && closed(around) && within(points, around, 0.)
            })
    };
    let mut fill: Vec<Vec<Point>> = Vec::new();
    let mut lines: Vec<Vec<Seg>> = Vec::new();
    let mut marks: Vec<Mark> = vec![Mark::Fill(FillRule::EvenOdd)];
    let mut inner: Vec<&Vec<Point>> = Vec::new();
    let outlines: Vec<usize> = (0..subpaths.len()).filter(|ix| is_outline(*ix)).collect();
    for (ix, (segs, points)) in subpaths.iter().enumerate() {
        if outlines.contains(&ix) {
            fill.push(points.clone());
            lines.push(segs.clone());
            marks.push(Mark::Rim);
        } else if outlines
            .iter()
            .any(|outline| within(points, &subpaths[*outline].1, HALF))
        {
            inner.push(points);
        } else {
            lines.push(segs.clone());
            marks.push(Mark::Line(Look::default()));
        }
    }
    let covered: f32 = fill.iter().map(|points| area(points).abs()).sum();
    let everything: Vec<Point> = subpaths
        .iter()
        .flat_map(|(_, points)| points.clone())
        .collect();
    let (low, high) = extent(&everything);
    if fill.is_empty() || covered < least * (high[0] - low[0]) * (high[1] - low[1]) {
        return None;
    }
    let crossing = inner
        .iter()
        .enumerate()
        .any(|(ix, one)| inner[ix + 1..].iter().any(|other| crosses(one, other)));
    if crossing {
        return None;
    }
    for points in inner {
        let (low, high) = extent(points);
        let side = (high[0] - low[0]).max(high[1] - low[1]);
        fill.push(match closed(points) {
            true if side > DOT => points.clone(),
            true => {
                let middle = [(low[0] + high[0]) / 2., (low[1] + high[1]) / 2.];
                ribbon(&[middle], side + HALF * 2.)
            }
            false => ribbon(points, GAP),
        });
    }
    let polygon = |points: &Vec<Point>| {
        let mut segs: Vec<Seg> = points.iter().map(|p| Seg::Line(*p)).collect();
        if let Some(first) = segs.first_mut() {
            *first = Seg::Move(points[0]);
        }
        segs.push(Seg::Close);
        segs
    };
    // The outlines as they are drawn, not their polygons: their corners go to corners.
    let outlined = outlines.iter().flat_map(|ix| subpaths[*ix].0.clone());
    let filled = outlined
        .chain(fill.iter().skip(outlines.len()).flat_map(polygon))
        .collect();
    let whole = (
        std::iter::once(filled)
            .chain(lines.iter().cloned())
            .collect(),
        marks.clone().into(),
    );
    // By the non-zero rule: the outline's line wins over a gap that reaches under it.
    let (shapes, holes) = fill.split_at(outlines.len());
    let around = |points: &Vec<Point>| {
        let points = wound(points, true);
        let [outer, inner] = [HALF, -HALF].map(|by| moved_out(&points, by));
        [outer.clone(), outer, wound_back(&inner)]
    };
    let holes = holes.iter().map(|points| wound(points, false));
    let shape: Vec<Seg> = shapes
        .iter()
        .flat_map(around)
        .chain(holes)
        .flat_map(|points| polygon(&points))
        .collect();
    let beside = lines.iter().zip(&marks[1..]);
    let beside = beside.filter(|(_, mark)| **mark != Mark::Rim);
    let (paths, looks): (Vec<Vec<Seg>>, Vec<Mark>) =
        std::iter::once((shape, Mark::Fill(FillRule::NonZero)))
            .chain(beside.map(|(line, mark)| (line.clone(), *mark)))
            .unzip();
    let flat = (paths.into(), looks.into());
    Some(Filled {
        fill,
        lines: lines.into(),
        whole,
        flat,
    })
}

fn wound_back(points: &[Point]) -> Vec<Point> {
    points.iter().rev().copied().collect()
}

/// The polygon walked the way its area is positive, or the other.
fn wound(points: &[Point], positive: bool) -> Vec<Point> {
    match (area(points) > 0.) == positive {
        true => points.to_vec(),
        false => wound_back(points),
    }
}

/// A polygon of positive area with its edge `by` further out (inwards if negative), round at the corners.
fn moved_out(points: &[Point], by: f32) -> Vec<Point> {
    let mut points = points.to_vec();
    points.dedup_by(|a, b| distance(*a, *b) < 0.02);
    while points.len() > 1 && distance(points[0], points[points.len() - 1]) < 0.02 {
        points.pop();
    }
    let n = points.len();
    let heading = |a: Point, b: Point| (b[1] - a[1]).atan2(b[0] - a[0]);
    let mut out = Vec::with_capacity(n);
    for ix in 0..n {
        let p = points[ix];
        let from = heading(points[(ix + n - 1) % n], p);
        let turn = heading(p, points[(ix + 1) % n]) - from;
        let turn = (turn + PI).rem_euclid(2. * PI) - PI;
        let at = |angle: f32| {
            let (sin, cos) = (angle - PI / 2.).sin_cos();
            [p[0] + by * cos, p[1] + by * sin]
        };
        let steps = (turn.abs() / 0.3).ceil().max(1.) as usize;
        if turn * by >= 0. {
            out.extend((0..=steps).map(|step| at(from + turn * step as f32 / steps as f32)));
        } else {
            out.extend([at(from), p, at(from + turn)]);
        }
    }
    out
}

fn distance(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn extent(points: &[Point]) -> (Point, Point) {
    points
        .iter()
        .fold(([f32::MAX; 2], [f32::MIN; 2]), |(low, high), p| {
            (
                [low[0].min(p[0]), low[1].min(p[1])],
                [high[0].max(p[0]), high[1].max(p[1])],
            )
        })
}

pub(crate) fn area(points: &[Point]) -> f32 {
    edges(points)
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum::<f32>()
        / 2.
}

/// A polygon's edges, the closing one too.
fn edges(points: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    let next = points.iter().cycle().skip(1);
    points.iter().copied().zip(next.copied())
}

/// Whether all of `points` are inside the polygon `around`, or at most `past` outside its edge.
pub(crate) fn within(points: &[Point], around: &[Point], past: f32) -> bool {
    points.iter().all(|p| {
        let inside = edges(around)
            .filter(|(a, b)| {
                (a[1] > p[1]) != (b[1] > p[1])
                    && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
            })
            .count()
            % 2
            == 1;
        inside || edges(around).any(|(a, b)| to_segment(*p, a, b) <= past.max(SAME / 10.))
    })
}

fn to_segment(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let t = match length > 0. {
        true => (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0., 1.),
        false => 0.,
    };
    distance(p, [a[0] + dx * t, a[1] + dy * t])
}

/// Whether two lines cross.
fn crosses(one: &[Point], other: &[Point]) -> bool {
    let side = |a: Point, b: Point, p: Point| {
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
    };
    one.windows(2).any(|ab| {
        other.windows(2).any(|cd| {
            side(ab[0], ab[1], cd[0]) * side(ab[0], ab[1], cd[1]) < 0.
                && side(cd[0], cd[1], ab[0]) * side(cd[0], cd[1], ab[1]) < 0.
        })
    })
}

/// The outline of a line `width` wide along `points`, its ends round.
fn ribbon(points: &[Point], width: f32) -> Vec<Point> {
    let half = width / 2.;
    let mut line: Vec<Point> = Vec::new();
    for p in points {
        if line.last().is_none_or(|last| distance(*last, *p) > 0.02) {
            line.push(*p);
        }
    }
    // Half a circle about `at`, from `angle`, against the clock as the line turns.
    let cap = |at: Point, angle: f32| {
        (0..=8).map(move |step| {
            let (sin, cos) = (angle - PI * step as f32 / 8.).sin_cos();
            [at[0] + half * cos, at[1] + half * sin]
        })
    };
    let (Some(first), Some(last)) = (line.first().copied(), line.last().copied()) else {
        return Vec::new();
    };
    if line.len() == 1 {
        return cap(first, 0.).chain(cap(first, -PI)).collect();
    }
    let heading = |a: Point, b: Point| (b[1] - a[1]).atan2(b[0] - a[0]);
    // Each inner point's offset to the left, along the bisector of its two headings, a sharp corner cut short.
    let offsets: Vec<Point> = line
        .windows(3)
        .map(|abc| {
            let (from, to) = (heading(abc[0], abc[1]), heading(abc[1], abc[2]));
            let turn = (to - from + PI).rem_euclid(2. * PI) - PI;
            let (sin, cos) = (from + turn / 2. + PI / 2.).sin_cos();
            let reach = half / (turn / 2.).cos().max(0.5);
            [cos * reach, sin * reach]
        })
        .collect();
    let side = |sign: f32| {
        let shifted = line[1..line.len() - 1].iter().zip(&offsets);
        shifted
            .map(|(p, by)| [p[0] + by[0] * sign, p[1] + by[1] * sign])
            .collect::<Vec<_>>()
    };
    let start = heading(line[0], line[1]);
    let end = heading(line[line.len() - 2], last);
    side(1.)
        .into_iter()
        .chain(cap(last, end + PI / 2.))
        .chain(side(-1.).into_iter().rev())
        .chain(cap(first, start - PI / 2.))
        .collect()
}

/// A subpath as points close enough to draw.
fn flatten(segs: &[Seg]) -> Vec<Point> {
    const STEPS: usize = 12;
    let mut out: Vec<Point> = Vec::new();
    for seg in segs {
        let from = out.last().copied().unwrap_or_default();
        let steps = (1..=STEPS).map(|step| step as f32 / STEPS as f32);
        match *seg {
            Seg::Move(p) | Seg::Line(p) => out.push(p),
            Seg::Quad([cx, cy, x, y]) => out.extend(steps.map(|t| {
                let u = 1. - t;
                let mix = |a: f32, c: f32, b: f32| u * u * a + 2. * u * t * c + t * t * b;
                [mix(from[0], cx, x), mix(from[1], cy, y)]
            })),
            Seg::Cubic([ax, ay, bx, by, x, y]) => out.extend(steps.map(|t| {
                let u = 1. - t;
                let mix = |p: f32, a: f32, b: f32, q: f32| {
                    u * u * u * p + 3. * u * u * t * a + 3. * u * t * t * b + t * t * t * q
                };
                [mix(from[0], ax, bx, x), mix(from[1], ay, by, y)]
            })),
            Seg::Arc(arc) => {
                if let Some(sweep) = arc_sweep(from, arc) {
                    let steps = (sweep.angle.abs() / std::f32::consts::TAU * 48.)
                        .ceil()
                        .max(2.) as usize;
                    out.extend((1..steps).map(|step| sweep.at(step as f32 / steps as f32)));
                }
                out.push(arc.to);
            }
            Seg::Close => {
                if let Some(first) = out.first().copied() {
                    out.push(first);
                }
            }
        }
    }
    out
}
