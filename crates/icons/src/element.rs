//! The icon element and the painter under it. [`Icon`] resolves its look (instance over [`IconTheme`] over default),
//! finds the drawing by name in the theme's set, and strokes it with GPUI's `PathBuilder`, scaled from the 24 grid to
//! the size with the box snapped to whole device pixels and the stroke scaled with it.

use std::{cell::RefCell, collections::HashMap, sync::Arc};

use gpui::{
    App, Bounds, Element, ElementId, Global, GlobalElementId, Hsla, InspectorElementId,
    IntoElement, LayoutId, LineCap, LineJoin, Path, Pixels, RenderOnce, SharedString,
    StrokeOptions, Style, Window, point, px,
};

use crate::{
    IconColor, IconOverride, IconSet, IconStyle, Seg,
    filled::{Filled, filled},
    morph::MORPHS,
    set::Paths,
    style::{GRID, stroke_width_on_grid},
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
#[derive(Clone)]
pub struct Icon {
    src: Source,
    over: IconOverride,
    /// How far it is on its way to its chosen look, and that look's stroke over its own ([`Icon::chosen`]).
    chosen: Option<(f32, f32)>,
}

/// The icon called `name` in the theme's set (nothing is drawn, and a warning logged, for an unknown name).
pub fn icon(name: impl Into<SharedString>) -> Icon {
    Icon {
        src: Source::Name(name.into()),
        over: IconOverride::default(),
        chosen: None,
    }
}

impl Icon {
    /// An icon from a drawing in hand.
    pub fn paths(paths: Paths) -> Self {
        Self {
            src: Source::Paths(paths),
            over: IconOverride::default(),
            chosen: None,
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

    /// Instance override: stroke width in grid units (the set's grid, 24 by default).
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

    /// `base` for what this icon does not set itself. An icon is its own element, so a widget that was given one as an
    /// `AnyElement` finds it (`downcast_mut::<Icon>()`) and dresses it so: a tab bar's chosen item thickens its icon.
    pub fn or(&mut self, base: IconOverride) {
        let own = self.over;
        self.over = IconOverride {
            size: own.size.or(base.size),
            stroke: own.stroke.or(base.stroke),
            cap: own.cap.or(base.cap),
            join: own.join.or(base.join),
            color: own.color.or(base.color),
            min_stroke_device_px: own.min_stroke_device_px.or(base.min_stroke_device_px),
        };
    }

    /// `amount` (0 to 1) of the way to its chosen look: filled, what stood inside its outline left as gaps. An icon that
    /// no longer reads when filled (a magnifier), or with no closed outline, gets lines `stroke` times as thick instead.
    pub fn chosen(mut self, amount: f32, stroke: f32) -> Self {
        self.chosen = Some((amount.clamp(0., 1.), stroke));
        self
    }

    /// Several instance overrides at once.
    pub fn style(mut self, over: IconOverride) -> Self {
        self.over = over;
        self
    }
}

impl RenderOnce for Icon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self
    }
}

impl Element for Icon {
    /// The look the icon was laid out with, its colour resolved.
    type RequestLayoutState = (IconStyle, Hsla);
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, (IconStyle, Hsla)) {
        let base = cx.try_global::<IconTheme>().map(|theme| theme.style);
        let style = self.over.over(&base.unwrap_or_default());
        let color = match style.color {
            IconColor::Inherit => window.text_style().color,
            IconColor::Fixed(c) => c,
        };
        let layout = Style {
            size: gpui::size(style.size.into(), style.size.into()),
            flex_grow: 0.,
            flex_shrink: 0.,
            ..Style::default()
        };
        (window.request_layout(layout, [], cx), (style, color))
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (IconStyle, Hsla),
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (style, color): &mut (IconStyle, Hsla),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let theme = cx.try_global::<IconTheme>().cloned().unwrap_or_default();
        // A name's grid is its set's (the app's drawings) or Lucide's; drawn paths and morphs are on Lucide's.
        let (paths, grid) = match &self.src {
            Source::Paths(p) => (p.clone(), GRID),
            Source::Name(name) => (
                theme.set.get(name).cloned().unwrap_or_else(|| {
                    log::warn!("icons: no icon named `{name}`");
                    Paths::from(Vec::new())
                }),
                theme.set.grid_of(name),
            ),
        };
        let lines = |style: &IconStyle, color: Hsla, window: &mut Window| {
            paint_paths_on_grid(&paths, grid, bounds, style, color, window)
        };
        let drawing = fingerprint(&paths);
        match self.chosen {
            None | Some((0., _)) => lines(style, *color, window),
            Some((amount, stroke)) => match filled(drawing, &paths) {
                None => {
                    let mut style = *style;
                    style.stroke *= 1. + (stroke - 1.) * amount;
                    lines(&style, *color, window)
                }
                // The fill grows from the middle out to the outline, which stays: the filled form's own lines come
                // over the icon's before those go.
                Some(form) => {
                    if amount < 1. {
                        lines(style, color.opacity((2. - 2. * amount).min(1.)), window);
                    }
                    paint_fill(&form, amount, drawing, grid, bounds, style, *color, window);
                    let color = color.opacity((2. * amount).min(1.));
                    paint_paths_on_grid(&form.lines, grid, bounds, style, color, window);
                }
            },
        }
    }
}

