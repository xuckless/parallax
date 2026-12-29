//! The way between any two drawings, the app's own included: [`IconMorph`]. Strokes go to strokes, a stroke with no partner
//! splits off or folds into the nearest one, and two drawings too unlike for that cross-fade ([`IconMorph::fades`]). A
//! pair drawn by hand ([`crate::MORPHS`]) wins over this rule.
//!
//! The method: a stroke is a run of cubics measured along its length, two are matched corner to corner and cut where the
//! other has a joint, and the pairs of cubics are mixed. So the ends are the two drawings exactly, a circle stays a circle,
//! a line a line, and a frame is as many curves as the icons have.
//
// Ported from androidx/androidx graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/{Morph,
// PolygonMeasure,FeatureMapping}.kt @ 5086ec67fb0ed9263046241f1efff502af9cf5ba (Copyright 2022 - 2023 The Android Open
// Source Project, Apache-2.0, see third_party/androidx/LICENSE): the measured cubics, the corners mapped nearest first
// without crossing, the cuts at both sides' joints. Changed: open strokes, corners read from the curves.
// From veltman/flubber src/rotate.js and src/order.js @ 0cadadf3eb15cd5b2ec7c45c70601ff88b76a6c3 (Copyright (c) 2017 Noah Veltman, MIT, see
// third_party/flubber/LICENSE): a closed shape starts where the squared distances to the other are least, and pieces are
// paired for the least sum of them. Changed: both directions, windows of a stroke, folds, an assignment in cubic time.

use std::f32::consts::{FRAC_PI_4, PI};

use gpui::FillRule;

use crate::{
    filled::{area, within},
    morph::{MORPHS, is_icon, morph},
    path::{Seg, arc_sweep, subpaths},
    set::Paths,
    style::{GRID, STROKE_AT_GRID},
    svg::{Look, Mark, Marks},
};

type Point = [f32; 2];

/// Points a stroke is compared at, and steps round a closed one its start is tried at.
const SAMPLES: usize = 16;
const STARTS: usize = 48;
/// Points kept along a stroke for the comparison.
const DENSE: usize = 96;
/// Two ends this near are one point: a drawing closed without saying so.
const SAME: f32 = 0.1;
/// More strokes than this on a side are a picture, not an icon: they fade.
const MOST: usize = 40;

fn mix(a: Point, b: Point, t: f32) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

