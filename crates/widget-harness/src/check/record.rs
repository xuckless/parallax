//! What a frame drew: a renderer that copies the lists of every finished [`Scene`] and passes the call on, so the rules
//! read what was painted and not what a widget says it paints.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use parallax::gpui::{
    BgraImage, Bounds, CornerShape, Corners, DevicePixels, Edges, GpuTier, Hsla, PlatformAtlas,
    PlatformHeadlessRenderer, Rgba, ScaledPixels, Scene, Size, TransformationMatrix,
};

/// A rectangle in device px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn centre(&self) -> (f32, f32) {
        (self.x + self.w / 2., self.y + self.h / 2.)
    }
    /// How far `other` lies inside each side: left, top, right, bottom (negative outside).
    pub fn gaps(&self, other: &Rect) -> [f32; 4] {
        [
            other.x - self.x,
            other.y - self.y,
            self.right() - other.right(),
            self.bottom() - other.bottom(),
        ]
    }
    pub fn holds(&self, other: &Rect, slack: f32) -> bool {
        self.gaps(other).iter().all(|g| *g >= -slack)
    }
    pub fn cut(&self, other: &Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let (w, h) = (
            self.right().min(other.right()) - x,
            self.bottom().min(other.bottom()) - y,
        );
        (w > 0. && h > 0.).then_some(Rect { x, y, w, h })
    }
    pub fn join(&self, other: &Rect) -> Rect {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Rect {
            x,
            y,
            w: self.right().max(other.right()) - x,
            h: self.bottom().max(other.bottom()) - y,
        }
    }
    pub fn grow(&self, by: f32) -> Rect {
        Rect {
            x: self.x - by,
            y: self.y - by,
            w: self.w + 2. * by,
            h: self.h + 2. * by,
        }
    }
    /// The sum of how far the four edges are apart.
    pub fn away(&self, other: &Rect) -> f32 {
        (self.x - other.x).abs()
            + (self.y - other.y).abs()
            + (self.right() - other.right()).abs()
            + (self.bottom() - other.bottom()).abs()
    }
}

impl From<Bounds<ScaledPixels>> for Rect {
    fn from(b: Bounds<ScaledPixels>) -> Self {
        Rect {
            x: b.origin.x.as_f32(),
            y: b.origin.y.as_f32(),
            w: b.size.width.as_f32(),
            h: b.size.height.as_f32(),
        }
    }
}

/// What a drawn thing is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Shadow,
    Quad,
    Path,
    /// A glyph or a one-colour icon.
    Ink,
    Image,
    Line,
    Glass,
}

/// One thing a frame drew, in device px.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub kind: Kind,
    pub order: u32,
    pub rect: Rect,
    pub clip: Rect,
    pub radii: [f32; 4],
    /// Its corners are continuous.
    pub continuous: bool,
    /// Its colour; None for a gradient, an image or glass.
    pub fill: Option<Rgba>,
    pub border: Option<Rgba>,
    /// All that shows of it is a strip, as a border on one side: a line, not a box with corners.
    pub line: bool,
    /// A shadow's Gaussian sigma.
    pub sigma: f32,
    pub inset: bool,
    /// Glass: its frost (0 is clear).
    pub frost: f32,
    /// Glass: how much it does to the page in all. It arrives by growing this, its opacity whole from the start.
    pub strength: f32,
}

impl Drawn {
    /// How much of it shows: 0 none, 1 all.
    pub fn alpha(&self) -> f32 {
        match self.kind {
            Kind::Glass | Kind::Image => self.fill.map_or(1., |f| f.a),
            _ => {
                let border = self.border.map_or(0., |b| b.a);
                self.fill.map_or(1., |f| f.a).max(border)
            }
        }
    }
    /// What of it the clip leaves.
    pub fn seen(&self) -> Option<Rect> {
        (self.alpha() > 0.004)
            .then(|| self.rect.cut(&self.clip))
            .flatten()
    }
    pub fn solid(&self) -> bool {
        matches!(self.kind, Kind::Quad | Kind::Glass)
    }
}

/// One frame: everything it drew, back to front.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub items: Vec<Drawn>,
}