/// Strokes `paths` (24 grid) into `bounds`: the square is the style's size, centred in `bounds`, its side and origin
/// on whole device pixels; the stroke is `stroke_width` (scaled with the icon, at least the minimum).
pub fn paint_paths(
    paths: &[Vec<Seg>],
    bounds: Bounds<Pixels>,
    style: &IconStyle,
    color: Hsla,
    window: &mut Window,
) {
    paint_paths_on_grid(paths, GRID, bounds, style, color, window)
}

/// [`paint_paths`] for `paths` drawn on a `grid` x `grid` grid ([`IconSet::with_grid`]).
pub fn paint_paths_on_grid(
    paths: &[Vec<Seg>],
    grid: f32,
    bounds: Bounds<Pixels>,
    style: &IconStyle,
    color: Hsla,
    window: &mut Window,
) {
    let dpr = window.scale_factor();
    let (origin, side) = square(bounds, style, dpr);
    let k = side / grid;
    let at = |p: [f32; 2]| point(px(origin[0] + p[0] * k), px(origin[1] + p[1] * k));
    let width = stroke_width_on_grid(style, side, grid, dpr);
    // The built (tessellated) paths for this drawing at this snapped geometry, reused across frames:
    // a repaint for something else on screen strokes no icon that stayed put. One that moved (a scroll) builds again,
    // as its curves hold window positions.
    let key = PathKey::for_paint(paths, grid, origin, side, width, style);
    let built = cached(key, || {
        let mut built_paths = Vec::new();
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
                built_paths.push(path);
            }
        }
        built_paths
    });
    for path in built.iter() {
        window.paint_path(path.clone(), color);
    }
}

/// The square an icon of `style` takes in `bounds`, on whole device pixels: its origin and side.
fn square(bounds: Bounds<Pixels>, style: &IconStyle, dpr: f32) -> ([f32; 2], f32) {
    let snap = |v: f32| (v * dpr).round() / dpr;
    let side = snap(f32::from(style.size));
    let origin = [
        snap(f32::from(bounds.origin.x) + (f32::from(bounds.size.width) - side) / 2.),
        snap(f32::from(bounds.origin.y) + (f32::from(bounds.size.height) - side) / 2.),
    ];
    (origin, side)
}