fn apart(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn square(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

fn turned(p: Point, angle: f32) -> Point {
    let (sin, cos) = angle.sin_cos();
    [p[0] * cos - p[1] * sin, p[0] * sin + p[1] * cos]
}

/// The turn from direction `a` to `b`, -PI to PI.
fn angle(a: Point, b: Point) -> f32 {
    (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1])
}

/// Start, two controls, end.
type Cubic = [Point; 4];

fn straight(a: Point, b: Point) -> Cubic {
    [a, mix(a, b, 1. / 3.), mix(a, b, 2. / 3.), b]
}

fn is_straight(c: &Cubic) -> bool {
    let way = [c[3][0] - c[0][0], c[3][1] - c[0][1]];
    let off = |p: Point| (way[0] * (p[1] - c[0][1]) - way[1] * (p[0] - c[0][0])).abs();
    off(c[1]).max(off(c[2])) <= 1e-3 * way[0].hypot(way[1]).max(1e-3)
}

/// The curve's part from `from` to `to` (its own 0 to 1), by blossoming.
fn cut(c: &Cubic, from: f32, to: f32) -> Cubic {
    let at = |u: f32, v: f32, w: f32| {
        let [a, b, c] = [mix(c[0], c[1], u), mix(c[1], c[2], u), mix(c[2], c[3], u)];
        mix(mix(a, b, v), mix(b, c, v), w)
    };
    [
        if from <= 0. {
            c[0]
        } else {
            at(from, from, from)
        },
        at(from, from, to),
        at(from, to, to),
        if to >= 1. { c[3] } else { at(to, to, to) },
    ]
}

/// The lengths along a curve at eighths of its parameter.
fn lengths(c: &Cubic) -> [f32; 9] {
    let mut out = [0.; 9];
    let mut last = c[0];
    for step in 1..9 {
        let t = step as f32 / 8.;
        let u = 1. - t;
        let k = [u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t];
        let p = std::array::from_fn(|axis| (0..4).map(|i| k[i] * c[i][axis]).sum());
        out[step] = out[step - 1] + apart(last, p);
        last = p;
    }
    out
}

/// The curve's parameter where `part` (0 to 1) of its length is behind.
fn parameter(c: &Cubic, part: f32) -> f32 {
    let lengths = lengths(c);
    let want = part.clamp(0., 1.) * lengths[8];
    let step = (1..8).find(|&i| lengths[i] >= want).unwrap_or(8);
    let size = lengths[step] - lengths[step - 1];
    let inside = if size > 0. {
        (want - lengths[step - 1]) / size
    } else {
        part
    };
    (step as f32 - 1. + inside) / 8.
}

/// One stroke, measured: everywhere below, a place on it is the part of its length behind it, 0 to 1 (on a closed one, on
/// past 1 into the next round).
#[derive(Clone, Debug)]
struct Stroke {
    cubics: Vec<Cubic>,
    /// Where each cubic ends; the last at 1.
    ends: Vec<f32>,
    length: f32,
    closed: bool,
    /// Points at even steps.
    dense: Vec<Point>,
    kind: StrokeKind,
}

/// What a stroke is of its drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
enum StrokeKind {
    Line(Look),
    /// The edge of a filled part, or of a hole in one: walked one way round, so that both keep their sides.
    /// `inked`: the drawing's lines run along it too ([`Mark::Rim`]).
    Edge {
        hole: bool,
        inked: bool,
    },
}

impl Stroke {
    fn new(cubics: Vec<Cubic>, closed: bool) -> Self {
        let sizes: Vec<f32> = cubics.iter().map(|c| lengths(c)[8]).collect();
        let length: f32 = sizes.iter().sum();
        let mut stroke = Self {
            cubics: Vec::new(),
            ends: Vec::new(),
            length,
            closed,
            dense: Vec::new(),
            kind: StrokeKind::Line(Look::default()),
        };
        let mut behind = 0.;
        for (cubic, size) in cubics.iter().zip(&sizes) {
            // An empty cubic is no part of the way.
            if *size > 1e-5 * length {
                behind += size;
                stroke.cubics.push(*cubic);
                stroke.ends.push(behind / length);
            }
        }
        if stroke.cubics.is_empty() {
            stroke.cubics.extend(cubics.first());
            stroke.ends.push(1.);
        }
        if let Some(last) = stroke.ends.last_mut() {
            *last = 1.;
        }
        stroke.dense = (0..=DENSE)
            .map(|i| stroke.measure(i as f32 / DENSE as f32))
            .collect();
        stroke
    }

    /// The strokes of a drawing: one for each `Move`.
    fn all(paths: &[Vec<Seg>], marks: Option<&Marks>) -> Vec<Self> {
        let strokes = |path: &Vec<Seg>| -> Vec<Self> {
            subpaths(path)
                .iter()
                .filter_map(|segs| Self::read(segs))
                .collect()
        };
        let inked = marks.is_some_and(|marks| marks.contains(&Mark::Rim));
        let mut out = Vec::new();
        for (ix, path) in paths.iter().enumerate() {
            match marks.and_then(|marks| marks.get(ix)) {
                Some(Mark::Fill(rule)) => out.extend(edges(strokes(path), *rule, inked)),
                Some(Mark::Rim) => {}
                Some(Mark::Line(look)) => {
                    let kind = StrokeKind::Line(*look);
                    out.extend(
                        strokes(path)
                            .into_iter()
                            .map(|stroke| Self { kind, ..stroke }),
                    );
                }
                None => out.extend(strokes(path)),
            }
        }
        out
    }

    fn read(segs: &[Seg]) -> Option<Self> {
        let first = match segs.first()? {
            Seg::Move(p) => *p,
            _ => [0.; 2],
        };
        let mut from = first;
        let mut cubics = Vec::new();
        let mut closed = false;
        for seg in segs {
            let to = match *seg {
                Seg::Move(p) => p,
                Seg::Line(p) => {
                    cubics.push(straight(from, p));
                    p
                }
                Seg::Quad([cx, cy, x, y]) => {
                    let (c, p) = ([cx, cy], [x, y]);
                    cubics.push([from, mix(from, c, 2. / 3.), mix(p, c, 2. / 3.), p]);
                    p
                }
                Seg::Cubic([ax, ay, bx, by, x, y]) => {
                    cubics.push([from, [ax, ay], [bx, by], [x, y]]);
                    [x, y]
                }
                Seg::Arc(arc) => {
                    match arc_sweep(from, arc) {
                        Some(sweep) => cubics.extend(sweep.cubics()),
                        None => cubics.push(straight(from, arc.to)),
                    }
                    if let Some(last) = cubics.last_mut() {
                        last[3] = arc.to;
                    }
                    arc.to
                }
                Seg::Close => {
                    closed = true;
                    if apart(from, first) > 1e-3 {
                        cubics.push(straight(from, first));
                    }
                    first
                }
            };
            from = to;
        }
        let whole = Self::new(cubics, closed);
        let closes = whole.length > 1. && apart(from, first) < SAME;
        (!whole.cubics.is_empty()).then_some(Self {
            closed: closed || closes,
            ..whole
        })
    }

    /// The point at `place`, exactly.
    fn measure(&self, place: f32) -> Point {
        let ix = self
            .ends
            .iter()
            .position(|end| place <= *end)
            .unwrap_or(self.ends.len() - 1);
        let from = if ix == 0 { 0. } else { self.ends[ix - 1] };
        let part = (place - from) / (self.ends[ix] - from).max(1e-9);
        let t = parameter(&self.cubics[ix], part);
        cut(&self.cubics[ix], 0., t)[3]
    }

    /// The point at `place`, near enough to compare.
    fn at(&self, place: f32) -> Point {
        let place = if self.closed {
            place.rem_euclid(1.)
        } else {
            place.clamp(0., 1.)
        } * DENSE as f32;
        let ix = (place as usize).min(DENSE - 1);
        mix(self.dense[ix], self.dense[ix + 1], place - ix as f32)
    }

    /// Its part over `span`, as an open stroke, backwards if asked.
    fn part(&self, span: Span) -> Self {
        Self::new(self.cubics_over(span), false)
    }

    fn cubics_over(&self, span: Span) -> Vec<Cubic> {
        let mut out = between_places(&self.cubics, &self.ends, span.from, span.to);
        if out.is_empty() {
            out.push([self.at(span.from); 4]);
        }
        if span.back {
            out.reverse();
            out.iter_mut().for_each(|cubic| cubic.reverse());
        }
        out
    }

    fn middle(&self) -> Point {
        let sum = self
            .dense
            .iter()
            .fold([0.; 2], |sum, p| [sum[0] + p[0], sum[1] + p[1]]);
        sum.map(|v| v / self.dense.len() as f32)
    }

    /// Its corners inside: where, and which way they turn. A small round corner is one, at its middle.
    fn corners(&self) -> Vec<(f32, f32)> {
        let leaves = |c: &Cubic| {
            c[1..]
                .iter()
                .find(|p| apart(**p, c[0]) > 1e-3)
                .map(|p| [p[0] - c[0][0], p[1] - c[0][1]])
        };
        let comes = |c: &Cubic| {
            let from = c[..3].iter().rev().find(|p| apart(**p, c[3]) > 1e-3);
            from.map(|p| [c[3][0] - p[0], c[3][1] - p[1]])
        };
        let mut out = Vec::new();
        let mut start = 0.;
        for (ix, (cubic, end)) in self.cubics.iter().zip(&self.ends).enumerate() {
            let (Some(out_of), Some(into)) = (leaves(cubic), comes(cubic)) else {
                continue;
            };
            let bend = angle(out_of, into);
            if bend.abs() > PI / 6. && (end - start) * self.length < 4. {
                out.push(((start + end) / 2., bend));
            }
            if let Some(next) = self.cubics.get(ix + 1).and_then(leaves) {
                let bend = angle(into, next);
                if bend.abs() > PI / 8. {
                    out.push((*end, bend));
                }
            }
            start = *end;
        }
        out
    }
}

/// The part from one place to another of `cubics`, each ending at its place in `ends`.
fn between_places(cubics: &[Cubic], ends: &[f32], from: f32, to: f32) -> Vec<Cubic> {
    let mut out = Vec::new();
    for round in 0..2 {
        let mut start = round as f32;
        for (cubic, end) in cubics.iter().zip(ends) {
            let end = round as f32 + end;
            let (from, to) = (from.max(start), to.min(end));
            if to - from > 1e-5 {
                let t = |place: f32| parameter(cubic, (place - start) / (end - start));
                // A joint is a joint: no cut a hair beside it.
                let from = if from - start < 1e-5 { 0. } else { t(from) };
                let to = if end - to < 1e-5 { 1. } else { t(to) };
                out.push(cut(cubic, from, to));
            }
            start = end;
        }
    }
    out
}

/// Curves that go on from each other, as a path.
fn path_of(cubics: &[Cubic]) -> Vec<Seg> {
    let first = cubics.first().map(|c| Seg::Move(c[0]));
    let rest = cubics
        .iter()
        .map(|[_, a, b, p]| Seg::Cubic([a[0], a[1], b[0], b[1], p[0], p[1]]));
    first.into_iter().chain(rest).collect()
}

/// How far past the outline a filled icon's gap may reach, its round end too, and be a hole in it.
const UNDER: f32 = 2.;

/// The edges of a path filled by `rule`, outlines walked one way round and holes the other; those that part nothing are left
/// out.
fn edges(contours: Vec<Stroke>, rule: FillRule, inked: bool) -> Vec<Stroke> {
    // A gap may reach out under the line along its outline.
    let past = if inked { UNDER } else { 0. };
    let way = |stroke: &Stroke| if area(&stroke.dense) < 0. { -1 } else { 1 };
    let seen = |winding: i32| match rule {
        FillRule::EvenOdd => winding % 2 != 0,
        FillRule::NonZero => winding != 0,
    };
    let parts: Vec<Option<bool>> = contours
        .iter()
        .enumerate()
        .map(|(ix, stroke)| {
            let round = contours.iter().enumerate().filter(|(other, around)| {
                *other != ix && within(&stroke.dense, &around.dense, past)
            });
            let outside: i32 = round.map(|(_, around)| way(around)).sum();
            let (out, inside) = (seen(outside), seen(outside + way(stroke)));
            (out != inside).then_some(out)
        })
        .collect();
    let part = |(stroke, hole): (Stroke, Option<bool>)| {
        let hole = hole?;
        let mut cubics = stroke.cubics.clone();
        if let (Some(first), Some(last)) = (cubics.first(), cubics.last())
            && apart(last[3], first[0]) > 1e-3
        {
            cubics.push(straight(last[3], first[0]));
        }
        if (way(&stroke) < 0) != hole {
            cubics.reverse();
            cubics.iter_mut().for_each(|cubic| cubic.reverse());
        }
        Some(Stroke {
            kind: StrokeKind::Edge {
                hole,
                inked: inked && !hole,
            },
            ..Stroke::new(cubics, true)
        })
    };
    contours.into_iter().zip(parts).filter_map(part).collect()
}

/// A part of a stroke, and whether it is walked backwards.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    from: f32,
    to: f32,
    back: bool,
}

const WHOLE: Span = Span {
    from: 0.,
    to: 1.,
    back: false,
};

/// The mean squared way from `span` of `a` to the whole of `b`; past `limit` it stops counting.
fn way(a: &Stroke, span: Span, b: &Stroke, limit: f32) -> f32 {
    let mut sum = 0.;
    for i in 0..=SAMPLES {
        let part = i as f32 / SAMPLES as f32;
        let on = if span.back { 1. - part } else { part };
        sum += square(a.at(span.from + (span.to - span.from) * on), b.at(part));
        if sum > limit * (SAMPLES + 1) as f32 {
            break;
        }
    }
    sum / (SAMPLES + 1) as f32
}

/// The span of `a`, `size` long, that lies nearest the whole of `b`, and its cost.
fn nearest_span(a: &Stroke, size: f32, b: &Stroke) -> (Span, f32) {
    let (starts, room) = if a.closed {
        (STARTS, 1.)
    } else {
        (((1. - size) * STARTS as f32).ceil() as usize + 1, 1. - size)
    };
    let mut best = (WHOLE, f32::MAX);
    for i in 0..starts {
        let from = room * i as f32
            / if a.closed {
                starts
            } else {
                (starts - 1).max(1)
            } as f32;
        for back in [false, true] {
            if back && matches!(b.kind, StrokeKind::Edge { .. }) {
                continue;
            }
            let span = Span {
                from,
                to: from + size,
                back,
            };
            let cost = way(a, span, b, best.1);
            if cost < best.1 {
                best = (span, cost);
            }
        }
    }
    best
}

