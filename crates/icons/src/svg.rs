//! An SVG as people export it (Figma, Illustrator, Inkscape) → an icon's drawing: any `viewBox`, groups, transforms, classes
//! and `<use>`, strokes and fills in one colour. usvg, which GPUI draws SVG with, reads it; this keeps what an icon can hold
//! and names what it cannot ([`Error::Unsupported`], [`Error::Colours`]).

use std::sync::Arc;

use gpui::{FillRule, LineCap, LineJoin};
use usvg::tiny_skia_path::PathSegment;

use crate::{
    Error,
    path::{Seg, parse_path},
    set::{Paths, SHAPES, attr, shape_to_d, tags},
};

/// How a path of a drawing is painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mark {
    Line(Look),
    Fill(FillRule),
    /// A line, in the icon's style, along the outline of what the drawing fills: the two go to another drawing as one.
    Rim,
}

/// How a line looks; where it does not say, as the icon's [`IconStyle`](crate::IconStyle) does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Look {
    /// In units of the drawing's grid.
    pub(crate) width: Option<f32>,
    pub(crate) cap: Option<LineCap>,
    pub(crate) join: Option<LineJoin>,
}

/// One for each path of a drawing; a drawing without them is lines in the icon's own style, as Lucide's are.
pub(crate) type Marks = Arc<[Mark]>;

/// Elements an icon cannot hold, and what to do about each. To name another, add a row.
const REFUSED: &[(&str, &str)] = &[
    ("text", "turn it into outlines"),
    ("image", "an icon is paths; draw a picture with gpui's img"),
    ("foreignObject", "an icon is paths"),
    ("feImage", "an icon has no filters"),
    (
        "animate",
        "the plugin parallax-animated-svg plays CSS animations",
    ),
    (
        "animateTransform",
        "the plugin parallax-animated-svg plays CSS animations",
    ),
    (
        "animateMotion",
        "the plugin parallax-animated-svg plays CSS animations",
    ),
];

fn unsupported(what: impl Into<String>, instead: &'static str) -> Error {
    Error::Unsupported {
        what: what.into(),
        instead,
    }
}

/// The drawing in `svg` on a `grid` x `grid` grid: its longer side fills the grid, the shorter is centred. `filled`: a file
/// that names no paint is filled, as SVG has it, not lines.
pub(crate) fn read(svg: &str, grid: f32, filled: bool) -> Result<(Paths, Option<Marks>), Error> {
    // usvg skips what it cannot read; here that is an error.
    let mut root = "";
    for (name, attrs) in tags(svg) {
        if let Some((what, instead)) = REFUSED.iter().find(|(what, _)| *what == name) {
            return Err(unsupported(format!("<{what}>"), instead));
        }
        if name == "svg" && root.is_empty() {
            root = attrs;
        }
        if let Some(&element) = SHAPES.iter().find(|shape| **shape == name) {
            parse_path(&shape_to_d(element, attrs)?)?;
        }
    }
    let namespaced = match (svg.contains("<svg"), svg.contains("xmlns=")) {
        (true, true) => svg.to_string(),
        (true, false) => svg.replacen("<svg", "<svg xmlns=\"http://www.w3.org/2000/svg\"", 1),
        _ => format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {grid} {grid}\">{svg}</svg>"
        ),
    };
    let mut options = usvg::Options::default();
    // A file that names no paint at all is lines, as Lucide's paths are, unless the caller wants SVG's own black fill.
    if !filled && !svg.contains("fill") && !svg.contains("stroke") {
        options.style_sheet = Some("svg { fill: none; stroke: #000 }".into());
    }
    let tree = usvg::Tree::from_str(&namespaced, &options, &usvg::Resolvers::default())
        .map_err(|error| Error::Svg(error.to_string()))?;
    let sized = ["viewBox", "width"]
        .iter()
        .any(|key| attr(root, key).is_some());
    let (w, h) = match sized {
        true => (tree.size().width(), tree.size().height()),
        false => (grid, grid),
    };
    let scale = grid / w.max(h);
    let mut reader = Reader {
        scale,
        shift: [(grid - w * scale) / 2., (grid - h * scale) / 2.],
        shapes: Vec::new(),
        colour: None,
    };
    reader.group(tree.root())?;
    let (paths, marks): (Vec<Vec<Seg>>, Vec<Mark>) = reader.shapes.into_iter().unzip();
    let first = marks.first().copied().ok_or(Error::Empty)?;
    // Lines all alike are a line icon: it takes the theme's stroke, so it has one weight with the icons beside it.
    let alike = matches!(first, Mark::Line(_)) && marks.iter().all(|mark| same(mark, &first));
    Ok((paths.into(), (!alike).then(|| marks.into())))
}

