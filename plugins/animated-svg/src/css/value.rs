//! CSS values: splitting, variables, numbers with units, colours and transforms.

use std::collections::HashMap;

use kurbo::{Affine, Point, Size, Vec2};
use parallax::gpui::Rgba;

/// Custom properties by name, dashes included (`--ink`).
pub(crate) type Variables = HashMap<String, String>;

/// Splits `s` at the characters `at` picks, outside brackets and quotes; trimmed, without the empty parts.
pub(crate) fn split(s: &str, at: impl Fn(char) -> bool) -> Vec<&str> {
    let (mut depth, mut quote, mut from, mut out) = (0i32, None, 0, Vec::new());
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[' | '{') => depth += 1,
            (None, ')' | ']' | '}') => depth -= 1,
            (None, c) if depth == 0 && at(c) => {
                out.push(s[from..i].trim());
                from = i + c.len_utf8();
            }
            (None, _) => {}
        }
    }
    out.push(s[from..].trim());
    out.retain(|part| !part.is_empty());
    out
}

/// Where the bracket opened at byte `open` closes.
pub(crate) fn closing(s: &str, open: usize) -> Option<usize> {
    let mut depth = 0i32;
    s[open..].char_indices().find_map(|(i, c)| {
        match c {
            '(' | '{' => depth += 1,
            ')' | '}' => depth -= 1,
            _ => {}
        }
        (depth == 0).then_some(open + i)
    })
}