/// How the whole of `a` goes to the whole of `b`: the span each is walked over, and the cost.
fn whole(a: &Stroke, b: &Stroke) -> (Span, Span, f32) {
    match (a.closed, b.closed) {
        (false, true) => {
            let (span, cost) = nearest_span(b, 1., a);
            (WHOLE, span, cost)
        }
        _ => {
            let (span, cost) = nearest_span(a, 1., b);
            (span, WHOLE, cost)
        }
    }
}

/// How a stroke with no partner comes out of, or goes into, one of the other drawing's.
#[derive(Clone, Copy, Debug)]
struct Fold {
    host: usize,
    /// The part of the host it lies on; an empty one is a point it grows from.
    span: Span,
    cost: f32,
}

impl Fold {
    /// Whether it is a piece of its host, not the whole or a point.
    fn piece(&self) -> bool {
        self.span.to > self.span.from && self.cost < LIES
    }
}

/// The cheapest fold of `stroke` into one of `hosts`.
fn fold(stroke: &Stroke, hosts: &[Stroke]) -> Fold {
    let mut best = Fold {
        host: 0,
        span: WHOLE,
        cost: f32::MAX,
    };
    let points: Vec<Point> = (0..=SAMPLES)
        .map(|s| stroke.at(s as f32 / SAMPLES as f32))
        .collect();
    let middle = points
        .iter()
        .fold([0.; 2], |sum, p| [sum[0] + p[0], sum[1] + p[1]])
        .map(|v| v / points.len() as f32);
    let spread = points.iter().map(|p| square(*p, middle)).sum::<f32>() / points.len() as f32;
    // With no stroke of its kind to go into it goes into its own middle.
    if hosts.is_empty() {
        best.cost = GROWING * spread;
    }
    for (host, on) in hosts.iter().enumerate() {
        // A piece of it, or, for one outline out of another, all of it. An edge has no pieces: they would not close.
        let edge = matches!(stroke.kind, StrokeKind::Edge { .. });
        let (span, cost) = nearest_span(on, (stroke.length / on.length.max(1e-3)).min(1.), stroke);
        if !edge && cost < LIES && cost < best.cost {
            best = Fold { host, span, cost };
        }
        if stroke.closed && on.closed {
            let (span, cost) = nearest_span(on, 1., stroke);
            if GROWING * cost < best.cost {
                best = Fold {
                    host,
                    span,
                    cost: GROWING * cost,
                };
            }
        }
        // From a point the two share it grows along its own line; from one beside it, it has to travel too.
        for i in 0..=STARTS {
            let from = i as f32 / STARTS as f32;
            let p = on.at(from);
            let grown = GROWING * (spread + square(p, middle));
            if grown >= best.cost {
                continue;
            }
            let cost = grown + REACH * points.iter().map(|q| apart(p, *q)).fold(f32::MAX, f32::min);
            if cost < best.cost {
                best = Fold {
                    host,
                    span: Span {
                        from,
                        to: from,
                        back: false,
                    },
                    cost,
                };
            }
        }
    }
    best
}

/// What growing from a point costs of what moving as far would: a line drawn on reads better than one that flies in.
const GROWING: f32 = 0.25;
/// What moving a stroke as it is costs of what changing its shape as far would.
const MOVING: f32 = 0.35;
/// What each unit costs between a stroke and the host it comes from.
const REACH: f32 = 2.;
/// What each unit of length costs that has no partner: the long strokes find theirs first.
const SPARE: f32 = 0.3;

/// Pairs rows with columns for the least sum (the Hungarian method, Kuhn and Munkres): each row's column.
fn assign(cost: &[Vec<f32>]) -> Vec<usize> {
    let n = cost.len();
    let (mut u, mut v) = (vec![0f32; n + 1], vec![0f32; n + 1]);
    // Column j (from 1) belongs to row p[j]; 0 is none.
    let (mut p, mut way) = (vec![0usize; n + 1], vec![0usize; n + 1]);
    for row in 1..=n {
        p[0] = row;
        let mut at = 0;
        let mut least = vec![f32::MAX; n + 1];
        let mut used = vec![false; n + 1];
        while p[at] != 0 {
            used[at] = true;
            let (mut delta, mut next) = (f32::MAX, 0);
            for j in (1..=n).filter(|j| !used[*j]) {
                let now = cost[p[at] - 1][j - 1] - u[p[at]] - v[j];
                if now < least[j] {
                    (least[j], way[j]) = (now, at);
                }
                if least[j] < delta {
                    (delta, next) = (least[j], j);
                }
            }
            for j in 0..=n {
                if used[j] {
                    u[p[j]] += delta;
                    v[j] -= delta;
                } else {
                    least[j] -= delta;
                }
            }
            at = next;
        }
        while at != 0 {
            p[at] = p[way[at]];
            at = way[at];
        }
    }
    let mut columns = vec![0; n];
    (1..=n).for_each(|j| columns[p[j] - 1] = j - 1);
    columns
}

/// Which stroke goes where, the drawings as they stand.
struct Plan {
    pairs: Vec<(usize, usize)>,
    /// The strokes of `a` with no partner fold into `b`; those of `b` split off `a`.
    leaving: Vec<(usize, Fold)>,
    coming: Vec<(usize, Fold)>,
    cost: f32,
}

fn plan(a: &[Stroke], b: &[Stroke]) -> Plan {
    let leaving: Vec<Fold> = a.iter().map(|stroke| fold(stroke, b)).collect();
    let coming: Vec<Fold> = b.iter().map(|stroke| fold(stroke, a)).collect();
    let pair = |a: &Stroke, b: &Stroke| {
        let (short, long) = if a.length < b.length { (a, b) } else { (b, a) };
        let part = nearest_span(long, (short.length / long.length.max(1e-3)).min(1.), short).1;
        let part = if part < LIES && !matches!(a.kind, StrokeKind::Edge { .. }) {
            part + SPARE * (long.length - short.length)
        } else {
            f32::MAX
        };
        // Moving as it is reads better than changing: a knob slides over, it does not go and come.
        let moved = (1. - MOVING) * square(a.middle(), b.middle());
        (whole(a, b).2 - moved).max(0.).min(part)
    };
    // Partners, or a fold for each: a square table with a row and a column for "nobody".
    let n = a.len() + b.len();
    let cost: Vec<Vec<f32>> = (0..n)
        .map(|i| {
            let column = |j: usize| match (a.get(i), b.get(j)) {
                (Some(a), Some(b)) => pair(a, b),
                (Some(a), None) => leaving[i].cost + SPARE * a.length,
                (None, Some(b)) => coming[j].cost + SPARE * b.length,
                (None, None) => 0.,
            };
            (0..n).map(column).collect()
        })
        .collect();
    let columns = assign(&cost);
    let mut plan = Plan {
        pairs: Vec::new(),
        leaving: Vec::new(),
        coming: Vec::new(),
        cost: 0.,
    };
    for (i, &j) in columns.iter().enumerate() {
        plan.cost += cost[i][j];
        match (i < a.len(), j < b.len()) {
            (true, true) => plan.pairs.push((i, j)),
            (true, false) => plan.leaving.push((i, leaving[i])),
            (false, true) => plan.coming.push((j, coming[j])),
            (false, false) => {}
        }
    }
    plan
}

/// One stroke on its way: cubic by cubic, in a frame that turns if that keeps it whole.
#[derive(Clone, Debug)]
struct Track {
    from: Vec<Cubic>,
    to: Vec<Cubic>,
    closed: bool,
    turn: Turn,
}

/// The frame a track is mixed in: its middle goes from `from` to `to` while it turns by `angle`.
#[derive(Clone, Copy, Debug)]
struct Turn {
    angle: f32,
    from: Point,
    to: Point,
}

const STILL: Turn = Turn {
    angle: 0.,
    from: [0.; 2],
    to: [0.; 2],
};