/// Fills a filled form's polygons, `grown` (0 to 1) of their size about the drawing's middle, in the square its lines are
/// stroked in.
#[allow(clippy::too_many_arguments, reason = "paint_paths_on_grid's, and two")]
fn paint_fill(
    form: &Filled,
    grown: f32,
    drawing: u64,
    grid: f32,
    bounds: Bounds<Pixels>,
    style: &IconStyle,
    color: Hsla,
    window: &mut Window,
) {
    let (origin, side) = square(bounds, style, window.scale_factor());
    let k = side / grid;
    // Kept as a stroke's paths are; no stroke is 0 wide.
    let key = PathKey {
        fingerprint: drawing,
        ..PathKey::for_paint(&[], grid, origin, side, 0., style)
    };
    let middle = grid / 2.;
    let at = |v: f32, origin: f32| px(origin + (middle + (v - middle) * grown) * k);
    let build = || {
        // Even-odd, GPUI's default: a hole is a polygon inside a polygon.
        let mut b = gpui::PathBuilder::fill();
        for polygon in &form.fill {
            for (ix, p) in polygon.iter().enumerate() {
                let at = point(at(p[0], origin[0]), at(p[1], origin[1]));
                match ix {
                    0 => b.move_to(at),
                    _ => b.line_to(at),
                }
            }
            b.close();
        }
        b.build().into_iter().collect()
    };
    // A fill on its way is another every frame: only the whole one is kept.
    let built = match grown {
        1. => cached(key, build),
        _ => build().into(),
    };
    for path in built.iter() {
        window.paint_path(path.clone(), color);
    }
}

/// The paths `build` makes for `key`, from the cache once made.
fn cached(key: PathKey, build: impl FnOnce() -> Vec<Path>) -> Arc<[Path]> {
    if let Some(built) = PATH_CACHE.with_borrow(|cache| cache.get(&key)) {
        return built;
    }
    let built: Arc<[Path]> = build().into();
    PATH_CACHE.with_borrow_mut(|cache| cache.insert(key, built.clone()));
    built
}

/// What a built icon path depends on: the drawing's content (a fingerprint, so a freed drawing's address
/// reused by another cannot hit) and the snapped geometry. Colour is not here: it is the
/// paint call's, not the path's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct PathKey {
    fingerprint: u64,
    grid: u32,
    /// Logical, as the built path is: the same device square at another scale factor is another path.
    origin: [u32; 2],
    side: u32,
    width: u32,
    cap: u8,
    join: u8,
}

impl PathKey {
    fn for_paint(
        paths: &[Vec<Seg>],
        grid: f32,
        origin: [f32; 2],
        side: f32,
        width: f32,
        style: &IconStyle,
    ) -> Self {
        // One arm per variant the key can hold; a new cap/join adds its arm here.
        fn cap_tag(cap: LineCap) -> u8 {
            match cap {
                LineCap::Butt => 0,
                LineCap::Round => 1,
                LineCap::Square => 2,
            }
        }
        fn join_tag(join: LineJoin) -> u8 {
            match join {
                LineJoin::Miter => 0,
                LineJoin::Round => 1,
                LineJoin::Bevel => 2,
                LineJoin::MiterClip => 3,
            }
        }
        Self {
            fingerprint: fingerprint(paths),
            grid: grid.to_bits(),
            origin: origin.map(f32::to_bits),
            side: side.to_bits(),
            width: width.to_bits(),
            cap: cap_tag(style.cap),
            join: join_tag(style.join),
        }
    }
}

/// The built paths kept between frames. Bounded: a full cache clears (morphs at many sizes would
/// otherwise grow it without limit); the next paint of each icon simply rebuilds its path once.
#[derive(Default)]
struct PathCache {
    entries: HashMap<PathKey, Arc<[Path]>>,
}

impl PathCache {
    const MAX: usize = 1024;

    fn get(&self, key: &PathKey) -> Option<Arc<[Path]>> {
        self.entries.get(key).cloned()
    }

    fn insert(&mut self, key: PathKey, built: Arc<[Path]>) {
        if !self.entries.contains_key(&key) && self.entries.len() >= Self::MAX {
            self.entries.clear();
        }
        self.entries.insert(key, built);
    }
}

thread_local! {
    static PATH_CACHE: RefCell<PathCache> = RefCell::new(PathCache::default());
}

