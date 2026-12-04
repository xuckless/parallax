//! The icon element and the painter under it. [`Icon`] resolves its look (instance over [`IconTheme`] over default),
//! finds the drawing by name in the theme's set, and strokes it with GPUI's `PathBuilder`, scaled from the 24 grid to
//! the size with the box and the stroke snapped to whole device pixels.

use gpui::{
    App, Bounds, Global, Hsla, IntoElement, LineCap, LineJoin, Pixels, RenderOnce, SharedString,
    StrokeOptions, Styled as _, Window, canvas, point, px,
};

use crate::{
    IconColor, IconOverride, IconSet, IconStyle, Seg,
    morph::MORPHS,
    set::Paths,
    style::{GRID, snapped_stroke},
};

/// What the app's theme holds for icons: the set and the look every icon starts from. Install it with
/// `cx.set_global(theme)` (the widgets theme does it for `theme.parts.icons`).
#[derive(Clone, Debug, Default)]
pub struct IconTheme {
    pub set: IconSet,
    pub style: IconStyle,
}

impl Global for IconTheme {}

/// Where an icon's drawing comes from.
#[derive(Clone)]
enum Source {
    /// A name looked up in the theme's [`IconSet`].
    Name(SharedString),
    /// A drawing in hand (a morph frame, a one-off).
    Paths(Paths),
}

/// One icon. Build with [`icon`], [`Icon::paths`] or [`Icon::morph`].
#[derive(IntoElement, Clone)]
pub struct Icon {
    src: Source,
    over: IconOverride,
}

/// The icon called `name` in the theme's set (nothing is drawn, and a warning logged, for an unknown name).
pub fn icon(name: impl Into<SharedString>) -> Icon {
    Icon {
        src: Source::Name(name.into()),
        over: IconOverride::default(),
    }
}

impl Icon {
    /// An icon from a drawing in hand.
    pub fn paths(paths: Paths) -> Self {
        Self {
            src: Source::Paths(paths),
            over: IconOverride::default(),
        }
    }

    /// The icon between `a` and `b` at `t` (0 = `a`, 1 = `b`), from the pair in [`MORPHS`]. Without such a pair
    /// nothing is drawn and a warning logged (a morph is a drawn pair, not a guess).
    pub fn morph(a: &str, b: &str, t: f32) -> Self {
        let drawn = MORPHS
            .iter()
            .find_map(|p| p.at_named(a, b, t))
            .and_then(|r| r.map_err(|e| log::warn!("icons: morph {a}/{b}: {e}")).ok());
        Self::paths(drawn.unwrap_or_else(|| {
            log::warn!("icons: no morph pair {a} / {b}");
            Paths::from(Vec::new())
        }))
    }

    /// Instance override: side, logical px.
    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.over.size = Some(size.into());
        self
    }

    /// Instance override: stroke width at the 24 grid.
    pub fn stroke(mut self, stroke: f32) -> Self {
        self.over.stroke = Some(stroke);
        self
    }

    /// Instance override: a colour.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.over.color = Some(IconColor::Fixed(color.into()));
        self
    }

    /// Instance override: line end shape.
    pub fn cap(mut self, cap: LineCap) -> Self {
        self.over.cap = Some(cap);
        self
    }

    /// Instance override: corner shape.
    pub fn join(mut self, join: LineJoin) -> Self {
        self.over.join = Some(join);
        self
    }

    /// Several instance overrides at once.
    pub fn style(mut self, over: IconOverride) -> Self {
        self.over = over;
        self
    }
}

impl RenderOnce for Icon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.try_global::<IconTheme>().cloned().unwrap_or_default();
        let style = self.over.over(&theme.style);
        let color = match style.color {
            IconColor::Inherit => window.text_style().color,
            IconColor::Fixed(c) => c,
        };
        let paths = match self.src {
            Source::Paths(p) => p,
            Source::Name(name) => theme.set.get(&name).cloned().unwrap_or_else(|| {
                log::warn!("icons: no icon named `{name}`");
                Paths::from(Vec::new())
            }),
        };
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| paint_paths(&paths, bounds, &style, color, window),
        )
        .size(style.size)
        .flex_none()
    }
}

/// Strokes `paths` (24 grid) into `bounds`: the square is the style's size, centred in `bounds`, its side and origin
/// on whole device pixels; the stroke is [`snapped_stroke`] (whole device pixels, at least the minimum).
pub fn paint_paths(
    paths: &[Vec<Seg>],
    bounds: Bounds<Pixels>,
    style: &IconStyle,
    color: Hsla,
    window: &mut Window,
) {
    let dpr = window.scale_factor();
    let snap = |v: f32| (v * dpr).round() / dpr;
    let side = snap(f32::from(style.size));
    let origin = [
        snap(f32::from(bounds.origin.x) + (f32::from(bounds.size.width) - side) / 2.),
        snap(f32::from(bounds.origin.y) + (f32::from(bounds.size.height) - side) / 2.),
    ];
    let k = side / GRID;
    let at = |p: [f32; 2]| point(px(origin[0] + p[0] * k), px(origin[1] + p[1] * k));
    let width = snapped_stroke(style, side, dpr);
    for segs in paths {
        let mut b = gpui::PathBuilder::stroke(px(width)).with_style(gpui::PathStyle::Stroke(
            StrokeOptions {
                line_width: width,
                line_cap: style.cap,
                line_join: style.join,
                ..Default::default()
            },
        ));
        for seg in segs {
            match *seg {
                Seg::Move(p) => b.move_to(at(p)),
                Seg::Line(p) => b.line_to(at(p)),
                Seg::Quad([cx, cy, x, y]) => b.curve_to(at([x, y]), at([cx, cy])),
                Seg::Cubic([ax, ay, bx, by, x, y]) => {
                    b.cubic_bezier_to(at([x, y]), at([ax, ay]), at([bx, by]));
                }
                Seg::Arc(a) => b.arc_to(
                    point(px(a.r[0] * k), px(a.r[1] * k)),
                    px(a.rot),
                    a.large,
                    a.sweep,
                    at(a.to),
                ),
                Seg::Close => b.close(),
            }
        }
        if let Ok(path) = b.build() {
            window.paint_path(path, color);
        }
    }
}
