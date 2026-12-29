//! SVG path data → absolute segments. The grammar is SVG 1.1 §8.3 (M L H V C S Q T A Z, absolute and relative,
//! implicit repeats, compact arc flags); S and T become the C and Q they mean, H and V become L, so a segment list
//! holds six kinds and two drawings with the same kinds in the same order can be interpolated (morph.rs).

use crate::Error;

/// An elliptical arc: radii, x-axis rotation in degrees, the two flags, and the end point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcSeg {
    pub r: [f32; 2],
    pub rot: f32,
    pub large: bool,
    pub sweep: bool,
    pub to: [f32; 2],
}

/// One absolute drawing command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    Move([f32; 2]),
    Line([f32; 2]),
    /// Control point, end point.
    Quad([f32; 4]),
    /// Two control points, end point.
    Cubic([f32; 6]),
    Arc(ArcSeg),
    Close,
}

/// What a following S or T reflects.
enum Prev {
    Other,
    Cubic([f32; 2]),
    Quad([f32; 2]),
}

struct Scan<'a> {
    b: &'a [u8],
    i: usize,
}

impl Scan<'_> {
    fn skip(&mut self) {
        while self.i < self.b.len()
            && (self.b[self.i].is_ascii_whitespace() || self.b[self.i] == b',')
        {
            self.i += 1;
        }
    }

    fn err(&self, what: &'static str) -> Error {
        Error::Path { at: self.i, what }
    }

    /// One number: sign, digits, one dot, exponent (so `.5.5` is two numbers and `1-2` is two).
    fn number(&mut self) -> Result<f32, Error> {
        self.skip();
        let start = self.i;
        let digits = |s: &mut Self| {
            let from = s.i;
            while s.i < s.b.len() && s.b[s.i].is_ascii_digit() {
                s.i += 1;
            }
            s.i > from
        };
        if matches!(self.b.get(self.i), Some(b'+' | b'-')) {
            self.i += 1;
        }
        let mut any = digits(self);
        if self.b.get(self.i) == Some(&b'.') {
            self.i += 1;
            any |= digits(self);
        }
        if !any {
            self.i = start;
            return Err(self.err("a number"));
        }
        if matches!(self.b.get(self.i), Some(b'e' | b'E')) {
            let before = self.i;
            self.i += 1;
            if matches!(self.b.get(self.i), Some(b'+' | b'-')) {
                self.i += 1;
            }
            if !digits(self) {
                self.i = before;
            }
        }
        std::str::from_utf8(&self.b[start..self.i])
            .ok()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| self.err("a number"))
    }

    /// An arc flag: one `0` or `1`, which may touch the next number (`a1 1 0 011 1`).
    fn flag(&mut self) -> Result<bool, Error> {
        self.skip();
        let on = match self.b.get(self.i) {
            Some(b'0') => false,
            Some(b'1') => true,
            _ => return Err(self.err("an arc flag")),
        };
        self.i += 1;
        Ok(on)
    }
}

/// Numbers each command takes; lowercase is the same count. To support a command, add its letter and arity here
/// and its arm in [`parse_path`].
const ARITY: &[(u8, usize)] = &[
    (b'M', 2),
    (b'L', 2),
    (b'H', 1),
    (b'V', 1),
    (b'C', 6),
    (b'S', 4),
    (b'Q', 4),
    (b'T', 2),
    (b'A', 7),
    (b'Z', 0),
];