impl Track {
    /// The way from `a` to `b`, both cut open and walked alike.
    fn new(a: &Stroke, b: &Stroke, knots: &[(f32, f32)], closed: bool, turn: Turn) -> Self {
        let across = |place: f32, back: bool| {
            let pick = |k: &(f32, f32)| if back { (k.1, k.0) } else { *k };
            let ix = knots
                .windows(2)
                .position(|k| place <= pick(&k[1]).0)
                .unwrap_or(knots.len() - 2);
            let ((x0, y0), (x1, y1)) = (pick(&knots[ix]), pick(&knots[ix + 1]));
            y0 + (y1 - y0) * ((place - x0) / (x1 - x0).max(1e-6)).clamp(0., 1.)
        };
        // Cut each where the other has a joint; two joints next to each other are one.
        let mut cuts: Vec<(f32, f32, bool)> = a
            .ends
            .iter()
            .map(|end| (*end, across(*end, false), true))
            .collect();
        for end in &b.ends {
            let back = across(*end, true);
            let near = cuts
                .iter_mut()
                .filter(|c| c.2 && (c.0 - back).abs() < 0.02 && (c.1 - end).abs() < 0.02);
            match near.min_by(|x, y| (x.0 - back).abs().total_cmp(&(y.0 - back).abs())) {
                Some(cut) => (cut.1, cut.2) = (*end, false),
                None => cuts.push((back, *end, false)),
            }
        }
        cuts.sort_by(|x, y| (x.0 + x.1).total_cmp(&(y.0 + y.1)));
        let (mut from, mut to) = (Vec::new(), Vec::new());
        let mut last = (0., 0.);
        for (x, y, _) in cuts {
            let (x, y) = (x.max(last.0), y.max(last.1));
            if x - last.0 > 1e-5 || y - last.1 > 1e-5 {
                let mut one = a.cubics_over(Span {
                    from: last.0,
                    to: x,
                    back: false,
                });
                let mut other = b.cubics_over(Span {
                    from: last.1,
                    to: y,
                    back: false,
                });
                // A sliver may hold a joint on one side: its cubics share the other's one.
                let most = one.len().max(other.len());
                for side in [&mut one, &mut other] {
                    while side.len() < most {
                        let last = side.pop().unwrap_or([[0.; 2]; 4]);
                        side.extend([cut(&last, 0., 0.5), cut(&last, 0.5, 1.)]);
                    }
                }
                from.append(&mut one);
                to.append(&mut other);
            }
            last = (x, y);
        }
        for side in [&mut from, &mut to] {
            for ix in 1..side.len() {
                side[ix][0] = side[ix - 1][3];
            }
        }
        from.iter_mut()
            .flatten()
            .for_each(|p| *p = [p[0] - turn.from[0], p[1] - turn.from[1]]);
        to.iter_mut()
            .flatten()
            .for_each(|p| *p = turned([p[0] - turn.to[0], p[1] - turn.to[1]], -turn.angle));
        Self {
            from,
            to,
            closed,
            turn,
        }
    }

    fn cubics(&self, t: f32) -> impl Iterator<Item = (Cubic, bool)> + '_ {
        let middle = mix(self.turn.from, self.turn.to, t);
        let (sin, cos) = (self.turn.angle * t).sin_cos();
        self.from.iter().zip(&self.to).map(move |(a, b)| {
            let at = |ix: usize| {
                let p = mix(a[ix], b[ix], t);
                [
                    middle[0] + p[0] * cos - p[1] * sin,
                    middle[1] + p[0] * sin + p[1] * cos,
                ]
            };
            (std::array::from_fn(at), is_straight(a) && is_straight(b))
        })
    }

    fn segs(&self, t: f32) -> Vec<Seg> {
        let mut out = Vec::with_capacity(self.from.len() + 2);
        for (cubic, line) in self.cubics(t) {
            if out.is_empty() {
                out.push(Seg::Move(cubic[0]));
            }
            out.push(match line {
                true => Seg::Line(cubic[3]),
                false => Seg::Cubic([
                    cubic[1][0],
                    cubic[1][1],
                    cubic[2][0],
                    cubic[2][1],
                    cubic[3][0],
                    cubic[3][1],
                ]),
            });
        }
        if self.closed {
            out.push(Seg::Close);
        }
        out
    }

    fn length(&self, t: f32) -> f32 {
        self.cubics(t).map(|(cubic, _)| lengths(&cubic)[8]).sum()
    }
}

/// Which places on `a` and `b` belong together: their ends, and their corners, nearest first, none crossing.
fn knots(a: &Stroke, b: &Stroke) -> Vec<(f32, f32)> {
    let mut knots = vec![(0., 0.), (1., 1.)];
    let mut near: Vec<(f32, f32, f32)> = Vec::new();
    let others = b.corners();
    for (x, bend) in a.corners() {
        for (y, other) in &others {
            if bend.signum() == other.signum() && (x - y).abs() < 0.25 {
                near.push((square(a.at(x), b.at(*y)), x, *y));
            }
        }
    }
    near.sort_by(|x, y| x.0.total_cmp(&y.0));
    for (_, x, y) in near {
        let ix = knots
            .iter()
            .position(|k| k.0 >= x)
            .unwrap_or(knots.len() - 1);
        let (before, after) = (knots[ix.max(1) - 1], knots[ix]);
        if before.0 + 0.01 < x && x + 0.01 < after.0 && before.1 + 0.01 < y && y + 0.01 < after.1 {
            knots.insert(ix, (x, y));
        }
    }
    knots
}

/// What a corner with no partner costs, for each quarter turn it bends, in square units; and a bend that differs by one.
const SMOOTHED: f32 = 10.;
const BENT: f32 = 6.;

/// The way of one closed edge to another, corner to corner and evenly between them: of all the ways to pair their corners in
/// order, the one of least cost. With fewer than two pairs it is even all the way round, from `nearest` on `a` and `b`.
fn corner_track(a: &Stroke, b: &Stroke, nearest: (f32, f32)) -> Track {
    let quarter = PI / 2.;
    let read = |stroke: &Stroke| -> Vec<(f32, f32, Point)> {
        let middle = middle_of(std::slice::from_ref(stroke));
        let mut corners: Vec<(f32, f32)> = Vec::new();
        for (place, bend) in stroke.corners() {
            match corners.last_mut() {
                // A round corner in two curves is one.
                Some(last) if (place - last.0) * stroke.length < 2. && last.1 * bend > 0. => {
                    *last = ((last.0 + place) / 2., last.1 + bend);
                }
                _ => corners.push((place, bend)),
            }
        }
        let corner = |(place, bend): (f32, f32)| {
            let p = stroke.at(place);
            (place, bend / quarter, [p[0] - middle[0], p[1] - middle[1]])
        };
        corners.into_iter().map(corner).collect()
    };
    let (ours, theirs) = (read(a), read(b));
    let (n, m) = (ours.len(), theirs.len());
    let pair = |i: usize, j: usize| {
        let (a, b) = (&ours[i % n], &theirs[j % m]);
        match a.1 * b.1 > 0. {
            true => square(a.2, b.2) + BENT * (a.1 - b.1).powi(2),
            false => f32::MAX,
        }
    };
    let alone = |corner: &(f32, f32, Point)| SMOOTHED * corner.1.abs();
    let mut best: (f32, Vec<(usize, usize)>) = (f32::MAX, Vec::new());
    for (i0, j0) in (0..n).flat_map(|i| (0..m).map(move |j| (i, j))) {
        let first = pair(i0, j0);
        if first >= best.0 {
            continue;
        }
        // cost[i][j]: the least for the corners from i and j on, counted from the first pair.
        let mut cost = vec![vec![0f32; m + 1]; n + 1];
        for i in (1..=n).rev() {
            for j in (1..=m).rev() {
                let skip_a = (i < n).then(|| cost[i + 1][j] + alone(&ours[(i0 + i) % n]));
                let skip_b = (j < m).then(|| cost[i][j + 1] + alone(&theirs[(j0 + j) % m]));
                let both = (i < n && j < m).then(|| cost[i + 1][j + 1] + pair(i0 + i, j0 + j));
                let ways = [skip_a, skip_b, both].into_iter().flatten();
                let least = ways.fold(f32::MAX, f32::min);
                cost[i][j] = if i == n && j == m { 0. } else { least };
            }
        }
        if first + cost[1][1] >= best.0 {
            continue;
        }
        let mut pairs = vec![(i0, j0)];
        let (mut i, mut j) = (1, 1);
        while i < n && j < m {
            let here = cost[i][j];
            if here == cost[i + 1][j + 1] + pair(i0 + i, j0 + j) {
                pairs.push(((i0 + i) % n, (j0 + j) % m));
                (i, j) = (i + 1, j + 1);
            } else if here == cost[i + 1][j] + alone(&ours[(i0 + i) % n]) {
                i += 1;
            } else {
                j += 1;
            }
        }
        best = (first + cost[1][1], pairs);
    }
    // One pair says nothing of the rest: it could turn the whole by half.
    let pairs = if best.1.len() < 2 { &[][..] } else { &best.1 };
    let (x, y) = pairs
        .first()
        .map_or(nearest, |(i, j)| (ours[*i].0, theirs[*j].0));
    let from = |start: f32, place: f32| (place - start).rem_euclid(1.);
    let mut knots = vec![(0., 0.)];
    let rest = pairs.iter().skip(1);
    knots.extend(rest.map(|(i, j)| (from(x, ours[*i].0), from(y, theirs[*j].0))));
    knots.push((1., 1.));
    let round = |stroke: &Stroke, start: f32| {
        stroke.part(Span {
            from: start,
            to: start + 1.,
            back: false,
        })
    };
    Track::new(&round(a, x), &round(b, y), &knots, true, STILL)
}