/// `s` with each `var(--name, fallback)` replaced; `None` when one has neither a value nor a fallback, which makes
/// its declaration invalid. Values go in as they are, so a variable that names itself cannot loop.
pub(crate) fn substitute(s: &str, variables: &Variables) -> Option<String> {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find("var(") {
        let open = at + "var".len();
        let end = closing(rest, open)?;
        let inner = &rest[open + 1..end];
        let (name, fallback) = match inner.split_once(',') {
            Some((name, fallback)) => (name.trim(), Some(fallback.trim())),
            None => (inner.trim(), None),
        };
        out.push_str(&rest[..at]);
        match variables.get(name) {
            Some(value) => out.push_str(value),
            None => out.push_str(&substitute(fallback?, variables)?),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// CSS units → how many of our own: user units, degrees or seconds. `%` is of `whole` ([`number`]). To support a unit,
/// add a row.
const UNITS: &[(&str, f64)] = &[
    ("", 1.),
    ("px", 1.),
    ("deg", 1.),
    ("grad", 0.9),
    ("rad", 180. / std::f64::consts::PI),
    ("turn", 360.),
    ("s", 1.),
    ("ms", 0.001),
];

/// A number, length, angle (degrees) or time (seconds), `calc()` included; a percentage is of `whole`.
pub(crate) fn number(s: &str, whole: f64) -> Option<f64> {
    let s = s.trim();
    if let Some(sum) = s
        .strip_prefix("calc")
        .unwrap_or(s)
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
    {
        return calc(sum, whole);
    }
    let end = s
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+')))
        .unwrap_or(s.len());
    let value: f64 = s[..end].parse().ok()?;
    match &s[end..] {
        "%" => Some(value / 100. * whole),
        unit => UNITS
            .iter()
            .find(|(name, _)| *name == unit)
            .map(|(_, factor)| value * factor),
    }
}

/// The inside of a `calc()`: products joined by ` + ` and ` - `.
fn calc(s: &str, whole: f64) -> Option<f64> {
    let (mut total, mut sign, mut product, mut divide) = (0., 1., None::<f64>, false);
    for word in split(s, char::is_whitespace) {
        match word {
            "+" | "-" => {
                total += sign * product.take()?;
                sign = if word == "+" { 1. } else { -1. };
            }
            "*" => divide = false,
            "/" => divide = true,
            _ => {
                // `2*3px` needs no spaces.
                for (i, factor) in split(word, |c| c == '*').into_iter().enumerate() {
                    let value = number(factor, whole)?;
                    product = Some(match product {
                        None => value,
                        Some(so_far) if divide && i == 0 => so_far / value,
                        Some(so_far) => so_far * value,
                    });
                }
                divide = false;
            }
        }
    }
    Some(total + sign * product?)
}

/// A CSS colour: a name, `#hex`, `rgb()` or `hsl()`.
pub(crate) fn colour(s: &str) -> Option<Rgba> {
    let colour: svgtypes::Color = s.trim().parse().ok()?;
    let part = |value: u8| f32::from(value) / 255.;
    Some(Rgba {
        r: part(colour.red),
        g: part(colour.green),
        b: part(colour.blue),
        a: part(colour.alpha),
    })
}

/// One transform function. Two of a kind blend by their numbers, so half of a full turn is half a turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TransformFn {
    Translate(Vec2),
    Scale(Vec2),
    /// Degrees.
    Rotate(f64),
    /// Degrees along x and y.
    Skew(Vec2),
    Matrix(Affine),
}

impl TransformFn {
    fn affine(self) -> Affine {
        match self {
            Self::Translate(by) => Affine::translate(by),
            Self::Scale(by) => Affine::scale_non_uniform(by.x, by.y),
            Self::Rotate(degrees) => Affine::rotate(degrees.to_radians()),
            Self::Skew(by) => Affine::skew(by.x.to_radians().tan(), by.y.to_radians().tan()),
            Self::Matrix(affine) => affine,
        }
    }

    /// The function of this kind that changes nothing: what a shorter list is filled up with.
    fn identity(self) -> Self {
        match self {
            Self::Translate(_) => Self::Translate(Vec2::ZERO),
            Self::Scale(_) => Self::Scale(Vec2::new(1., 1.)),
            Self::Rotate(_) => Self::Rotate(0.),
            Self::Skew(_) => Self::Skew(Vec2::ZERO),
            Self::Matrix(_) => Self::Matrix(Affine::IDENTITY),
        }
    }
}

/// A CSS `transform`; percentages are of `whole`, the element's reference box. `None` when a function is unknown.
pub(crate) fn transform(s: &str, whole: Size) -> Option<Vec<TransformFn>> {
    let mut out = Vec::new();
    let mut rest = s.trim();
    if rest == "none" {
        return Some(out);
    }
    while !rest.is_empty() {
        let open = rest.find('(')?;
        let end = closing(rest, open)?;
        let args = split(&rest[open + 1..end], |c| c == ',');
        let arg = |i: usize, whole: f64| args.get(i).map(|a| number(a, whole));
        let one = |whole: f64| arg(0, whole)?;
        let two = |whole: Size, missing: Option<f64>| {
            let x = one(whole.width)?;
            Some(Vec2::new(
                x,
                match arg(1, whole.height) {
                    Some(y) => y?,
                    None => missing.unwrap_or(x),
                },
            ))
        };
        let unit = Size::new(1., 1.);
        out.push(match rest[..open].trim() {
            "translate" => TransformFn::Translate(two(whole, Some(0.))?),
            "translateX" => TransformFn::Translate(Vec2::new(one(whole.width)?, 0.)),
            "translateY" => TransformFn::Translate(Vec2::new(0., one(whole.height)?)),
            "scale" => TransformFn::Scale(two(unit, None)?),
            "scaleX" => TransformFn::Scale(Vec2::new(one(1.)?, 1.)),
            "scaleY" => TransformFn::Scale(Vec2::new(1., one(1.)?)),
            "rotate" => TransformFn::Rotate(one(1.)?),
            "skew" => TransformFn::Skew(two(unit, Some(0.))?),
            "skewX" => TransformFn::Skew(Vec2::new(one(1.)?, 0.)),
            "skewY" => TransformFn::Skew(Vec2::new(0., one(1.)?)),
            "matrix" => {
                let mut parts = [0.; 6];
                for (i, part) in parts.iter_mut().enumerate() {
                    *part = arg(i, 1.)??;
                }
                TransformFn::Matrix(Affine::new(parts))
            }
            _ => return None,
        });
        rest = rest[end + 1..].trim_start();
    }
    Some(out)
}

/// The functions multiplied, first outermost.
pub(crate) fn affine(functions: &[TransformFn]) -> Affine {
    functions
        .iter()
        .fold(Affine::IDENTITY, |all, one| all * one.affine())
}

pub(crate) fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// A matrix taken apart as CSS does before it blends two: `translate * rotate * skew x * scale`.
struct Parts {
    translate: Vec2,
    /// Radians.
    rotate: f64,
    skew: f64,
    scale: Vec2,
}

impl Parts {
    fn of(matrix: Affine) -> Self {
        let [a, b, c, d, e, f] = matrix.as_coeffs();
        let (mut x, y) = (Vec2::new(a, b), Vec2::new(c, d));
        // A mirrored one is mirrored along x, and turned the rest of the way.
        let mirrored = if x.cross(y) < 0. { -1. } else { 1. };
        let width = x.hypot() * mirrored;
        x = if width == 0. {
            Vec2::new(1., 0.)
        } else {
            x / width
        };
        let (across, height) = (x.dot(y), x.cross(y));
        Self {
            translate: Vec2::new(e, f),
            rotate: x.atan2(),
            skew: if height == 0. { 0. } else { across / height },
            scale: Vec2::new(width, height),
        }
    }
}

/// Half-way through a quarter turn is an eighth of a turn, not a smaller picture.
fn mix_matrices(a: Affine, b: Affine, t: f64) -> Affine {
    use std::f64::consts::{PI, TAU};
    let (a, b) = (Parts::of(a), Parts::of(b));
    // The short way round.
    let turn = (b.rotate - a.rotate + PI).rem_euclid(TAU) - PI;
    let scale = a.scale.lerp(b.scale, t);
    Affine::translate(a.translate.lerp(b.translate, t))
        * Affine::rotate(a.rotate + turn * t)
        * Affine::skew(mix(a.skew, b.skew, t), 0.)
        * Affine::scale_non_uniform(scale.x, scale.y)
}

/// `t` of the way from `a` to `b`: function by function while they are of a kind, the rest as one matrix, as CSS does.
pub(crate) fn mix_transforms(a: &[TransformFn], b: &[TransformFn], t: f64) -> Vec<TransformFn> {
    let count = a.len().max(b.len());
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let (from, to) = match (a.get(i), b.get(i)) {
            (Some(from), Some(to)) => (*from, *to),
            (Some(from), None) => (*from, from.identity()),
            (None, Some(to)) => (to.identity(), *to),
            (None, None) => break,
        };
        out.push(match (from, to) {
            (TransformFn::Translate(a), TransformFn::Translate(b)) => {
                TransformFn::Translate(a.lerp(b, t))
            }
            (TransformFn::Scale(a), TransformFn::Scale(b)) => TransformFn::Scale(a.lerp(b, t)),
            (TransformFn::Rotate(a), TransformFn::Rotate(b)) => TransformFn::Rotate(mix(a, b, t)),
            (TransformFn::Skew(a), TransformFn::Skew(b)) => TransformFn::Skew(a.lerp(b, t)),
            _ => {
                let rest = |list: &[TransformFn]| affine(list.get(i..).unwrap_or_default());
                out.push(TransformFn::Matrix(mix_matrices(rest(a), rest(b), t)));
                break;
            }
        });
    }
    out
}

/// A `transform-origin` inside a box of size `whole`.
pub(crate) fn origin(s: &str, whole: Size) -> Point {
    let mut at = Point::new(whole.width / 2., whole.height / 2.);
    for (i, word) in split(s, char::is_whitespace).into_iter().enumerate() {
        match (word, i) {
            ("left", _) => at.x = 0.,
            ("right", _) => at.x = whole.width,
            ("top", _) => at.y = 0.,
            ("bottom", _) => at.y = whole.height,
            ("center", _) => {}
            (word, 0) => at.x = number(word, whole.width).unwrap_or(at.x),
            (word, 1) => at.y = number(word, whole.height).unwrap_or(at.y),
            // A third value is z.
            _ => {}
        }
    }
    at
}