/// Parses SVG path data into absolute segments.
pub fn parse_path(d: &str) -> Result<Vec<Seg>, Error> {
    let mut s = Scan {
        b: d.as_bytes(),
        i: 0,
    };
    let mut out = Vec::new();
    let (mut cur, mut start) = ([0f32; 2], [0f32; 2]);
    let mut prev = Prev::Other;
    let mut cmd = 0u8;
    loop {
        s.skip();
        let Some(&c) = s.b.get(s.i) else {
            return Ok(out);
        };
        if c.is_ascii_alphabetic() {
            cmd = c;
            s.i += 1;
        } else if cmd == 0 || cmd.eq_ignore_ascii_case(&b'Z') {
            return Err(s.err("a command letter"));
        }
        let up = cmd.to_ascii_uppercase();
        let Some(&(_, n)) = ARITY.iter().find(|(k, _)| *k == up) else {
            return Err(s.err("a known command"));
        };
        let rel = cmd.is_ascii_lowercase();
        let o = if rel { cur } else { [0.; 2] };
        let mut a = [0f32; 7];
        let (mut large, mut sweep) = (false, false);
        for (k, slot) in a.iter_mut().enumerate().take(n) {
            // Arc flags are single characters at argument 3 and 4.
            *slot = match (up, k) {
                (b'A', 3) => {
                    large = s.flag()?;
                    0.
                }
                (b'A', 4) => {
                    sweep = s.flag()?;
                    0.
                }
                _ => s.number()?,
            };
        }
        let mut next = Prev::Other;
        match up {
            b'M' => {
                cur = [o[0] + a[0], o[1] + a[1]];
                start = cur;
                out.push(Seg::Move(cur));
                // Further pairs after a move are lines.
                cmd = if rel { b'l' } else { b'L' };
            }
            b'L' => {
                cur = [o[0] + a[0], o[1] + a[1]];
                out.push(Seg::Line(cur));
            }
            b'H' => {
                cur = [o[0] + a[0], cur[1]];
                out.push(Seg::Line(cur));
            }
            b'V' => {
                cur = [cur[0], o[1] + a[0]];
                out.push(Seg::Line(cur));
            }
            b'C' | b'S' => {
                let c1 = match (up, &prev) {
                    (b'S', Prev::Cubic(p)) => [2. * cur[0] - p[0], 2. * cur[1] - p[1]],
                    (b'S', _) => cur,
                    _ => [o[0] + a[0], o[1] + a[1]],
                };
                let at = if up == b'C' { 2 } else { 0 };
                let c2 = [o[0] + a[at], o[1] + a[at + 1]];
                let to = [o[0] + a[at + 2], o[1] + a[at + 3]];
                out.push(Seg::Cubic([c1[0], c1[1], c2[0], c2[1], to[0], to[1]]));
                next = Prev::Cubic(c2);
                cur = to;
            }
            b'Q' | b'T' => {
                let c = match (up, &prev) {
                    (b'T', Prev::Quad(p)) => [2. * cur[0] - p[0], 2. * cur[1] - p[1]],
                    (b'T', _) => cur,
                    _ => [o[0] + a[0], o[1] + a[1]],
                };
                let at = if up == b'Q' { 2 } else { 0 };
                let to = [o[0] + a[at], o[1] + a[at + 1]];
                out.push(Seg::Quad([c[0], c[1], to[0], to[1]]));
                next = Prev::Quad(c);
                cur = to;
            }
            b'A' => {
                let to = [o[0] + a[5], o[1] + a[6]];
                // SVG 1.1 F.6.2: a zero radius is a straight line.
                out.push(if a[0] == 0. || a[1] == 0. {
                    Seg::Line(to)
                } else {
                    Seg::Arc(ArcSeg {
                        r: [a[0].abs(), a[1].abs()],
                        rot: a[2],
                        large,
                        sweep,
                        to,
                    })
                });
                cur = to;
            }
            b'Z' => {
                out.push(Seg::Close);
                cur = start;
            }
            _ => return Err(s.err("a known command")),
        }
        prev = next;
    }
}

/// One list per `Move`.
pub(crate) fn subpaths(path: &[Seg]) -> Vec<Vec<Seg>> {
    let mut out: Vec<Vec<Seg>> = Vec::new();
    for seg in path {
        match (seg, out.last_mut()) {
            (Seg::Move(_), _) | (_, None) => out.push(vec![*seg]),
            (_, Some(last)) => last.push(*seg),
        }
    }
    out
}

