//! Measures of a picture: colours, contrast, and how a shadow falls off.

use image::RgbaImage;
use parallax::gpui::Rgba;

use super::record::{Drawn, Frame, Kind, Rect};

pub type Colour = [f32; 3];

pub fn at(image: &RgbaImage, x: i32, y: i32) -> Option<Colour> {
    let (x, y) = (u32::try_from(x).ok()?, u32::try_from(y).ok()?);
    let p = image.get_pixel_checked(x, y)?;
    Some([p[0], p[1], p[2]].map(f32::from))
}

/// The page's own colour: the corner nothing reaches. The first one, unless a surface along the left edge has it: then
/// the two on the right agree against it.
pub fn page(image: &RgbaImage) -> Colour {
    let (right, bottom) = (image.width() as i32 - 2, image.height() as i32 - 2);
    let corner = |x, y| at(image, x, y);
    match (corner(1, 1), corner(right, 1), corner(right, bottom)) {
        (Some(first), Some(top), Some(low)) if top == low && top != first => top,
        (first, _, _) => first.unwrap_or([255.; 3]),
    }
}

/// How many of 255 levels two colours are apart, in their furthest channel.
pub fn levels(a: Colour, b: Colour) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).abs()).fold(0., f32::max)
}

/// `over` with its alpha on `under`.
pub fn blend(over: Rgba, under: Colour) -> Colour {
    let c = [over.r, over.g, over.b];
    std::array::from_fn(|i| c[i] * 255. * over.a + under[i] * (1. - over.a))
}