fn same(a: &Mark, b: &Mark) -> bool {
    match (a, b) {
        (Mark::Line(a), Mark::Line(b)) => {
            let off = a.width.unwrap_or(0.) - b.width.unwrap_or(0.);
            off.abs() < 1e-3 && a.cap == b.cap && a.join == b.join
        }
        _ => a == b,
    }
}

struct Reader {
    scale: f32,
    shift: [f32; 2],
    shapes: Vec<(Vec<Seg>, Mark)>,
    colour: Option<usvg::Color>,
}

impl Reader {
    fn group(&mut self, group: &usvg::Group) -> Result<(), Error> {
        let refused = [
            (
                group.opacity().get() < 1.,
                "opacity",
                "an icon is one flat colour",
            ),
            (
                group.blend_mode() != usvg::BlendMode::Normal,
                "mix-blend-mode",
                "an icon is one flat colour",
            ),
            (
                group.mask().is_some(),
                "mask",
                "cut the shape itself (flatten or outline it)",
            ),
            (
                !group.filters().is_empty(),
                "filter",
                "an icon has no shadows or blurs",
            ),
            (
                group.clip_path().is_some_and(|clip| cuts(clip, group)),
                "clip-path",
                "cut the shape itself (flatten it)",
            ),
        ];
        if let Some((_, what, instead)) = refused.into_iter().find(|row| row.0) {
            return Err(unsupported(what, instead));
        }
        for node in group.children() {
            match node {
                usvg::Node::Group(group) => self.group(group)?,
                usvg::Node::Path(path) => self.path(path)?,
                usvg::Node::Image(_) => return Err(unsupported("<image>", REFUSED[1].1)),
                // Only with usvg's fonts, which are off here; <text> is refused above.
                #[allow(
                    unreachable_patterns,
                    reason = "a node kind of a usvg feature GPUI turns on"
                )]
                _ => return Err(unsupported("<text>", REFUSED[0].1)),
            }
        }
        Ok(())
    }

    fn path(&mut self, path: &usvg::Path) -> Result<(), Error> {
        if !path.is_visible() {
            return Ok(());
        }
        let to = path.abs_transform();
        let at = |x: f32, y: f32| {
            let on = [to.sx * x + to.kx * y + to.tx, to.ky * x + to.sy * y + to.ty];
            [
                on[0] * self.scale + self.shift[0],
                on[1] * self.scale + self.shift[1],
            ]
        };
        let segs: Vec<Seg> = path
            .data()
            .segments()
            .map(|segment| match segment {
                PathSegment::MoveTo(p) => Seg::Move(at(p.x, p.y)),
                PathSegment::LineTo(p) => Seg::Line(at(p.x, p.y)),
                PathSegment::QuadTo(c, p) => {
                    let (c, p) = (at(c.x, c.y), at(p.x, p.y));
                    Seg::Quad([c[0], c[1], p[0], p[1]])
                }
                PathSegment::CubicTo(a, b, p) => {
                    let (a, b, p) = (at(a.x, a.y), at(b.x, b.y), at(p.x, p.y));
                    Seg::Cubic([a[0], a[1], b[0], b[1], p[0], p[1]])
                }
                PathSegment::Close => Seg::Close,
            })
            .collect();
        let mut marks = Vec::new();
        if let Some(fill) = path.fill()
            && self.paint(fill.paint(), fill.opacity().get())?
        {
            marks.push(Mark::Fill(match fill.rule() {
                usvg::FillRule::NonZero => FillRule::NonZero,
                usvg::FillRule::EvenOdd => FillRule::EvenOdd,
            }));
        }
        if let Some(stroke) = path.stroke()
            && self.paint(stroke.paint(), stroke.opacity().get())?
        {
            if stroke.dasharray().is_some() {
                return Err(unsupported(
                    "stroke-dasharray",
                    "draw each dash, or outline the stroke",
                ));
            }
            // How much longer the transform makes a step across and one down, and how upright they stay.
            let (across, down) = (to.sx.hypot(to.ky), to.kx.hypot(to.sy));
            let lean = (to.sx * to.kx + to.ky * to.sy).abs();
            if (across - down).abs() > 0.01 * across.max(down) || lean > 0.01 * across * down {
                return Err(unsupported(
                    "a stroke under an uneven scale or a skew",
                    "outline the stroke",
                ));
            }
            marks.push(Mark::Line(Look {
                width: Some(stroke.width().get() * across * self.scale),
                cap: Some(match stroke.linecap() {
                    usvg::LineCap::Butt => LineCap::Butt,
                    usvg::LineCap::Round => LineCap::Round,
                    usvg::LineCap::Square => LineCap::Square,
                }),
                join: Some(match stroke.linejoin() {
                    usvg::LineJoin::Miter => LineJoin::Miter,
                    usvg::LineJoin::MiterClip => LineJoin::MiterClip,
                    usvg::LineJoin::Round => LineJoin::Round,
                    usvg::LineJoin::Bevel => LineJoin::Bevel,
                }),
            }));
        }
        self.shapes
            .extend(marks.into_iter().map(|mark| (segs.clone(), mark)));
        Ok(())
    }

    /// Whether `paint` is seen; an error when it is not the one colour of the drawing.
    fn paint(&mut self, paint: &usvg::Paint, opacity: f32) -> Result<bool, Error> {
        if opacity <= 0. {
            return Ok(false);
        }
        if opacity < 1. {
            return Err(unsupported("opacity", "an icon is one flat colour"));
        }
        let usvg::Paint::Color(colour) = paint else {
            return Err(unsupported(
                "a gradient or pattern",
                "an icon is one flat colour; draw this file with gpui's img",
            ));
        };
        let first = *self.colour.get_or_insert(*colour);
        let hex = |c: usvg::Color| format!("#{:02x}{:02x}{:02x}", c.red, c.green, c.blue);
        match first == *colour {
            true => Ok(true),
            false => Err(Error::Colours {
                first: hex(first),
                second: hex(*colour),
            }),
        }
    }
}