/// An arc by its centre: where it starts and how far it goes, in radians.
pub(crate) struct Sweep {
    centre: [f32; 2],
    r: [f32; 2],
    /// The ellipse's own turn, as sine and cosine.
    turn: (f32, f32),
    start: f32,
    pub(crate) angle: f32,
}

/// SVG's endpoint arc, by its centre (SVG 2, appendix B.2.4); None for one that is only a line to its end.
pub(crate) fn arc_sweep(from: [f32; 2], arc: ArcSeg) -> Option<Sweep> {
    let (sin, cos) = arc.rot.to_radians().sin_cos();
    let (hx, hy) = ((from[0] - arc.to[0]) / 2., (from[1] - arc.to[1]) / 2.);
    let (x, y) = (cos * hx + sin * hy, cos * hy - sin * hx);
    let grow = ((x / arc.r[0]).powi(2) + (y / arc.r[1]).powi(2))
        .max(1.)
        .sqrt();
    let (rx, ry) = (arc.r[0].abs() * grow, arc.r[1].abs() * grow);
    if rx <= 0. || ry <= 0. || (hx == 0. && hy == 0.) || !grow.is_finite() {
        return None;
    }
    let (a, b) = ((rx * y).powi(2), (ry * x).powi(2));
    let reach = (((rx * ry).powi(2) - a - b) / (a + b)).max(0.).sqrt();
    let reach = if arc.large == arc.sweep {
        -reach
    } else {
        reach
    };
    let (cx, cy) = (reach * rx * y / ry, -reach * ry * x / rx);
    let angle = |px: f32, py: f32| ((py - cy) / ry).atan2((px - cx) / rx);
    let (start, end) = (angle(x, y), angle(-x, -y));
    let turn = std::f32::consts::TAU;
    Some(Sweep {
        centre: [
            cos * cx - sin * cy + (from[0] + arc.to[0]) / 2.,
            sin * cx + cos * cy + (from[1] + arc.to[1]) / 2.,
        ],
        r: [rx, ry],
        turn: (sin, cos),
        start,
        angle: match arc.sweep {
            true => (end - start).rem_euclid(turn),
            false => -(start - end).rem_euclid(turn),
        },
    })
}

impl Sweep {
    /// The arc's point at `part` (0 to 1) of its way.
    pub(crate) fn at(&self, part: f32) -> [f32; 2] {
        let (sin, cos) = (self.start + self.angle * part).sin_cos();
        self.place([cos, sin])
    }

    /// A point of the unit circle on the ellipse.
    fn place(&self, unit: [f32; 2]) -> [f32; 2] {
        let (x, y) = (unit[0] * self.r[0], unit[1] * self.r[1]);
        let (sin, cos) = self.turn;
        [
            cos * x - sin * y + self.centre[0],
            sin * x + cos * y + self.centre[1],
        ]
    }

    /// The arc as cubics of a quarter turn at most: start, two controls, end.
    pub(crate) fn cubics(&self) -> impl Iterator<Item = [[f32; 2]; 4]> + '_ {
        let count = (self.angle.abs() / std::f32::consts::FRAC_PI_2 - 1e-3)
            .ceil()
            .max(1.);
        let step = self.angle / count;
        // The control's reach that keeps a cubic on the circle.
        let reach = 4. / 3. * (step / 4.).tan();
        (0..count as usize).map(move |ix| {
            let (sin, cos) = (self.start + step * ix as f32).sin_cos();
            let (sin2, cos2) = (self.start + step * (ix + 1) as f32).sin_cos();
            [
                self.place([cos, sin]),
                self.place([cos - reach * sin, sin + reach * cos]),
                self.place([cos2 + reach * sin2, sin2 - reach * cos2]),
                self.place([cos2, sin2]),
            ]
        })
    }
}