/// What the recorder writes and the stage reads: owned by one check, on one thread.
pub struct Log {
    pub last: RefCell<Frame>,
    /// Frames presented so far.
    pub presented: Cell<usize>,
    /// What the device itself says it draws of glass (the software one says none, and still draws it).
    pub device: Cell<GpuTier>,
}

impl Default for Log {
    fn default() -> Self {
        Log {
            last: RefCell::default(),
            presented: Cell::new(0),
            device: Cell::new(GpuTier::None),
        }
    }
}

/// The renderer all of a check's windows share: one GPU device, one atlas.
pub type Shared = Rc<RefCell<Box<dyn PlatformHeadlessRenderer>>>;

/// Forwards EVERY method of the trait. A method left out falls back to its default without a word: without `gpu_tier`
/// (fork patch 0230) every pane of glass would be drawn as its solid fallback. `take_gpu_stats` exists only with GPUI's
/// `bench-support`, which this crate does not turn on.
pub struct Recorder {
    pub inner: Shared,
    pub log: Rc<Log>,
}

impl PlatformHeadlessRenderer for Recorder {
    fn render_scene_to_image(
        &mut self,
        scene: &Scene,
        size: Size<DevicePixels>,
    ) -> parallax::gpui::Result<BgraImage> {
        *self.log.last.borrow_mut() = frame(scene);
        self.inner.borrow_mut().render_scene_to_image(scene, size)
    }

    /// A presented frame is only written down: nobody sees it, and a picture is asked for by
    /// `render_scene_to_image`.
    fn render_scene(&mut self, scene: &Scene, _: Size<DevicePixels>) -> parallax::gpui::Result<()> {
        *self.log.last.borrow_mut() = frame(scene);
        self.log.presented.set(self.log.presented.get() + 1);
        Ok(())
    }

    fn sprite_atlas(&self) -> Rc<dyn PlatformAtlas> {
        self.inner.borrow().sprite_atlas()
    }

    fn gpu_tier(&self) -> GpuTier {
        let tier = self.inner.borrow().gpu_tier();
        self.log.device.set(tier);
        tier
    }
}

fn radii(c: Corners<ScaledPixels>) -> [f32; 4] {
    [c.top_left, c.top_right, c.bottom_right, c.bottom_left].map(ScaledPixels::as_f32)
}

fn widths(e: Edges<ScaledPixels>) -> [f32; 4] {
    [e.left, e.top, e.right, e.bottom].map(ScaledPixels::as_f32)
}

fn moved(b: Bounds<ScaledPixels>, m: &TransformationMatrix) -> Rect {
    let r = Rect::from(b);
    let s = m.rotation_scale;
    let at = |x: f32, y: f32| {
        (
            s[0][0] * x + s[0][1] * y + m.translation[0],
            s[1][0] * x + s[1][1] * y + m.translation[1],
        )
    };
    let corners = [
        at(r.x, r.y),
        at(r.right(), r.y),
        at(r.x, r.bottom()),
        at(r.right(), r.bottom()),
    ];
    let low = corners
        .iter()
        .fold((f32::MAX, f32::MAX), |a, c| (a.0.min(c.0), a.1.min(c.1)));
    let high = corners
        .iter()
        .fold((f32::MIN, f32::MIN), |a, c| (a.0.max(c.0), a.1.max(c.1)));
    Rect {
        x: low.0,
        y: low.1,
        w: high.0 - low.0,
        h: high.1 - low.1,
    }
}