/// A drawing's content fingerprint (FNV-1a over segment kinds and coordinate bits): equal drawings
/// fingerprint equal wherever they are held, different ones (with overwhelming probability) do not.
fn fingerprint(paths: &[Vec<Seg>]) -> u64 {
    fn mix(mut h: u64, word: u64) -> u64 {
        for byte in word.to_le_bytes() {
            h ^= u64::from(byte);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        h
    }
    let mut h = 0xcbf2_9ce4_8422_2325_u64 ^ paths.len() as u64;
    for segs in paths {
        h = mix(h, segs.len() as u64);
        for seg in segs {
            let (kind, words): (u64, &[f32]) = match seg {
                Seg::Move(p) => (0, p),
                Seg::Line(p) => (1, p),
                Seg::Quad(p) => (2, p),
                Seg::Cubic(p) => (3, p),
                Seg::Arc(a) => {
                    h = mix(h, 4);
                    h = mix(h, u64::from(a.large) | u64::from(a.sweep) << 1);
                    h = mix(
                        h,
                        u64::from(a.r[0].to_bits()) | u64::from(a.r[1].to_bits()) << 32,
                    );
                    h = mix(h, u64::from(a.rot.to_bits()));
                    h = mix(
                        h,
                        u64::from(a.to[0].to_bits()) | u64::from(a.to[1].to_bits()) << 32,
                    );
                    continue;
                }
                Seg::Close => (5, &[]),
            };
            h = mix(h, kind);
            for word in words {
                h = mix(h, u64::from(word.to_bits()));
            }
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(fingerprint: u64) -> PathKey {
        PathKey {
            fingerprint,
            grid: crate::style::GRID.to_bits(),
            origin: [3.0_f32.to_bits(), 4.0_f32.to_bits()],
            side: 48.0_f32.to_bits(),
            width: 2.0_f32.to_bits(),
            cap: 1,
            join: 1,
        }
    }

    fn one_path() -> Path {
        let mut b = gpui::PathBuilder::stroke(px(2.));
        b.move_to(point(px(0.), px(0.)));
        b.line_to(point(px(4.), px(4.)));
        b.build().expect("a stroked line builds")
    }

    #[test]
    fn fingerprint_sees_content_not_identity() {
        let draw = |x: f32| vec![vec![Seg::Move([x, 1.]), Seg::Line([2., 3.])]];
        let rows = [
            ("same content", draw(1.), draw(1.), true),
            ("moved point", draw(1.), draw(9.), false),
            ("extra subpath", draw(1.), vec![vec![Seg::Close]], false),
            (
                "arc end",
                vec![vec![Seg::Arc(crate::ArcSeg {
                    r: [1., 2.],
                    rot: 0.,
                    large: false,
                    sweep: true,
                    to: [3., 4.],
                })]],
                vec![vec![Seg::Arc(crate::ArcSeg {
                    r: [1., 2.],
                    rot: 0.,
                    large: false,
                    sweep: true,
                    to: [3., 5.],
                })]],
                false,
            ),
        ];
        for (name, a, b, same) in rows {
            assert_eq!(fingerprint(&a) == fingerprint(&b), same, "{name}");
        }
    }

    #[test]
    fn cache_hits_only_the_same_key_and_clears_when_full() {
        let mut cache = PathCache::default();
        let built: Arc<[Path]> = vec![one_path()].into();
        cache.insert(key(1), built.clone());
        assert_eq!(cache.get(&key(1)).map(|got| got.len()), Some(1));
        assert!(
            cache.get(&key(2)).is_none(),
            "other geometry or drawing misses"
        );
        for i in 2..=PathCache::MAX as u64 {
            cache.insert(key(i), built.clone());
        }
        assert_eq!(cache.entries.len(), PathCache::MAX);
        cache.insert(key(9999), built);
        assert_eq!(
            cache.entries.len(),
            1,
            "full clears, then holds the new entry"
        );
        assert!(cache.get(&key(9999)).is_some());
    }
}
