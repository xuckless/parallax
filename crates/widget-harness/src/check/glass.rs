//! Glass by itself: a pane over ramps whose every level is one pixel, so each pixel's colour tells where its light came
//! from, and over plain pages, where its edge must show or must not.

use parallax::gpui::{
    AnyElement, App, BackdropMaterial, Hsla, IntoElement as _, Styled as _, Window,
    WindowAppearance, div, hsla, px,
};
use parallax::widgets::{ActiveTheme as _, Appearance, Material, MaterialExt as _, stained};

use super::pixels::{self, contrast, levels};
use super::plates::{Ask, Plate};
use super::record::Rect;
use super::rules::{Finding, find};
use super::stage::{Lab, Look, Paper};

/// The ramp's level at the pane's left and top edge.
pub const RAMP_FROM: f32 = 48.;
/// The pane, logical px.
const PANE: (f32, f32) = (160., 64.);
const ROUND: f32 = 16.;

/// What a kind of glass does at its edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// It bends light, and that is its border.
    Refracts,
    /// Nothing: one even pane.
    Flat,
}

/// The kinds of glass: (plate, its material on a page of this appearance, edge).
pub const KINDS: &[(&str, fn(WindowAppearance) -> BackdropMaterial, Edge)] = &[
    // No finish of ours: a bend set by hand, that proves the bend's rules can pass. Not a pattern to copy.
    (
        "glass-probe/material",
        |_| BackdropMaterial::clear().bezel(14.).depth(3.).ior(1.3),
        Edge::Refracts,
    ),
    (
        "glass-clear/material",
        BackdropMaterial::clear_glass,
        Edge::Refracts,
    ),
    (
        "glass-stained/material",
        |page| stained(BackdropMaterial::stained_glass(page, BLUE)).material,
        Edge::Refracts,
    ),
    (
        "glass-frosted/material",
        BackdropMaterial::frosted_glass,
        Edge::Flat,
    ),
    (
        "glass-frosted-stained/material",
        |page| stained(BackdropMaterial::frosted_stained_glass(page, BLUE)).material,
        Edge::Flat,
    ),
    (
        "glass-clear-busy/material",
        |page| BackdropMaterial::clear_glass(page).busy(),
        Edge::Refracts,
    ),
    (
        "glass-stained-busy/material",
        |page| {
            stained(BackdropMaterial::stained_glass(page, BLUE))
                .material
                .busy()
        },
        Edge::Refracts,
    ),
    (
        "glass-lens/material",
        BackdropMaterial::lens,
        Edge::Refracts,
    ),
];

/// What the stained panes are stained with.
pub const BLUE: Hsla = hsla(0.587, 1., 0.5, 1.);

fn pane(material: BackdropMaterial) -> AnyElement {
    div()
        .w(px(PANE.0))
        .h(px(PANE.1))
        .rounded(px(ROUND))
        .material(Material::Backdrop(material))
        .into_any_element()
}

/// `kind`'s pane; with `Ask::long` only its optics: no frost, colour, grain, rim or shadow.
pub fn make(kind: usize, ask: Ask, _: &mut Window, cx: &mut App) -> AnyElement {
    let material = KINDS[kind].1(match cx.theme().appearance {
        Appearance::Light => WindowAppearance::Light,
        Appearance::Dark => WindowAppearance::Dark,
    });
    if ask.long {
        return pane(
            material
                .frost(0.)
                .milk(0.)
                .stain(0.)
                .density(0.)
                .body(0.)
                .cover(0.)
                .shade(0.)
                .line(0.)
                .saturation(1.)
                .luminosity(0.)
                .grain(0.)
                .edge(0.)
                .shine(0.)
                .shadow(0.),
        );
    }
    pane(material)
}

/// Where the light of each pixel of the pane came from, device px from its left (or top) edge, by channel.
struct Map {
    w: usize,
    h: usize,
    source: Vec<[f32; 3]>,
}