/// A track and what it is of each drawing.
#[derive(Clone, Debug)]
struct Moving {
    track: Track,
    from: StrokeKind,
    to: StrokeKind,
}

/// A drawing and the same one crossed out: the slash is drawn from its upper end, and each part the other lacks goes as
/// the tip passes, from where it is reached first outwards.
#[derive(Clone, Debug)]
struct Crossed {
    slash: Stroke,
    /// The strokes of the whole drawing, and those of the crossed one where it has more.
    lines: Vec<Cut>,
    /// How far the tip has gone when all has changed: the slash's length, or more for a part far beside it.
    way: f32,
}

/// A line that loses its gaps, or, if it is of the crossed drawing alone, comes in them.
#[derive(Clone, Debug)]
struct Cut {
    /// Its curves, joined at each gap's ends too; and where they lie when crossed out.
    from: Vec<Cubic>,
    to: Vec<Cubic>,
    ends: Vec<f32>,
    length: f32,
    closed: bool,
    look: Look,
    gaps: Vec<Vec<Passed>>,
    comes: bool,
}

/// A place in a gap, and how far the tip has gone when it changes.
#[derive(Clone, Copy, Debug)]
struct Passed {
    place: f32,
    at: f32,
}

/// How far a line of the crossed drawing may lie from the whole one's and be the same line.
const BESIDE: f32 = 1.;
/// The length below which the slash is thinner than its width.
const DOT: f32 = 2.;
/// How much faster than the tip a gap opens, each way.
const OPENING: f32 = 2.;
/// No gap and no piece is shorter, in units.
const CRUMB: f32 = 0.75;
/// The least length of a slash; and of one through the whole drawing, which may have gaps, and this part of the drawing's
/// length that is new besides. (A short one with either is an arrow, a cross, a percent sign.)
const SLASH: f32 = 6.;
const THROUGH: f32 = 20.;
const OWN: f32 = 0.2;
/// How much of the whole drawing the crossed one keeps at least.
const KEPT: f32 = 0.4;

impl Crossed {
    /// How `whole` is crossed out into `crossed`; None unless that is the same drawing with one slash.
    fn out(whole: &[Stroke], crossed: &[Stroke]) -> Option<Self> {
        let look = |stroke: &Stroke| match stroke.kind {
            StrokeKind::Line(look) => Some(look),
            StrokeKind::Edge { .. } => None,
        };
        let is_slash = |stroke: &Stroke| {
            let (a, b) = (stroke.at(0.), stroke.at(1.));
            let (x, y) = ((b[0] - a[0]).abs(), (b[1] - a[1]).abs());
            let straight = stroke.length < 1.001 * apart(a, b);
            straight && stroke.length >= SLASH && x.min(y) > 0.4 * x.max(y)
        };
        let new = |stroke: &Stroke| !gaps(stroke, whole).is_empty();
        let mut slashes = crossed
            .iter()
            .enumerate()
            .filter(|(_, stroke)| is_slash(stroke) && new(stroke));
        let (Some((ix, slash)), None) = (slashes.next(), slashes.next()) else {
            return None;
        };
        if whole.iter().chain(crossed).any(|s| look(s).is_none()) {
            return None;
        }
        let rest: Vec<Stroke> = [&crossed[..ix], &crossed[ix + 1..]].concat();
        let (from, to) = (slash.at(0.), slash.at(1.));
        let back = (to[1], to[0]) < (from[1], from[0]);
        let slash = Stroke {
            kind: slash.kind,
            ..slash.part(Span { back, ..WHOLE })
        };
        let start = slash.at(0.);
        let along = {
            let end = slash.at(1.);
            [
                (end[0] - start[0]) / slash.length,
                (end[1] - start[1]) / slash.length,
            ]
        };
        let passed = |p: Point| {
            let p = [p[0] - start[0], p[1] - start[1]];
            let across = (along[0] * p[1] - along[1] * p[0]).abs();
            (along[0] * p[0] + along[1] * p[1]).max(0.) + across
        };
        let missing = |strokes: &[Stroke], other: &[Stroke]| -> Vec<Vec<(f32, f32)>> {
            strokes.iter().map(|stroke| gaps(stroke, other)).collect()
        };
        let long = |strokes: &[Stroke]| strokes.iter().map(|s| s.length).sum::<f32>();
        let lost = |strokes: &[Stroke], gaps: &[Vec<(f32, f32)>]| -> f32 {
            let size = |(stroke, gaps): (&Stroke, &Vec<(f32, f32)>)| {
                stroke.length * gaps.iter().map(|gap| gap.1 - gap.0).sum::<f32>()
            };
            strokes.iter().zip(gaps).map(size).sum()
        };
        let (going, coming) = (missing(whole, &rest), missing(&rest, whole));
        let (gone, new) = (lost(whole, &going), lost(&rest, &coming));
        let changed = match slash.length < THROUGH {
            true => gone + new > 0.,
            false => gone > (1. - KEPT) * long(whole) || new > OWN * long(whole),
        };
        if changed {
            return None;
        }
        let cut = |stroke: &Stroke, gaps: &[(f32, f32)], other: &[Stroke], comes: bool| {
            Cut::new(
                stroke,
                look(stroke).unwrap_or_default(),
                gaps,
                other,
                comes,
                passed,
            )
        };
        let going = whole.iter().zip(&going);
        let coming = rest
            .iter()
            .zip(&coming)
            .filter(|(_, gaps)| !gaps.is_empty());
        let lines: Vec<Cut> = going
            .map(|(stroke, gaps)| cut(stroke, gaps, &rest, false))
            .chain(coming.map(|(stroke, gaps)| cut(stroke, gaps, &[], true)))
            .collect();
        let last = lines.iter().flat_map(|line| line.gaps.iter().flatten());
        let way = last.map(|passed| passed.at).fold(slash.length, f32::max);
        Some(Self { slash, lines, way })
    }

    fn at(&self, t: f32, stroke: f32) -> Vec<(Vec<Seg>, Look)> {
        let t = t.clamp(0., 1.);
        let tip = t * self.way;
        let mut out = Vec::new();
        for line in &self.lines {
            line.at(t, tip, &mut out);
        }
        let part = (tip / self.slash.length).min(1.);
        if let StrokeKind::Line(mut look) = self.slash.kind
            && part > 0.
        {
            // It comes from nothing: a line this short is a dot as large as its width.
            let thin = part * self.slash.length / DOT;
            if thin < 1. {
                look.width = Some(look.width.unwrap_or(stroke) * thin);
            }
            let drawn = self.slash.cubics_over(Span { to: part, ..WHOLE });
            out.push((path_of(&drawn), look));
        }
        out
    }
}

impl Cut {
    fn new(
        stroke: &Stroke,
        look: Look,
        gaps: &[(f32, f32)],
        other: &[Stroke],
        comes: bool,
        passed: impl Fn(Point) -> f32,
    ) -> Self {
        let mut ends = stroke.ends.clone();
        for place in gaps.iter().flat_map(|gap| [gap.0, gap.1]) {
            let place = if place > 1. { place - 1. } else { place };
            if place > 1e-4 && ends.iter().all(|end| (end - place).abs() > 1e-4) {
                ends.push(place);
            }
        }
        ends.sort_by(f32::total_cmp);
        let joints: Vec<f32> = std::iter::once(0.).chain(ends.iter().copied()).collect();
        let inside = |place: f32| {
            gaps.iter().any(|gap| {
                let within = |place: f32| gap.0 + 1e-3 < place && place < gap.1 - 1e-3;
                within(place) || within(place + 1.)
            })
        };
        let moved = |place: f32| {
            let p = stroke.measure(place);
            let there = (!inside(place)).then(|| lies_on(p, heading(stroke, place), other));
            let there = there.flatten().unwrap_or(p);
            [there[0] - p[0], there[1] - p[1]]
        };
        let (mut from, mut to) = (Vec::new(), Vec::new());
        for joint in joints.windows(2) {
            let parts = stroke.cubics_over(Span {
                from: joint[0],
                to: joint[1],
                back: false,
            });
            let cubic = parts.first().copied().unwrap_or([stroke.at(joint[0]); 4]);
            let (start, end) = (moved(joint[0]), moved(joint[1]));
            let by = [start, start, end, end];
            from.push(cubic);
            to.push(std::array::from_fn(|ix| {
                [cubic[ix][0] + by[ix][0], cubic[ix][1] + by[ix][1]]
            }));
        }
        // Each gap opens from where the tip reaches it first, along the line: no crumb is left behind in it.
        let gap = |(from, to): &(f32, f32)| {
            let steps = 0..=SAMPLES;
            let places = steps.map(|step| from + (to - from) * step as f32 / SAMPLES as f32);
            let places: Vec<f32> = places.collect();
            let reached = places
                .iter()
                .map(|place| (passed(stroke.at(*place)), *place))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let (tip, start) = reached.unwrap_or_default();
            let opens = |place: f32| Passed {
                place,
                at: tip + (place - start).abs() * stroke.length / OPENING,
            };
            places.into_iter().map(opens).collect()
        };
        Self {
            from,
            to,
            ends,
            length: stroke.length,
            closed: stroke.closed,
            look,
            gaps: gaps.iter().map(gap).collect(),
            comes,
        }
    }

