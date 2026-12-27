//! Painting a drawing with GPUI's paths and text.

use std::sync::Arc;

use kurbo::{Affine, BezPath, PathEl, Point};
use parallax::gpui::{
    App, FillOptions, FillRule as GpuiFillRule, LineCap, LineJoin, PathBuilder, PathStyle, Pixels,
    Rgba, SharedString, StrokeOptions, TextAlign, TextRun, Window, point, px,
};

use crate::drawing::{Anchor, Cap, Content, FillRule, Join, Look, Part, Pen, Property, outlines};

/// Less opaque or smaller than this is not painted.
const NOTHING: f64 = 0.001;

/// Paints `part` and what is in it: `outer` takes its units to the window's, `clip` is in the window's.
pub(crate) fn part(
    part: &Part,
    outer: Affine,
    clip: Option<&Arc<Vec<Point>>>,
    seconds: &impl Fn(usize) -> f64,
    window: &mut Window,
    cx: &mut App,
) {
    let (look, place) = part.pose(seconds);
    let opacity = look.number(Property::Opacity).clamp(0., 1.);
    let place = outer * place;
    if opacity < NOTHING || scale(place) < NOTHING {
        return;
    }
    let own_clip = part.clip.as_ref().map(|outline| {
        let own: Vec<Point> = outline.iter().map(|p| place * *p).collect();
        // Two convex outlines leave a convex one.
        Arc::new(clip.map_or_else(|| own.clone(), |outer| clip_area(&own, outer)))
    });
    let clip = own_clip.as_ref().or(clip);
    if clip.is_some_and(|outline| outline.len() < 3) {
        return;
    }
    window.with_element_opacity((opacity < 1.).then_some(opacity as f32), |window| {
        match &part.content {
            _ if !part.visible => {}
            Content::Group => {}
            Content::Path { path, dash_scale } => {
                let shape = Shape {
                    path,
                    dash_scale: *dash_scale,
                    pen: &part.pen,
                    look: &look,
                    place,
                    clip: clip.map(|outline| outline.as_slice()),
                };
                shape.fill(window);
                shape.stroke(window);
            }
            Content::Text { text, at } => {
                if let Some(colour) = look.paint(Property::Fill) {
                    paint_text(text, place, *at, &part.pen, colour, window, cx);
                }
            }
        }
        for child in &part.children {
            self::part(child, place, clip, seconds, window, cx);
        }
    });
}

/// How much larger `place` makes things: for the width of lines, which GPUI draws the same all round.
fn scale(place: Affine) -> f64 {
    place.determinant().abs().sqrt()
}

fn to_window(p: Point) -> parallax::gpui::Point<Pixels> {
    point(px(p.x as f32), px(p.y as f32))
}

struct Shape<'a> {
    path: &'a BezPath,
    dash_scale: f64,
    pen: &'a Pen,
    look: &'a Look,
    place: Affine,
    clip: Option<&'a [Point]>,
}

impl Shape<'_> {
    fn fill(&self, window: &mut Window) {
        let Some(colour) = self.look.paint(Property::Fill) else {
            return;
        };
        let rule = match self.pen.fill_rule {
            FillRule::NonZero => GpuiFillRule::NonZero,
            FillRule::EvenOdd => GpuiFillRule::EvenOdd,
        };
        let options = FillOptions { fill_rule: rule };
        let mut builder = PathBuilder::fill().with_style(PathStyle::Fill(options));
        match self.clip {
            None => trace(&mut builder, self.path.iter(), self.place),
            Some(clip) => {
                for outline in outlines(&(self.place * self.path)) {
                    let inside: Vec<_> = clip_area(&outline, clip)
                        .into_iter()
                        .map(to_window)
                        .collect();
                    if inside.len() > 2 {
                        builder.add_polygon(&inside, true);
                    }
                }
            }
        }
        finish(builder, colour, window);
    }

    fn stroke(&self, window: &mut Window) {
        let Some(colour) = self.look.paint(Property::Stroke) else {
            return;
        };
        let width = self.look.number(Property::StrokeWidth) * scale(self.place);
        if width < NOTHING {
            return;
        }
        let options = StrokeOptions {
            line_width: width as f32,
            miter_limit: self.pen.miter_limit.max(1.) as f32,
            line_cap: match self.pen.cap {
                Cap::Butt => LineCap::Butt,
                Cap::Round => LineCap::Round,
                Cap::Square => LineCap::Square,
            },
            line_join: match self.pen.join {
                Join::Miter => LineJoin::Miter,
                Join::Round => LineJoin::Round,
                Join::Bevel => LineJoin::Bevel,
            },
        };
        let mut builder =
            PathBuilder::stroke(px(width as f32)).with_style(PathStyle::Stroke(options));
        let dashed = self.dashed();
        let path = dashed.as_ref().unwrap_or(self.path);
        match self.clip {
            None => trace(&mut builder, path.iter(), self.place),
            Some(clip) => {
                for line in outlines(&(self.place * path)) {
                    for piece in clip_line(&line, clip) {
                        let piece: Vec<_> = piece.into_iter().map(to_window).collect();
                        builder.add_polygon(&piece, false);
                    }
                }
            }
        }
        finish(builder, colour, window);
    }

    /// The path cut into its dashes; `None` when it has none.
    fn dashed(&self) -> Option<BezPath> {
        let dashes: Vec<f64> = self
            .pen
            .dashes
            .iter()
            .map(|d| d * self.dash_scale)
            .collect();
        let period: f64 = dashes.iter().sum();
        if period <= 0. {
            return None;
        }
        let offset = self.look.number(Property::DashOffset) * self.dash_scale;
        Some(kurbo::dash(self.path.iter(), offset.rem_euclid(period), &dashes).collect())
    }
}