/// WCAG 2's relative luminance.
fn luminance(c: Colour) -> f32 {
    let l = c.map(|v| {
        let v = v / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2]
}

/// WCAG 2's contrast ratio, 1 to 21.
pub fn contrast(a: Colour, b: Colour) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// What words in `rect` stand on: the middle colour of the pixels round it. Inside it, the words' own colour may be the
/// commonest one.
pub fn ground(image: &RgbaImage, rect: Rect) -> Colour {
    let (left, top) = (rect.x.floor() as i32, rect.y.floor() as i32);
    let (right, bottom) = (
        rect.right().ceil() as i32 - 1,
        rect.bottom().ceil() as i32 - 1,
    );
    let rows = (left..=right).flat_map(|x| [(x, top), (x, bottom)]);
    let round = rows.chain((top..=bottom).flat_map(|y| [(left, y), (right, y)]));
    let mut seen: Vec<Colour> = round.filter_map(|(x, y)| at(image, x, y)).collect();
    seen.sort_by(|a, b| a.iter().sum::<f32>().total_cmp(&b.iter().sum()));
    seen.get(seen.len() / 2).copied().unwrap_or([255.; 3])
}

/// The box of the pixels in `rect` that differ from `from` by at least `least` levels.
pub fn ink(image: &RgbaImage, rect: Rect, from: Colour, least: f32) -> Option<Rect> {
    let mut found: Option<Rect> = None;
    for y in rect.y.ceil() as i32..rect.bottom().floor() as i32 {
        for x in rect.x.ceil() as i32..rect.right().floor() as i32 {
            if at(image, x, y).is_some_and(|c| levels(c, from) >= least) {
                let one = Rect {
                    x: x as f32,
                    y: y as f32,
                    w: 1.,
                    h: 1.,
                };
                found = Some(found.map_or(one, |f| f.join(&one)));
            }
        }
    }
    found
}

/// Where a sign's ink is, in device px.
pub struct Sign {
    /// The middle of its box.
    pub middle: (f32, f32),
    /// The middle of its weight.
    pub weight: (f32, f32),
}

/// The ink on the round inside of `rect`, `rim` px in from its edge; None when there is none, or it fills the box (a
/// picture). A pixel's shade between the ground and the ink says how much of it is inked.
pub fn sign(image: &RgbaImage, rect: Rect, rim: f32) -> Option<Sign> {
    let (cx, cy) = rect.centre();
    let reach = rect.w.min(rect.h) / 2. - rim;
    let round = |x: i32, y: i32| {
        let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
        dx * dx + dy * dy <= reach * reach
    };
    let on: Vec<(i32, i32, Colour)> = (rect.y as i32..rect.bottom() as i32)
        .flat_map(|y| (rect.x as i32..rect.right() as i32).map(move |x| (x, y)))
        .filter(|(x, y)| round(*x, *y))
        .filter_map(|(x, y)| Some((x, y, at(image, x, y)?)))
        .collect();
    let edge = [
        (-1., 0.),
        (1., 0.),
        (0., -1.),
        (0., 1.),
        (-0.7, -0.7),
        (0.7, -0.7),
        (0.7, 0.7),
    ];
    let mut ground: Vec<Colour> = edge
        .iter()
        .filter_map(|(x, y)| {
            let far = reach - 1.;
            at(image, (cx + x * far) as i32, (cy + y * far) as i32)
        })
        .collect();
    ground.sort_by(|a, b| a.iter().sum::<f32>().total_cmp(&b.iter().sum()));
    let ground = *ground.get(ground.len() / 2)?;
    let full = on
        .iter()
        .map(|(_, _, c)| levels(*c, ground))
        .fold(0., f32::max);
    if full < 24. {
        return None;
    }
    // Under a tenth is the ground's own shading.
    let inked: Vec<(i32, i32, f32)> = on
        .iter()
        .map(|(x, y, c)| (*x, *y, levels(*c, ground) / full))
        .filter(|(_, _, k)| *k > 0.1)
        .collect();
    let side = |along: fn(&(i32, i32, f32)) -> i32, first: bool| {
        let edge = inked.iter().map(along);
        let edge = if first { edge.min() } else { edge.max() }?;
        let shade = inked.iter().filter(|p| along(p) == edge);
        let shade = shade.map(|p| p.2).fold(0., f32::max);
        Some(match first {
            true => edge as f32 + 1. - shade,
            false => edge as f32 + shade,
        })
    };
    let (left, right) = (side(|p| p.0, true)?, side(|p| p.0, false)?);
    let (top, bottom) = (side(|p| p.1, true)?, side(|p| p.1, false)?);
    if (right - left).max(bottom - top) >= 2. * reach - 1. {
        return None;
    }
    let sum: f32 = inked.iter().map(|p| p.2).sum();
    let mean = |along: fn(&(i32, i32, f32)) -> i32| {
        inked
            .iter()
            .map(|p| (along(p) as f32 + 0.5) * p.2)
            .sum::<f32>()
            / sum
    };
    Some(Sign {
        middle: ((left + right) / 2., (top + bottom) / 2.),
        weight: (mean(|p| p.0), mean(|p| p.1)),
    })
}

/// How far the stretch from `a` to `b` lies from `at`: 0 when it holds it, else its nearer end's distance, with its
/// sign (positive to the right or down).
pub fn outside(at: f32, a: f32, b: f32) -> f32 {
    let (low, high) = (a.min(b), a.max(b));
    match (at < low, at > high) {
        (true, _) => low - at,
        (_, true) => high - at,
        _ => 0.,
    }
}

/// A side of a box, its outward step and the axis along it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Top,
    Right,
    Bottom,
}

pub const SIDES: [(Side, &str, (i32, i32)); 4] = [
    (Side::Left, "left", (-1, 0)),
    (Side::Top, "top", (0, -1)),
    (Side::Right, "right", (1, 0)),
    (Side::Bottom, "bottom", (0, 1)),
];

/// How far out the page differs from its colour, from the edge outwards, in levels.
pub struct Falloff {
    pub side: Side,
    pub name: &'static str,
    /// One line of pixels.
    pub line: Vec<f32>,
    /// The mean of four lines side by side: a 4 px dither is gone from it.
    pub mean: Vec<f32>,
}