/// Whether `clip` takes anything from `group`: the frame Figma puts round a drawing does not.
fn cuts(clip: &usvg::ClipPath, group: &usvg::Group) -> bool {
    let [usvg::Node::Path(frame)] = clip.root().children() else {
        return true;
    };
    let straight = frame
        .data()
        .segments()
        .all(|segment| !matches!(segment, PathSegment::QuadTo(..) | PathSegment::CubicTo(..)));
    let to = group.abs_transform().pre_concat(clip.transform());
    let (Some(frame_box), Some(ink)) = (
        frame
            .data()
            .bounds()
            .transform(frame.abs_transform().post_concat(to)),
        group.abs_stroke_bounding_box(),
    ) else {
        return true;
    };
    // A rectangle: its corners are all there is of it.
    let corners = frame.data().points().iter().all(|p| {
        let b = frame.data().bounds();
        (p.x == b.left() || p.x == b.right()) && (p.y == b.top() || p.y == b.bottom())
    });
    let slack = 0.01 * ink.width().max(ink.height());
    let holds = frame_box.left() <= ink.left() + slack
        && frame_box.top() <= ink.top() + slack
        && frame_box.right() >= ink.right() - slack
        && frame_box.bottom() >= ink.bottom() - slack;
    !(straight && corners && holds && clip.clip_path().is_none())
}