/// A path too large or too odd to build is not painted.
fn finish(builder: PathBuilder, colour: Rgba, window: &mut Window) {
    if let Ok(path) = builder.build() {
        window.paint_path(path, colour);
    }
}

fn trace(builder: &mut PathBuilder, path: impl Iterator<Item = PathEl>, place: Affine) {
    for el in path {
        match place * el {
            PathEl::MoveTo(p) => builder.move_to(to_window(p)),
            PathEl::LineTo(p) => builder.line_to(to_window(p)),
            PathEl::QuadTo(c, p) => builder.curve_to(to_window(p), to_window(c)),
            PathEl::CurveTo(a, b, p) => {
                builder.cubic_bezier_to(to_window(p), to_window(a), to_window(b));
            }
            PathEl::ClosePath => builder.close(),
        }
    }
}

/// Upright and in one size, wherever `place` puts it: GPUI draws text along the x axis only.
fn paint_text(
    text: &SharedString,
    place: Affine,
    at: Point,
    pen: &Pen,
    colour: Rgba,
    window: &mut Window,
    cx: &mut App,
) {
    if text.is_empty() {
        return;
    }
    let mut font = window.text_style().font();
    font.weight = pen.font_weight;
    if let Some(family) = &pen.font_family {
        font.family = family.clone();
    }
    let run = TextRun {
        len: text.len(),
        font,
        color: colour.into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let size = px((pen.font_size * scale(place)) as f32);
    let line = window
        .text_system()
        .shape_line(text.clone(), size, &[run], None);
    let before = match pen.anchor {
        Anchor::Start => px(0.),
        Anchor::Middle => line.width / 2.,
        Anchor::End => line.width,
    };
    let baseline = to_window(place * at);
    let top_left = point(baseline.x - before, baseline.y - line.ascent);
    let height = line.ascent + line.descent;
    // It fails only when a glyph can't be drawn, and then the rest of the drawing still counts.
    if let Err(error) = line.paint(top_left, height, TextAlign::Left, None, window, cx) {
        log::warn!("animated-svg: text not painted: {error:#}");
    }
}

/// Which side of each edge of `outline` is inside: 1 or -1.
fn winding(outline: &[Point]) -> f64 {
    let next = outline.iter().cycle().skip(1);
    let area: f64 = outline
        .iter()
        .zip(next)
        .map(|(a, b)| a.to_vec2().cross(b.to_vec2()))
        .sum();
    area.signum()
}

/// How far inside the edge from `a` to `b` the point is; negative outside.
fn inside(p: Point, (a, b): (Point, Point), winding: f64) -> f64 {
    (b - a).cross(p - a) * winding
}

fn edges(outline: &[Point]) -> impl Iterator<Item = (Point, Point)> {
    let next = outline.iter().cycle().skip(1);
    outline.iter().copied().zip(next.copied())
}

/// What is left of a filled outline inside a convex one (Sutherland and Hodgman).
fn clip_area(outline: &[Point], to: &[Point]) -> Vec<Point> {
    let winding = winding(to);
    edges(to).fold(outline.to_vec(), |left, edge| {
        let mut out = Vec::with_capacity(left.len() + 1);
        for (p, q) in edges(&left) {
            let (from, until) = (inside(p, edge, winding), inside(q, edge, winding));
            if from >= 0. {
                out.push(p);
            }
            if (from >= 0.) != (until >= 0.) {
                out.push(p.lerp(q, from / (from - until)));
            }
        }
        out
    })
}

/// The pieces of a line inside a convex outline.
fn clip_line(line: &[Point], to: &[Point]) -> Vec<Vec<Point>> {
    let winding = winding(to);
    let mut out: Vec<Vec<Point>> = Vec::new();
    for pair in line.windows(2) {
        let &[p, q] = pair else { continue };
        // The part of p → q that is inside every edge.
        let (mut start, mut end) = (0f64, 1f64);
        for edge in edges(to) {
            let (from, until) = (inside(p, edge, winding), inside(q, edge, winding));
            match (from >= 0., until >= 0.) {
                (true, true) => {}
                (false, false) => end = -1.,
                (false, true) => start = start.max(from / (from - until)),
                (true, false) => end = end.min(from / (from - until)),
            }
        }
        if start >= end {
            continue;
        }
        match out.last_mut() {
            Some(piece) if start == 0. && piece.last() == Some(&p) => piece.push(p.lerp(q, end)),
            _ => out.push(vec![p.lerp(q, start), p.lerp(q, end)]),
        }
    }
    out
}