impl Map {
    fn at(&self, along: usize, line: usize) -> [f32; 3] {
        self.source[line * self.w + along]
    }
}

fn map(lab: &Lab, plate: &Plate, look: Look, paper: Paper) -> anyhow::Result<Map> {
    let ask = Ask {
        long: true,
        ..Ask::default()
    };
    let mut stage = lab.open(plate, ask, Look { paper, ..look })?;
    let (image, _) = stage.picture()?;
    let body = stage.body();
    let (w, h) = (body.w as usize, body.h as usize);
    let across = paper == Paper::RampX;
    let (along, lines) = if across { (w, h) } else { (h, w) };
    let mut source = Vec::with_capacity(w * h);
    for line in 0..lines {
        for a in 0..along {
            let (x, y) = if across { (a, line) } else { (line, a) };
            let c = pixels::at(
                &image,
                (body.x as usize + x) as i32,
                (body.y as usize + y) as i32,
            )
            .unwrap_or([0.; 3]);
            source.push(c.map(|level| level - RAMP_FROM));
        }
    }
    Ok(Map {
        w: along,
        h: lines,
        source,
    })
}

pub fn judge(lab: &Lab, plate: &Plate, look: Look) -> anyhow::Result<Vec<Finding>> {
    let Some((_, _, edge)) = KINDS.iter().find(|(id, _, _)| *id == plate.id) else {
        return Ok(Vec::new());
    };
    let look = Look { scale: 1., ..look };
    let mut out = Vec::new();
    let mut say = |rule: &str, got: f32, bad: bool, what: String| {
        if bad {
            out.push(Finding {
                rule: find(rule),
                state: "glass".into(),
                look: look.name(),
                what,
                got,
                limit: find(rule).limit,
            });
        }
    };
    for (paper, name) in [(Paper::RampX, "across"), (Paper::RampY, "down")] {
        let map = map(lab, plate, look, paper)?;
        let shift = |a: usize, line: usize| map.at(a, line)[1] - a as f32;
        let round = ROUND as usize;
        let middle = map.h / 2;
        // Lines that cross both straight sides, clear of the corners.
        let straight = round..map.h - round;
        let deep = 16..map.w.saturating_sub(16);
        let bend = (straight.clone())
            .flat_map(|l| deep.clone().map(move |a| (a, l)))
            .map(|(a, l)| shift(a, l).abs())
            .fold(0., f32::max);
        say(
            "glass.flat",
            bend,
            bend > find("glass.flat").limit + 0.51,
            format!("the middle bends {bend:.1} px {name}"),
        );
        let at_edge = (1..map.w / 2)
            .map(|a| shift(a, middle).abs())
            .fold(0., f32::max);
        match edge {
            Edge::Flat => say(
                "glass.flat",
                at_edge,
                at_edge > find("glass.flat").limit + 0.51,
                format!("the edge bends {at_edge:.1} px {name}"),
            ),
            Edge::Refracts => {
                // One pixel of bend is a line, not an edge: count how deep it goes.
                let wide = (1..map.w / 2)
                    .filter(|a| shift(*a, middle).abs() > 0.6)
                    .count();
                say(
                    "glass.bends",
                    at_edge,
                    at_edge < find("glass.bends").limit || wide < 3,
                    format!("the edge bends {at_edge:.1} px over {wide} px {name}"),
                );
            }
        }
        let curve = |from: usize, step: isize| -> String {
            let line = (0..18).map(|i| shift(from.saturating_add_signed(step * i), middle).round());
            line.map(|v| format!("{v:+}")).collect::<Vec<_>>().join(" ")
        };
        say(
            "glass.curve",
            at_edge,
            true,
            format!(
                "{name}, px each pixel is bent by, from the first edge in: {}; from the other: {}",
                curve(0, 1),
                curve(map.w - 1, -1)
            ),
        );
        // Every line, corners too, from just inside the shape.
        let (mut fold, mut crease, mut fringe) = (0f32, 0f32, 0f32);
        for line in 0..map.h {
            // A straight side is on whole pixels, so its first is glass; on a corner it may be half page.
            let inset = match corner_inset(line, map.h, ROUND) {
                depth if depth < 0.01 => 0,
                depth => depth as usize + 2,
            };
            let mut furthest = f32::MIN;
            for a in inset..map.w.saturating_sub(inset + 2) {
                let (here, next, after) = (
                    map.at(a, line)[1],
                    map.at(a + 1, line)[1],
                    map.at(a + 2, line)[1],
                );
                // However slowly it runs back: from the furthest place seen so far.
                furthest = furthest.max(here);
                fold = fold.max(furthest - next);
                crease = crease.max(((after - next) - (next - here)).abs());
                let c = map.at(a, line);
                fringe = fringe.max((c[0] - c[2]).abs());
            }
        }
        say(
            "glass.fold",
            fold,
            fold > 1.5,
            format!("the page runs {fold:.0} px backwards {name}"),
        );
        say(
            "glass.smooth",
            crease,
            crease > find("glass.smooth").limit + 1.,
            format!("the bend jumps by {crease:.0} px {name}"),
        );
        say(
            "glass.fringe",
            fringe,
            fringe > find("glass.fringe").limit,
            format!("red and blue are {fringe:.0} px apart {name}"),
        );
        let mirror = (straight)
            .flat_map(|l| (1..map.w / 2).map(move |a| (a, l)))
            .map(|(a, l)| (shift(a, l) + shift(map.w - 1 - a, l)).abs())
            .fold(0., f32::max);
        say(
            "glass.mirror",
            mirror,
            mirror > find("glass.mirror").limit + 0.51,
            format!("its two sides differ by {mirror:.1} px {name}"),
        );
    }
    for (paper, name, rule) in [
        (Paper::White, "white", "glass.edge.white"),
        (Paper::Black, "near-black", "glass.edge.black"),
    ] {
        let mut stage = lab.open(plate, Ask::default(), Look { paper, ..look })?;
        let (image, _) = stage.picture()?;
        let body = stage.body();
        let page = pixels::page(&image);
        for (side, side_name, _) in pixels::SIDES {
            let line = inwards(&image, body, side, 24);
            match edge {
                Edge::Refracts => {
                    let got = (line.iter().take(4))
                        .map(|c| contrast(*c, page))
                        .fold(1., f32::max);
                    say(
                        rule,
                        got,
                        got < find(rule).limit,
                        format!("its {side_name} edge is {got:.2} : 1 on {name}"),
                    );
                }
                Edge::Flat => {
                    let own = line[line.len() - 1];
                    // The first pixel may be half covered.
                    let got = (line.iter().skip(1))
                        .map(|c| levels(*c, own))
                        .fold(0., f32::max);
                    say(
                        "glass.rim",
                        got,
                        got > find("glass.rim").limit,
                        format!("its {side_name} edge has a rim {got:.0} levels strong on {name}"),
                    );
                }
            }
        }
    }
    Ok(out)
}

/// How far a rounded side starts in on `line` of `h`.
fn corner_inset(line: usize, h: usize, round: f32) -> f32 {
    let from_end = (line.min(h - 1 - line) as f32 + 0.5).min(round);
    round - (round * round - (round - from_end).powi(2)).max(0.).sqrt()
}

/// The colours from the middle of a side inwards.
fn inwards(
    image: &image::RgbaImage,
    body: Rect,
    side: pixels::Side,
    deep: i32,
) -> Vec<pixels::Colour> {
    use pixels::Side::*;
    let (cx, cy) = body.centre();
    (0..deep)
        .filter_map(|i| {
            let (x, y) = match side {
                Left => (body.x as i32 + i, cy as i32),
                Right => (body.right() as i32 - 1 - i, cy as i32),
                Top => (cx as i32, body.y as i32 + i),
                Bottom => (cx as i32, body.bottom() as i32 - 1 - i),
            };
            pixels::at(image, x, y)
        })
        .collect()
}
