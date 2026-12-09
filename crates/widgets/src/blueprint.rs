//! Blueprint painters: the widget harness's rulers, hairlines, labels, part outlines and pixel-grid check, shared
//! with the layout inspector (docs/inspector.md). Moved here from examples/widget-harness/src/harness.rs and
//! timeline.rs, so both draw with one set. They paint straight into the scene from a `canvas` paint closure, in
//! window coordinates, and cost nothing unless called.

use gpui::{
    App, Axis, Bounds, Hsla, Pixels, Point, TextAlign, TextRun, Window, fill, outline, point, px,
    rgb, rgba, size,
};

/// A ruler's colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RulerInk {
    /// The ruler's band.
    pub ground: Hsla,
    /// Its ticks.
    pub tick: Hsla,
    /// Its numbers.
    pub text: Hsla,
    /// The pointer's mark.
    pub cursor: Hsla,
}

impl RulerInk {
    /// The harness's blueprint inks, on a dark or a light page.
    pub fn blueprint(dark: bool) -> Self {
        let c = |v: u32| -> Hsla { rgb(v).into() };
        let a = |v: u32| -> Hsla { rgba(v).into() };
        match dark {
            true => Self {
                ground: c(0x061a30),
                tick: a(0xb4d2ffaa),
                text: c(0xa8c8f0),
                cursor: c(0xff6b3d),
            },
            false => Self {
                ground: c(0xd5e4f4),
                tick: a(0x1d4a80aa),
                text: c(0x1d4a80),
                cursor: c(0xe8452a),
            },
        }
    }
}

/// Logical px between ticks: a tick every 10, a mid tick every 50, a numbered major tick every 100.
const TICK_STEP: f32 = 10.;
/// (every n-th tick, its length in logical px). The first row that divides a tick's index wins; add a row for a new
/// tick class.
const TICKS: [(i32, f32); 3] = [(10, 14.), (5, 9.), (1, 5.)];
/// A ruler number's size: small enough to sit above a 14 px major tick in a 20 px ruler.
const RULER_LABEL: f32 = 9.;

/// A label's line height, in text sizes: the harness's, inside the 1.3–1.5 UI band.
pub const LABEL_LINE: f32 = 1.3;

/// A 1-device-pixel line on whole pixels: a quad, so it is crisp.
pub fn hair(window: &mut Window, b: Bounds<Pixels>, color: Hsla) {
    window.paint_quad(fill(b, color));
}

/// One line of text at `at` (its top-left), `size` px, on `ground` when given (a box a fifth of the text size wider
/// on each side, so the text never touches its edge); returns the text's width.
pub fn label(
    window: &mut Window,
    cx: &mut App,
    at: Point<Pixels>,
    s: &str,
    size_px: f32,
    color: Hsla,
    ground: Option<Hsla>,
) -> Pixels {
    let run = TextRun {
        len: s.len(),
        font: window.text_style().font(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shaped = window
        .text_system()
        .shape_line(s.to_string().into(), px(size_px), &[run], None);
    let width = shaped.width;
    let line = px(size_px * LABEL_LINE);
    let at = match ground {
        Some(ground) => {
            let pad = px(size_px / 5.);
            window.paint_quad(fill(Bounds::new(at, size(width + pad * 2., line)), ground));
            point(at.x + pad, at.y)
        }
        None => at,
    };
    let _ = shaped.paint(at, line, TextAlign::Left, None, window, cx);
    width
}

/// An outline one device pixel outside `b`, so the box's own edge pixels stay visible.
pub fn outline_outside(window: &mut Window, b: Bounds<Pixels>, color: Hsla) {
    let one = px(1. / window.scale_factor());
    window.paint_quad(outline(b.dilate(one), color, Default::default()));
}

/// The first edge of `b` (device px) off the device-pixel grid, by more than float noise.
pub fn off_grid_edge(b: &Bounds<f32>) -> Option<f32> {
    const EPS: f32 = 1e-3;
    [
        b.origin.x,
        b.origin.y,
        b.origin.x + b.size.width,
        b.origin.y + b.size.height,
    ]
    .into_iter()
    .find(|e| (*e - e.round()).abs() > EPS)
}

/// A ruler along `axis` filling `bounds`, numbered in device px from `origin` (the coordinate along the axis that
/// reads 0), with the pointer's position marked.
pub fn paint_ruler(
    window: &mut Window,
    cx: &mut App,
    bounds: Bounds<Pixels>,
    axis: Axis,
    origin: Pixels,
    cursor: Option<Point<Pixels>>,
    ink: &RulerInk,
) {
    let s = window.scale_factor();
    window.paint_quad(fill(bounds, ink.ground));
    let one = px(1. / s);
    let (start, len, thick) = match axis {
        Axis::Vertical => (bounds.origin.y, bounds.size.height, bounds.size.width),
        Axis::Horizontal => (bounds.origin.x, bounds.size.width, bounds.size.height),
    };
    let (start, len, thick, o) = (
        f32::from(start),
        f32::from(len),
        f32::from(thick),
        f32::from(origin),
    );
    let (bx, by) = (bounds.origin.x, bounds.origin.y);
    let mut v = o - ((o - start) / TICK_STEP).floor() * TICK_STEP;
    while v < start + len {
        let n = ((v - o) / TICK_STEP).round() as i32;
        let tick = TICKS
            .iter()
            .find(|(every, _)| n % every == 0)
            .map_or(0., |(_, l)| *l);
        let b = match axis {
            Axis::Vertical => Bounds::new(point(bx + px(thick - tick), px(v)), size(px(tick), one)),
            Axis::Horizontal => {
                Bounds::new(point(px(v), by + px(thick - tick)), size(one, px(tick)))
            }
        };
        hair(window, b, ink.tick);
        if n % TICKS[0].0 == 0 {
            let at = match axis {
                Axis::Vertical => point(bx + px(1.), px(v + 2.)),
                Axis::Horizontal => point(px(v + 3.), by),
            };
            let number = format!("{}", ((v - o) * s).round());
            label(window, cx, at, &number, RULER_LABEL, ink.text, None);
        }
        v += TICK_STEP;
    }
    if let Some(p) = cursor {
        let b = match axis {
            Axis::Vertical => Bounds::new(point(bx, p.y), size(px(thick), one)),
            Axis::Horizontal => Bounds::new(point(p.x, by), size(one, px(thick))),
        };
        hair(window, b, ink.cursor);
    }
}