    /// Its pieces when the tip has gone as far as `tip`.
    fn at(&self, t: f32, tip: f32, out: &mut Vec<(Vec<Seg>, Look)>) {
        let mut open: Vec<(f32, f32)> = Vec::new();
        for two in self.gaps.iter().flat_map(|gap| gap.windows(2)) {
            let (a, b) = (two[0], two[1]);
            if a.at.min(b.at) >= tip {
                continue;
            }
            let part = ((tip - a.at) / (b.at - a.at)).clamp(0., 1.);
            let middle = a.place + (b.place - a.place) * part;
            let (from, to) = match (a.at < tip, b.at < tip) {
                (true, true) => (a.place, b.place),
                (true, false) => (a.place, middle),
                _ => (middle, b.place),
            };
            match open.last_mut() {
                Some(last) if from - last.1 < 1e-5 => last.1 = to,
                _ => open.push((from, to)),
            }
        }
        let mix_all = || -> Vec<Cubic> {
            let both = self.from.iter().zip(&self.to);
            both.map(|(a, b)| std::array::from_fn(|ix| mix(a[ix], b[ix], t)))
                .collect()
        };
        let runs: Vec<(f32, f32)> = match (open.first(), open.last()) {
            _ if self.comes => open,
            (Some(first), Some(last)) => {
                let between = open.windows(2).map(|two| (two[0].1, two[1].0));
                match self.closed {
                    true => between.chain([(last.1, first.0 + 1.)]).collect(),
                    false => {
                        let (start, end) = ((0., first.0), (last.1, 1.));
                        std::iter::once(start).chain(between).chain([end]).collect()
                    }
                }
            }
            _ => {
                let mut path = path_of(&mix_all());
                if self.closed {
                    path.push(Seg::Close);
                }
                return out.push((path, self.look));
            }
        };
        let cubics = mix_all();
        for (from, to) in runs {
            // The last of a piece would be a dot under its round ends.
            if (to - from) * self.length > SAME {
                let piece = between_places(&cubics, &self.ends, from, to);
                out.push((path_of(&piece), self.look));
            }
        }
    }
}

/// The way `stroke` runs at `place`.
fn heading(stroke: &Stroke, place: f32) -> Point {
    let step = 0.1 / stroke.length.max(0.1);
    let (a, b) = (stroke.at(place - step), stroke.at(place + step));
    [b[0] - a[0], b[1] - a[1]]
}

/// The nearest point to `p` on a line that runs along `heading` there; None if there is none beside it.
fn lies_on(p: Point, heading: Point, strokes: &[Stroke]) -> Option<Point> {
    let mut best: Option<(f32, Point)> = None;
    for stroke in strokes {
        let mut near = (f32::MAX, p, false);
        for (ix, two) in stroke.dense.windows(2).enumerate() {
            let way = [two[1][0] - two[0][0], two[1][1] - two[0][1]];
            let long = (way[0] * way[0] + way[1] * way[1]).max(1e-12);
            let part = ((p[0] - two[0][0]) * way[0] + (p[1] - two[0][1]) * way[1]) / long;
            let on = mix(two[0], two[1], part.clamp(0., 1.));
            let off = square(p, on);
            if off < near.0 {
                let past = !stroke.closed
                    && ((ix == 0 && part < 0.) || (ix + 1 == DENSE && part > 1.))
                    && (part - part.clamp(0., 1.)).abs() * long.sqrt() > SAME;
                let across = (way[0] * heading[1] - way[1] * heading[0]).abs();
                let along = (way[0] * heading[0] + way[1] * heading[1]).abs();
                near = (off, on, !past && across <= 1.2 * along + 1e-6);
            }
        }
        if near.2 && near.0 < BESIDE * BESIDE && best.is_none_or(|best| near.0 < best.0) {
            best = Some((near.0, near.1));
        }
    }
    best.map(|best| best.1)
}

/// The parts of `stroke` that no line of `others` lies on, as places; one of a closed stroke may go past 1.
fn gaps(stroke: &Stroke, others: &[Stroke]) -> Vec<(f32, f32)> {
    let lies = |place: f32| lies_on(stroke.at(place), heading(stroke, place), others).is_some();
    let steps = (2. * stroke.length).ceil().max(8.) as usize;
    let at = |step: usize| step as f32 / steps as f32;
    let there: Vec<bool> = (0..=steps).map(|step| lies(at(step))).collect();
    if there.iter().all(|there| !there) {
        return vec![(0., 1.)];
    }
    // Where it changes, to a hair.
    let edge = |step: usize| {
        let (mut from, mut to) = (at(step), at(step + 1));
        for _ in 0..8 {
            let middle = (from + to) / 2.;
            if lies(middle) == there[step] {
                from = middle;
            } else {
                to = middle;
            }
        }
        (from + to) / 2.
    };
    let mut out: Vec<(f32, f32)> = Vec::new();
    let mut from = (!there[0]).then_some(0.);
    for step in 0..steps {
        if there[step] != there[step + 1] {
            let place = edge(step);
            match from.take() {
                Some(from) => out.push((from, place)),
                None => from = Some(place),
            }
        }
    }
    if let Some(from) = from {
        out.push((from, 1.));
    }
    // One gap over a closed stroke's joint is one gap.
    if stroke.closed && out.len() > 1 && out[0].0 == 0. && out[out.len() - 1].1 == 1. {
        let first = out.remove(0);
        if let Some(last) = out.last_mut() {
            last.1 = 1. + first.1;
        }
    }
    let crumb = CRUMB / stroke.length.max(1e-3);
    out.retain(|gap| gap.1 - gap.0 > crumb);
    let mut joined: Vec<(f32, f32)> = Vec::new();
    for mut gap in out {
        if !stroke.closed {
            gap.0 = if gap.0 < crumb { 0. } else { gap.0 };
            gap.1 = if 1. - gap.1 < crumb { 1. } else { gap.1 };
        }
        match joined.last_mut() {
            Some(last) if gap.0 - last.1 < crumb => last.1 = gap.1,
            _ => joined.push(gap),
        }
    }
    joined
}

/// Any two drawings, matched once; [`IconMorph::at`] draws the way between them.
#[derive(Clone, Debug)]
pub struct IconMorph(Kind);

#[derive(Clone, Debug)]
enum Kind {
    /// A pair drawn by hand on one skeleton.
    Drawn([Paths; 2]),
    /// Lines, in the icon's style.
    Lines(Vec<Track>),
    /// Lines of their own look, and filled parts.
    Marked(Vec<Moving>),
    /// The one is taken back along its lines while the other is drawn along its own.
    Drawing([Vec<Stroke>; 2]),
    /// The same drawing with a slash through it, or, if true, the way back from it.
    Crossed(Crossed, bool),
    /// Too unlike: one fades into the other.
    Fades([Paths; 2]),
}

/// Pairs that are drawn, not mixed: work that is done writes its tick. To add one, add a row (either way round).
const DRAWN: &[(&str, &str)] = &[("loader", "check"), ("loader-circle", "check")];
/// By when the one is gone, and from when the other is drawn.
const TAKEN: f32 = 0.6;
const BEGUN: f32 = 0.3;