fn frame(scene: &Scene) -> Frame {
    let plain = |kind, order, rect, clip: Bounds<ScaledPixels>| Drawn {
        kind,
        order,
        rect,
        clip: clip.into(),
        radii: [0.; 4],
        continuous: false,
        fill: None,
        border: None,
        line: false,
        sigma: 0.,
        inset: false,
        frost: 0.,
        strength: 0.,
    };
    let ink = |order, b, clip, color: Hsla, m: &TransformationMatrix| Drawn {
        fill: Some(color.to_rgb()),
        ..plain(Kind::Ink, order, moved(b, m), clip)
    };
    let mut items = Vec::with_capacity(scene.len());
    items.extend(scene.shadows.iter().map(|s| Drawn {
        radii: radii(s.shape_corner_radii),
        fill: Some(s.color.to_rgb()),
        sigma: s.blur_radius.as_f32(),
        inset: s.inset.as_bool(),
        ..plain(
            Kind::Shadow,
            s.order,
            moved(s.shape_bounds, &s.transformation),
            s.content_mask.bounds,
        )
    }));
    items.extend(scene.quads.iter().map(|q| {
        let widths = widths(q.border_widths);
        // GPUI draws a border on one side as the whole box in the border's colour, cut to that side.
        let strip = Rect::from(q.bounds.intersect(&q.content_mask.bounds));
        let fill = q.background.as_solid().map(|c| c.to_rgb());
        Drawn {
            radii: radii(q.corner_radii),
            line: strip.w.min(strip.h) < 3.,
            continuous: q.corner_shape == CornerShape::Continuous,
            fill,
            border: widths
                .iter()
                .any(|w| *w > 0.)
                .then(|| q.border_color.to_rgb()),
            ..plain(
                Kind::Quad,
                q.order,
                moved(q.bounds, &q.transformation),
                q.content_mask.bounds,
            )
        }
    }));
    let mut paints = Vec::new();
    for path in &scene.paths {
        path.append_to(&mut paints, &mut Vec::new(), &mut Vec::new());
    }
    items.extend(paints.iter().enumerate().map(|(i, p)| Drawn {
        fill: p.color.as_solid().map(|c| c.to_rgb()),
        // A painted path does not tell its order: paths go above the quads, in their own order.
        ..plain(
            Kind::Path,
            u32::MAX / 2 + i as u32,
            p.bounds.into(),
            p.content_mask.bounds,
        )
    }));
    items.extend((scene.monochrome_sprites.iter()).map(|s| {
        ink(
            s.order,
            s.bounds,
            s.content_mask.bounds,
            s.color,
            &s.transformation,
        )
    }));
    items.extend((scene.subpixel_sprites.iter()).map(|s| {
        ink(
            s.order,
            s.bounds,
            s.content_mask.bounds,
            s.color,
            &s.transformation,
        )
    }));
    items.extend(scene.polychrome_sprites.iter().map(|s| {
        plain(
            Kind::Image,
            s.order,
            moved(s.bounds, &s.transformation),
            s.content_mask.bounds,
        )
    }));
    items.extend(scene.underlines.iter().map(|u| Drawn {
        fill: Some(u.color.to_rgb()),
        ..plain(
            Kind::Line,
            u.order,
            moved(u.bounds, &u.transformation),
            u.content_mask.bounds,
        )
    }));
    items.extend(scene.backdrops.iter().map(|b| {
        let (bounds, corners) = b.shape();
        Drawn {
            radii: radii(corners),
            continuous: b.corner_shape == CornerShape::Continuous,
            fill: Some(Rgba {
                a: b.material.opacity,
                ..b.material.tint.to_rgb()
            }),
            frost: b.material.frost,
            // Not its bend: arriving glass is a strong clear lens that turns into frost.
            strength: {
                let m = &b.material;
                m.frost + 40. * (m.milk + m.stain + m.edge)
            },
            ..plain(Kind::Glass, b.order, bounds.into(), b.content_mask.bounds)
        }
    }));
    items.sort_by_key(|i| (i.order, i.kind as u8));
    // GPUI draws one rounded quad as an opaque middle and its corners, each with its own clip: one thing again here.
    let mut whole: Vec<Drawn> = Vec::with_capacity(items.len());
    for item in items {
        let same = whole.last_mut().filter(|last| {
            item.kind == Kind::Quad
                && last.kind == Kind::Quad
                && last.rect == item.rect
                && last.fill == item.fill
                && last.border == item.border
                && last.clip != item.clip
        });
        match same {
            Some(last) => {
                last.clip = last.clip.join(&item.clip);
                last.radii = std::array::from_fn(|i| last.radii[i].max(item.radii[i]));
            }
            None => whole.push(item),
        }
    }
    Frame { items: whole }
}
