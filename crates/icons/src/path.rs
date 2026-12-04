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