/// `strokes` with `part` (0 to 1) of each line still there: it goes from the end nearer the middle, and comes from the
/// left as a hand writes.
fn drawn(strokes: &[Stroke], part: f32, coming: bool) -> impl Iterator<Item = Vec<Seg>> + '_ {
    let part = part.clamp(0., 1.);
    let strokes = strokes.iter().filter(move |_| part > 0.01);
    strokes.map(move |stroke| {
        let (start, end) = (stroke.at(0.), stroke.at(1.));
        let middle = [GRID / 2.; 2];
        let keeps_start = match coming {
            true => start[0] <= end[0],
            false => apart(start, middle) > apart(end, middle) + SAME,
        };
        let (from, to) = if keeps_start {
            (0., part)
        } else {
            (1. - part, 1.)
        };
        let cubics = stroke.cubics_over(Span {
            from,
            to,
            back: false,
        });
        path_of(&cubics)
    })
}

/// The cost past which the middle of a morph reads as a tangle, not as either icon: found by eye over a sheet of 85 pairs
/// (a link to a broken one costs 87 and reads; a bin to a cross 93, a cart to a tick 116).
const TANGLE: f32 = 90.;

impl IconMorph {
    /// Matches the drawing `a` with `b`, lines on the 24 grid: by hand if [`MORPHS`] has them, else stroke by stroke.
    pub fn between(a: &[Vec<Seg>], b: &[Vec<Seg>]) -> Self {
        Self::between_marked((a, None), (b, None))
    }

    /// [`Self::between`] for drawings whose paths are painted by their marks.
    pub(crate) fn between_marked(
        (a, a_marks): (&[Vec<Seg>], Option<&Marks>),
        (b, b_marks): (&[Vec<Seg>], Option<&Marks>),
    ) -> Self {
        let plain = a_marks.is_none() && b_marks.is_none();
        if plain && let Some(ends) = MORPHS.iter().find_map(|pair| pair.of_drawings(a, b)) {
            return Self(Kind::Drawn(ends));
        }
        let strokes = [Stroke::all(a, a_marks), Stroke::all(b, b_marks)];
        if let Some(crossed) = Crossed::out(&strokes[0], &strokes[1]) {
            return Self(Kind::Crossed(crossed, false));
        }
        if let Some(crossed) = Crossed::out(&strokes[1], &strokes[0]) {
            return Self(Kind::Crossed(crossed, true));
        }
        let is_drawn = |(one, other): &(&str, &str)| {
            (is_icon(one, a) && is_icon(other, b)) || (is_icon(other, a) && is_icon(one, b))
        };
        if plain && DRAWN.iter().any(is_drawn) {
            return Self(Kind::Drawing(strokes));
        }
        Self(match moving(&strokes[0], &strokes[1]) {
            Some(moving) if plain => Kind::Lines(moving.into_iter().map(|m| m.track).collect()),
            Some(moving) => Kind::Marked(moving),
            None => Kind::Fades([a.into(), b.into()]),
        })
    }

    /// Whether the two are too unlike for a morph: an [`Icon`](crate::Icon) cross-fades them, and [`Self::at`] gives the
    /// nearer one.
    pub fn fades(&self) -> bool {
        matches!(self.0, Kind::Fades(_))
    }

    /// The drawing at `t`, from `a` (0) to `b` (1); a spring may go past.
    pub fn at(&self, t: f32) -> Paths {
        self.marked_at(t, STROKE_AT_GRID).0
    }

    /// [`Self::at`], and how each path is painted; `stroke` is the width of a line that has none of its own.
    pub(crate) fn marked_at(&self, t: f32, stroke: f32) -> (Paths, Option<Marks>) {
        let moving = match &self.0 {
            // A pair on one skeleton always mixes ([`MorphPair::of_drawings`] tried it).
            Kind::Drawn([a, b]) => return (morph(a, b, t).unwrap_or_else(|_| b.clone()), None),
            Kind::Lines(tracks) => {
                return (tracks.iter().map(|track| track.segs(t)).collect(), None);
            }
            Kind::Fades([a, b]) => return (if t < 0.5 { a } else { b }.clone(), None),
            Kind::Drawing([a, b]) => {
                let going = drawn(a, 1. - t / TAKEN, false);
                let coming = drawn(b, (t - BEGUN) / (1. - BEGUN), true);
                return (going.chain(coming).collect(), None);
            }
            Kind::Crossed(crossed, back) => {
                let drawn = crossed.at(if *back { 1. - t } else { t }, stroke);
                let own = drawn.iter().any(|(_, look)| *look != Look::default());
                let marks = drawn.iter().map(|(_, look)| {
                    let width = Some(look.width.unwrap_or(stroke));
                    Mark::Line(Look { width, ..*look })
                });
                let marks = own.then(|| marks.collect());
                return (drawn.into_iter().map(|(path, _)| path).collect(), marks);
            }
            Kind::Marked(moving) => moving,
        };
        // All filled parts are one path: a hole walked against its outline stays one.
        let (mut filled, mut paths, mut marks) = (Vec::new(), Vec::new(), Vec::new());
        for Moving { track, from, to } in moving {
            match (from, to) {
                (StrokeKind::Line(a), StrokeKind::Line(b)) => {
                    let near = if t < 0.5 { a } else { b };
                    let [from, to] = [a, b].map(|look| look.width.unwrap_or(stroke));
                    paths.push(track.segs(t));
                    marks.push(Mark::Line(Look {
                        width: Some(from + (to - from) * t),
                        ..*near
                    }));
                }
                (from, to) => {
                    let segs = track.segs(t);
                    // The line along an outline is that outline: the two never part.
                    let inked = |kind| matches!(kind, StrokeKind::Edge { inked: true, .. });
                    if inked(*from) || inked(*to) {
                        paths.push(segs.clone());
                        marks.push(Mark::Rim);
                    }
                    filled.extend(segs);
                }
            }
        }
        if !filled.is_empty() {
            paths.insert(0, filled);
            marks.insert(0, Mark::Fill(FillRule::NonZero));
        }
        (paths.into(), Some(marks.into()))
    }
}

/// The largest filled part, in square units, that may shrink to nothing among lines: a dot.
const SPECK: f32 = 12.;

/// The ways from `a` to `b`; None when they are too unlike. Lines go to lines, outlines to outlines, holes to holes.
fn moving(a: &[Stroke], b: &[Stroke]) -> Option<Vec<Moving>> {
    if a.is_empty() || b.is_empty() || a.len().max(b.len()) > MOST {
        return None;
    }
    // A filled part with nothing filled to go into would hang in the other's lines as it shrinks.
    let filled = |strokes: &[Stroke]| -> f32 {
        let outlines = strokes
            .iter()
            .filter(|s| matches!(s.kind, StrokeKind::Edge { hole: false, .. }));
        outlines.map(|s| area(&s.dense).abs()).sum()
    };
    let (less, more) = (filled(a).min(filled(b)), filled(a).max(filled(b)));
    if less == 0. && more > SPECK {
        return None;
    }
    let turn = turn_between(a, b);
    let kinds: [fn(&Stroke) -> bool; 3] = [
        |s| matches!(s.kind, StrokeKind::Line(_)),
        |s| matches!(s.kind, StrokeKind::Edge { hole: false, .. }),
        |s| matches!(s.kind, StrokeKind::Edge { hole: true, .. }),
    ];
    let (mut cost, mut out, mut shared) = (0., Vec::new(), false);
    for kind in kinds {
        let [a, b] = [a, b].map(|all| all.iter().filter(|s| kind(s)).cloned().collect::<Vec<_>>());
        shared |= !a.is_empty() && !b.is_empty();
        cost += match_strokes(&a, &b, turn, &mut out);
        if cost > TANGLE {
            return None;
        }
    }
    // Lines into nothing but filled parts: nothing would go anywhere.
    shared.then_some(out)
}