/// The falloff on each side of `body`, where a clear stretch of page lies beside it.
pub fn falloffs(image: &RgbaImage, frame: &Frame, body: Rect, far: i32) -> Vec<Falloff> {
    let page = page(image);
    let (w, h) = (image.width() as f32, image.height() as f32);
    let blocks = |corridor: &Rect| {
        frame.items.iter().any(|i| {
            i.kind != Kind::Shadow
                && !(i.rect.w >= w - 1. && i.rect.h >= h - 1.)
                && i.seen().is_some_and(|s| s.cut(corridor).is_some())
        })
    };
    SIDES
        .iter()
        .filter_map(|(side, name, (dx, dy))| {
            // Along the side, from its middle outwards, the first place with nothing beside it.
            [0.5, 0.4, 0.6, 0.3, 0.7].iter().find_map(|k| {
                let (x, y) = match side {
                    Side::Left => (body.x.round() as i32 - 1, (body.y + body.h * k) as i32),
                    Side::Right => (body.right().round() as i32, (body.y + body.h * k) as i32),
                    Side::Top => ((body.x + body.w * k) as i32, body.y.round() as i32 - 1),
                    Side::Bottom => ((body.x + body.w * k) as i32, body.bottom().round() as i32),
                };
                let (ex, ey) = (x + dx * far, y + dy * far);
                let corridor = Rect {
                    x: x.min(ex) as f32 + if *dx == 0 { 0. } else { 0.5 },
                    y: y.min(ey) as f32 + if *dy == 0 { 0. } else { 0.5 },
                    w: ((ex - x).abs() as f32).max(4.),
                    h: ((ey - y).abs() as f32).max(4.),
                };
                if blocks(&corridor) {
                    return None;
                }
                let read = |lane: i32| -> Vec<f32> {
                    (0..far)
                        .map_while(|i| {
                            at(
                                image,
                                x + dx * i + dy.abs() * lane,
                                y + dy * i + dx.abs() * lane,
                            )
                        })
                        .map(|c| levels(c, page))
                        .collect()
                };
                let lanes: Vec<Vec<f32>> = (0..4).map(read).collect();
                let n = lanes.iter().map(Vec::len).min().unwrap_or(0);
                Some(Falloff {
                    side: *side,
                    name,
                    line: lanes[0].clone(),
                    mean: (0..n)
                        .map(|i| lanes.iter().map(|l| l[i]).sum::<f32>() / 4.)
                        .collect(),
                })
            })
        })
        .collect()
}

/// The share of a Gaussian of `sigma` below `x` (Abramowitz and Stegun 7.1.26).
fn below(x: f32, sigma: f32) -> f32 {
    if sigma <= 0.01 {
        return if x >= 0. { 1. } else { 0. };
    }
    let z = x / sigma / std::f32::consts::SQRT_2;
    let t = 1. / (1. + 0.327_591_1 * z.abs());
    let e = 1.
        - (((((1.061_405_4 * t - 1.453_152_1) * t) + 1.421_413_8) * t - 0.284_496_72) * t
            + 0.254_829_6)
            * t
            * (-z * z).exp();
    if z >= 0. { 0.5 + e / 2. } else { 0.5 - e / 2. }
}

/// What the recorded shadows should darken the page to, `d` px out from the middle of a side: levels.
pub fn formula(shadows: &[&Drawn], side: Side, body: Rect, d: f32, page: Colour) -> f32 {
    let mut c = page;
    for s in shadows {
        let Some(fill) = s.fill else { continue };
        let (r, sigma) = (s.rect, s.sigma);
        let (mx, my) = body.centre();
        let (x, y) = match side {
            Side::Left => (body.x - d - 0.5, my),
            Side::Right => (body.right() + d + 0.5, my),
            Side::Top => (mx, body.y - d - 0.5),
            Side::Bottom => (mx, body.bottom() + d + 0.5),
        };
        let cover = (below(x - r.x, sigma) - below(x - r.right(), sigma))
            * (below(y - r.y, sigma) - below(y - r.bottom(), sigma));
        c = blend(
            Rgba {
                a: fill.a * cover,
                ..fill
            },
            c,
        );
    }
    levels(c, page)
}