/// Matches strokes of one kind into `out`, and says what it costs; past [`TANGLE`] it adds none.
fn match_strokes(a: &[Stroke], b: &[Stroke], turn: Turn, out: &mut Vec<Moving>) -> f32 {
    // Matched as if already turned, then the turn is taken back.
    let lie = |s: &Stroke| match turn.angle {
        0. => s.clone(),
        _ => {
            let at = |p: &Point| {
                let p = turned([p[0] - turn.from[0], p[1] - turn.from[1]], turn.angle);
                [p[0] + turn.to[0], p[1] + turn.to[1]]
            };
            let cubics = s.cubics.iter().map(|c| c.each_ref().map(at)).collect();
            Stroke {
                kind: s.kind,
                ..Stroke::new(cubics, s.closed)
            }
        }
    };
    let lying: Vec<Stroke> = a.iter().map(lie).collect();
    let plan = plan(&lying, b);
    if plan.cost > TANGLE {
        return plan.cost;
    }
    let mut add = |a: &Stroke, on_a: Span, b: &Stroke, on_b: Span| {
        let whole = |span: Span| span.to - span.from > 0.999;
        let closed = a.closed && b.closed && whole(on_a) && whole(on_b);
        let outlines = [a, b].map(|s| matches!(s.kind, StrokeKind::Edge { hole: false, .. }));
        let track = match closed && turn.angle == 0. && outlines == [true; 2] {
            true => corner_track(a, b, (on_a.from, on_b.from)),
            false => track(&a.part(on_a), &b.part(on_b), closed, turn),
        };
        out.push(Moving {
            track,
            from: a.kind,
            to: b.kind,
        });
    };
    let hosted = |folds: &[(usize, Fold)], host: usize| -> Vec<(usize, Span)> {
        let on = folds
            .iter()
            .filter(|(_, fold)| fold.host == host && fold.piece());
        on.map(|(ix, fold)| (*ix, fold.span)).collect()
    };
    let mut given: Vec<(usize, Span)> = Vec::new();
    let mut taken: Vec<(usize, Span)> = Vec::new();
    for &(i, j) in &plan.pairs {
        let (mut on_a, mut on_b, _) = whole(&lying[i], &b[j]);
        // A stroke in several pieces on the other side is cut into them.
        let parts = share(&lying[i], &b[j], &hosted(&plan.coming, i));
        if let Some((own, rest)) = parts {
            (on_a, on_b) = (own, WHOLE);
            given.extend(rest);
        } else if let Some((own, rest)) = share(&b[j], &lying[i], &hosted(&plan.leaving, j)) {
            (on_a, on_b) = (WHOLE, own);
            taken.extend(rest);
        }
        add(&a[i], on_a, &b[j], on_b);
    }
    let span = |list: &[(usize, Span)], ix: usize, fold: &Fold| {
        list.iter().find(|g| g.0 == ix).map_or(fold.span, |g| g.1)
    };
    // What a stroke comes out of or goes into: its host, or a point in its own middle.
    let host = |hosts: &[Stroke], fold: &Fold, own: &Stroke| {
        let point = || Stroke {
            kind: own.kind,
            ..Stroke::new(vec![[own.middle(); 4]], own.closed)
        };
        hosts.get(fold.host).cloned().unwrap_or_else(point)
    };
    for (j, fold) in &plan.coming {
        add(
            &host(a, fold, &b[*j]),
            span(&given, *j, fold),
            &b[*j],
            WHOLE,
        );
    }
    for (i, fold) in &plan.leaving {
        add(
            &a[*i],
            WHOLE,
            &host(b, fold, &a[*i]),
            span(&taken, *i, fold),
        );
    }
    plan.cost
}

/// How near a stroke lies on its host, mean square, to be a piece of it.
const LIES: f32 = 2.;

/// `host` cut into one piece for its partner and one for each of `others` that lies on it, when none lies on another:
/// the partner's piece, and theirs.
fn share(
    host: &Stroke,
    partner: &Stroke,
    others: &[(usize, Span)],
) -> Option<(Span, Vec<(usize, Span)>)> {
    if others.is_empty() {
        return None;
    }
    let (own, cost) = nearest_span(
        host,
        (partner.length / host.length.max(1e-3)).min(1.),
        partner,
    );
    if cost > LIES {
        return None;
    }
    let mut all: Vec<(usize, Span)> = std::iter::once((usize::MAX, own))
        .chain(others.iter().copied())
        .collect();
    all.sort_by(|x, y| (x.1.from + x.1.to).total_cmp(&(y.1.from + y.1.to)));
    let n = all.len();
    let mut cuts = Vec::with_capacity(n);
    for ix in 0..n {
        let (this, next) = (all[ix].1, all[(ix + 1) % n].1);
        let round = if ix + 1 == n { 1. } else { 0. };
        let gap = next.from + round - this.to;
        if host.closed || round == 0. {
            let smaller = (this.to - this.from).min(next.to - next.from);
            if gap < -0.25 * smaller {
                return None;
            }
        }
        cuts.push(this.to + gap / 2.);
    }
    let pieces: Vec<(usize, Span)> = (0..n)
        .map(|ix| {
            let (from, to) = match (host.closed, ix) {
                (true, 0) => (cuts[n - 1] - 1., cuts[0]),
                (false, 0) => (0., if n == 1 { 1. } else { cuts[0] }),
                (false, ix) if ix + 1 == n => (cuts[ix - 1], 1.),
                (_, ix) => (cuts[ix - 1], cuts[ix]),
            };
            let lift = if from < 0. {
                1.
            } else if from >= 1. {
                -1.
            } else {
                0.
            };
            (
                all[ix].0,
                Span {
                    from: from + lift,
                    to: to + lift,
                    back: all[ix].1.back,
                },
            )
        })
        .collect();
    let own = pieces.iter().find(|p| p.0 == usize::MAX)?.1;
    Some((
        own,
        pieces.into_iter().filter(|p| p.0 != usize::MAX).collect(),
    ))
}

/// The track from `a` to `b`; one that would shrink to little on the straight way turns about its middle instead.
fn track(a: &Stroke, b: &Stroke, closed: bool, turn: Turn) -> Track {
    let knots = knots(a, b);
    let track = Track::new(a, b, &knots, closed, turn);
    let least = a.length.min(b.length);
    if turn.angle != 0. || least < 1. || track.length(0.5) > 0.7 * least {
        return track;
    }
    let (from, to) = (a.middle(), b.middle());
    let (mut dot, mut cross) = (0., 0.);
    for (p, q) in a.dense.iter().zip(&b.dense) {
        let (p, q) = (
            [p[0] - from[0], p[1] - from[1]],
            [q[0] - to[0], q[1] - to[1]],
        );
        dot += p[0] * q[0] + p[1] * q[1];
        cross += p[0] * q[1] - p[1] * q[0];
    }
    Track::new(
        a,
        b,
        &knots,
        closed,
        Turn {
            angle: cross.atan2(dot),
            from,
            to,
        },
    )
}

/// The middle of the box round `strokes`.
fn middle_of(strokes: &[Stroke]) -> Point {
    let points = || strokes.iter().flat_map(|s| &s.dense);
    let ends = |axis: usize| {
        let (low, high) = points().fold((f32::MAX, f32::MIN), |(l, h), p| {
            (l.min(p[axis]), h.max(p[axis]))
        });
        (low + high) / 2.
    };
    [ends(0), ends(1)]
}

/// The turn that lays the whole drawing `a` on `b`, if they are one drawing in two directions (arrows, chevrons).
fn turn_between(a: &[Stroke], b: &[Stroke]) -> Turn {
    let long = |s: &[Stroke]| s.iter().map(|s| s.length).sum::<f32>();
    if a.len() != b.len() || (long(a) / long(b).max(1e-3) - 1.).abs() > 0.05 {
        return STILL;
    }
    // Where most of a drawing stays, the rest moves inside it (a switch's knob).
    let stays = |a: &&Stroke| b.iter().any(|b| whole(a, b).2 < 0.05);
    if 2. * a.iter().filter(stays).map(|s| s.length).sum::<f32>() > long(a) {
        return STILL;
    }
    let (from, to) = (middle_of(a), middle_of(b));
    let cost = |angle: f32| -> f32 {
        let turned: Vec<Stroke> = a
            .iter()
            .map(|s| {
                let at = |p: &Point| {
                    let p = turned([p[0] - from[0], p[1] - from[1]], angle);
                    [p[0] + to[0], p[1] + to[1]]
                };
                Stroke {
                    dense: s.dense.iter().map(at).collect(),
                    ..s.clone()
                }
            })
            .collect();
        let table: Vec<Vec<f32>> = turned
            .iter()
            .map(|a| b.iter().map(|b| whole(a, b).2).collect())
            .collect();
        let columns = assign(&table);
        columns
            .iter()
            .enumerate()
            .map(|(i, j)| table[i][*j])
            .fold(0., f32::max)
    };
    // The smaller turn first, so it wins a tie.
    let angles = [0., 1., -1., 2., -2., 3., -3., 4.].map(|step| step * FRAC_PI_4);
    let mut best = (0., cost(0.));
    for angle in &angles[1..] {
        if best.1 > 0.3 {
            let cost = cost(*angle);
            if cost < 0.3 {
                best = (*angle, cost);
            }
        }
    }
    match best.0 {
        0. => STILL,
        angle => Turn { angle, from, to },
    }
}
