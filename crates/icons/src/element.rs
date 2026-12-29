//! The icon element and the painter under it. [`Icon`] resolves its look (instance over [`IconTheme`] over default),
//! finds the drawing by name in the theme's set, and strokes it with GPUI's `PathBuilder`, scaled from the 24 grid to
//! the size with the box snapped to whole device pixels and the stroke scaled with it.

use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc, time::Duration};

use gpui::{
    App, Bounds, Element, ElementId, FillOptions, FillRule, Global, GlobalElementId, Hsla,
    InspectorElementId, IntoElement, LayoutId, LineCap, LineJoin, Path, Pixels, RenderOnce,
    SharedString, StrokeOptions, Style, Window, point, px,
};

use parallax_motion::{Motion, Spring, Timing, Transition};

use crate::{
    IconColor, IconMorph, IconOverride, IconSet, IconStyle, Seg,
    filled::{Filled, filled},
    path::ArcSeg,
    set::Paths,
    style::{GRID, STROKE_AT_GRID, stroke_width_on_grid},
    svg::{Look, Mark, Marks},
};

/// What the app's theme holds for icons: the set and the look every icon starts from. Install it with
/// `cx.set_global(theme)` (the widgets theme does it for `theme.parts.icons`).
#[derive(Clone, Debug, Default)]
pub struct IconTheme {
    pub set: IconSet,
    pub style: IconStyle,
}

impl Global for IconTheme {}

/// How an icon glides to another drawing ([`Icon::morphs`]) where the icon does not say ([`Icon::transition`]). An app or
/// its theme installs it with `cx.set_global`.
#[derive(Clone)]
pub struct IconMotion(pub Transition);

impl Global for IconMotion {}

impl Default for IconMotion {
    /// The neutral theme's `glide`: a spring of 150 ms that does not bounce and, turned back halfway, keeps its speed.
    fn default() -> Self {
        let spring = Spring::with_duration(Duration::from_millis(150), 1.);
        Self(Transition::Spring(Spring {
            overshoot_clamping: true,
            ..spring
        }))
    }
}

/// Where an icon's drawing comes from.
#[derive(Clone)]
enum Source {
    /// A name looked up in the theme's [`IconSet`].
    Name(SharedString),
    /// A drawing in hand (a morph frame, a one-off).
    Paths(Paths),
    /// Between two names, this far.
    Morph(SharedString, SharedString, f32),
}

/// A [`Transition`] an [`Icon`] may hold and stay `Send` and `Sync`, which a transition's curve is not.
#[derive(Clone)]
enum Moves {
    Spring(Spring),
    /// A duration, and the curve at even steps from 0 to 1.
    Timing(Duration, Arc<[f32]>),
}

/// The steps a curve is read at: finer than the frames of a second's glide.
const STEPS: usize = 64;

impl Moves {
    fn new(transition: Transition) -> Self {
        match transition {
            Transition::Spring(spring) => Self::Spring(spring),
            Transition::Timing(Timing { duration, curve }) => {
                let steps = 0..=STEPS;
                let read = steps.map(|step| curve.transform(step as f32 / STEPS as f32));
                Self::Timing(duration, read.collect())
            }
        }
    }

    fn transition(&self) -> Transition {
        match self {
            Self::Spring(spring) => Transition::Spring(*spring),
            Self::Timing(duration, curve) => {
                let curve = curve.clone();
                let read = move |t: f32| {
                    let at = t.clamp(0., 1.) * STEPS as f32;
                    let ix = (at as usize).min(STEPS - 1);
                    curve[ix] + (curve[ix + 1] - curve[ix]) * (at - ix as f32)
                };
                Transition::Timing(Timing::new(*duration, read))
            }
        }
    }
}

/// One icon. Build with [`icon`], [`Icon::paths`] or [`Icon::morph`].
#[derive(Clone)]
pub struct Icon {
    src: Source,
    over: IconOverride,
    /// How far it is on its way to its chosen look, and that look's stroke over its own ([`Icon::chosen`]).
    chosen: Option<(f32, f32)>,
    /// Whose glide it is, and how it moves if not as [`IconMotion`] says ([`Icon::morphs`]).
    glide: Option<ElementId>,
    transition: Option<Moves>,
    /// Where this frame is on a way between two drawings; set in prepaint.
    between: Option<Between>,
}

/// The icon called `name` in the theme's set (nothing is drawn, and a warning logged, for an unknown name).
pub fn icon(name: impl Into<SharedString>) -> Icon {
    Icon::from_source(Source::Name(name.into()))
}

impl Icon {
    fn from_source(src: Source) -> Self {
        Self {
            src,
            over: IconOverride::default(),
            chosen: None,
            glide: None,
            transition: None,
            between: None,
        }
    }

    /// An icon from a drawing in hand.
    pub fn paths(paths: Paths) -> Self {
        Self::from_source(Source::Paths(paths))
    }

    /// The icon between the theme's icons `a` and `b` at `t` (0 = `a`, 1 = `b`), for a value the caller moves; an icon that
    /// goes by itself is [`Icon::morphs`]. Any two names do ([`IconMorph`]).
    pub fn morph(a: &str, b: &str, t: f32) -> Self {
        let name = |name: &str| SharedString::from(name.to_string());
        Self::from_source(Source::Morph(name(a), name(b), t))
    }

    /// Glides to its new drawing when this icon, known by `id`, is given another name (or [`Icon::chosen`] amount) than
    /// last time: `icon(if open { "x" } else { "menu" }).morphs("menu-icon")`. It can turn back at any moment, lands at once
    /// under reduced motion, and wants no frames at rest.
    pub fn morphs(mut self, id: impl Into<ElementId>) -> Self {
        self.glide = Some(id.into());
        self
    }

    /// How [`Icon::morphs`] moves, instead of the app's [`IconMotion`].
    pub fn transition(mut self, transition: impl Into<Transition>) -> Self {
        self.transition = Some(Moves::new(transition.into()));
        self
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
        self.glide.clone()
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
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (IconStyle, Hsla),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Source::Morph(a, b, t) = &self.src {
            let set = &theme(cx).set;
            let ends = [named(set, a), named(set, b)];
            let morph = matched(&ends);
            self.between = Some(Between { ends, morph, t: *t });
        }
        let Some(id) = id else { return };
        let target = self.drawing(cx);
        let transition = self.transition.as_ref().map(Moves::transition);
        let transition = transition.unwrap_or_else(|| {
            let motion = cx.try_global::<IconMotion>().cloned();
            motion.unwrap_or_default().0
        });
        let chosen = self.chosen.map_or(0., |(amount, _)| amount);
        let glided = window.with_element_state(id, |glide: Option<Glide>, window| {
            let mut glide = glide.unwrap_or_else(|| Glide::new(target.clone(), chosen));
            glide.go(target, chosen, &transition);
            let frame = (glide.between(window, cx), glide.chosen.sample(window, cx));
            (frame, glide)
        });
        self.between = glided.0;
        self.chosen = self.chosen.map(|(_, stroke)| (glided.1, stroke));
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
        let chosen = self.chosen.unwrap_or((0., 1.));
        let brush = Brush {
            bounds,
            style,
            color: *color,
        };
        match &self.between {
            Some(way) => way.paint(chosen, &brush, window),
            None => self.drawing(cx).paint(chosen, &brush, window),
        }
    }
}

impl Icon {
    /// The drawing at rest.
    fn drawing(&self, cx: &App) -> Drawing {
        match &self.src {
            Source::Paths(paths) => Drawing {
                paths: paths.clone(),
                marks: None,
                grid: GRID,
            },
            Source::Name(name) => named(&theme(cx).set, name),
            Source::Morph(a, b, t) => named(&theme(cx).set, if *t < 0.5 { a } else { b }),
        }
    }
}

fn theme(cx: &App) -> IconTheme {
    cx.try_global::<IconTheme>().cloned().unwrap_or_default()
}

/// The drawing `name` in `set`; none for a name it does not have.
fn named(set: &IconSet, name: &str) -> Drawing {
    let paths = set.get(name).cloned().unwrap_or_else(|| {
        log::warn!("icons: no icon named `{name}`");
        Paths::from(Vec::new())
    });
    // A name's grid is its set's (the app's drawings) or Lucide's.
    Drawing {
        paths,
        marks: set.marks_of(name).cloned(),
        grid: set.grid_of(name),
    }
}

/// Where and how a frame of an icon is painted.
struct Brush<'a> {
    bounds: Bounds<Pixels>,
    style: &'a IconStyle,
    color: Hsla,
}

/// Paths, how each is painted (as lines in the icon's style if it does not say), and the grid they are on.
#[derive(Clone)]
struct Drawing {
    paths: Paths,
    marks: Option<Marks>,
    grid: f32,
}

impl PartialEq for Drawing {
    fn eq(&self, other: &Self) -> bool {
        self.grid == other.grid
            && self.marks == other.marks
            && (Arc::ptr_eq(&self.paths, &other.paths) || self.paths == other.paths)
    }
}

impl Drawing {
    fn paint(&self, (chosen, stroke): (f32, f32), brush: &Brush, window: &mut Window) {
        if chosen <= 0. {
            return self.stroke(1., true, brush, window);
        }
        let Some(form) = self.filled() else {
            return self.stroke(1. + (stroke - 1.) * chosen, true, brush, window);
        };
        // The fill grows from the middle out to the outline, which stays: the filled form's own lines come over the icon's
        // before those go.
        if chosen < 1. {
            let color = brush.color.opacity((2. - 2. * chosen).min(1.));
            self.stroke(1., true, &Brush { color, ..*brush }, window);
        }
        self.paint_form(&form, chosen, brush, window);
    }

    /// Its filled form, if it is lines and has one.
    fn filled(&self) -> Option<Rc<Filled>> {
        let lines = self.marks.is_none();
        lines.then(|| filled(fingerprint(&self.paths), &self.paths))?
    }

    /// Paints it as it is, its lines `thick` times their width; what is built for it is kept if it will be painted again.
    fn stroke(&self, thick: f32, keep: bool, brush: &Brush, window: &mut Window) {
        let Brush {
            bounds,
            style,
            color,
        } = *brush;
        let mut style = *style;
        style.stroke *= thick;
        let Some(marks) = &self.marks else {
            return paint(
                &self.paths,
                None,
                self.grid,
                bounds,
                &style,
                color,
                keep,
                window,
            );
        };
        for (path, mark) in self.paths.iter().zip(marks.iter()) {
            let path = std::slice::from_ref(path);
            match mark {
                Mark::Fill(rule) => {
                    paint(
                        path,
                        Some(*rule),
                        self.grid,
                        bounds,
                        &style,
                        color,
                        keep,
                        window,
                    );
                }
                Mark::Line(_) | Mark::Rim => {
                    let look = match mark {
                        Mark::Line(look) => *look,
                        _ => Look::default(),
                    };
                    let mut own = style;
                    own.stroke = look.width.map_or(style.stroke, |width| width * thick);
                    own.cap = look.cap.unwrap_or(style.cap);
                    own.join = look.join.unwrap_or(style.join);
                    paint(path, None, self.grid, bounds, &own, color, keep, window);
                }
            }
        }
    }

    fn paint_form(&self, form: &Filled, chosen: f32, brush: &Brush, window: &mut Window) {
        let Brush {
            bounds,
            style,
            color,
        } = *brush;
        paint_fill(
            form,
            chosen,
            fingerprint(&self.paths),
            self.grid,
            bounds,
            style,
            color,
            window,
        );
        let color = color.opacity((2. * chosen).min(1.));
        paint_paths_on_grid(&form.lines, self.grid, bounds, style, color, window);
    }

    /// The same drawing on the 24 grid, `size` (1 is its own) about the middle.
    fn on_24(&self, size: f32) -> Drawing {
        let k = GRID / self.grid * size;
        if k == 1. {
            return self.clone();
        }
        let place = |v: f32| (v - self.grid / 2.) * k + GRID / 2.;
        let seg = |seg: &Seg| match *seg {
            Seg::Move(p) => Seg::Move(p.map(place)),
            Seg::Line(p) => Seg::Line(p.map(place)),
            Seg::Quad(p) => Seg::Quad(p.map(place)),
            Seg::Cubic(p) => Seg::Cubic(p.map(place)),
            Seg::Arc(arc) => Seg::Arc(ArcSeg {
                r: arc.r.map(|r| r * k),
                to: arc.to.map(place),
                ..arc
            }),
            Seg::Close => Seg::Close,
        };
        let mark = |mark: &Mark| match *mark {
            Mark::Line(look) => Mark::Line(Look {
                width: look.width.map(|width| width * k),
                ..look
            }),
            Mark::Fill(_) | Mark::Rim => *mark,
        };
        let paths = self.paths.iter();
        Drawing {
            paths: paths.map(|path| path.iter().map(seg).collect()).collect(),
            marks: self
                .marks
                .as_ref()
                .map(|marks| marks.iter().map(mark).collect()),
            grid: GRID,
        }
    }
}

/// A moment on the way between two drawings.
#[derive(Clone)]
struct Between {
    ends: [Drawing; 2],
    morph: Arc<IconMorph>,
    t: f32,
}

/// A fading pair: how much of the way each icon is seen for, and how small it is where it is gone.
const SEEN: f32 = 0.75;
const GONE: f32 = 0.7;

impl Between {
    fn paint(&self, (chosen, thick): (f32, f32), brush: &Brush, window: &mut Window) {
        let [a, b] = &self.ends;
        // At an end it is that icon, not its likeness.
        match self.t {
            0. => return a.paint((chosen, thick), brush, window),
            1. => return b.paint((chosen, thick), brush, window),
            _ => {}
        }
        let forms = [a, b].map(|end| (chosen > 0.).then(|| end.filled()).flatten());
        if forms.iter().all(Option::is_none) {
            return self.frame(1. + (thick - 1.) * chosen, brush, window);
        }
        // The filled forms go into each other as the drawings do, over them until they are all there is. An icon with no
        // such form is its lines, thicker.
        let shown = |seen: f32| Brush {
            color: brush.color.opacity((2. * seen).min(1.)),
            ..*brush
        };
        if chosen < 1. {
            self.frame(1., &shown(1. - chosen), window);
        }
        let [from, to] = forms
            .each_ref()
            .map(|form| if form.is_some() { 1. } else { thick });
        let ends = |of: fn(&Filled) -> &(Paths, Marks)| {
            [(a, &forms[0]), (b, &forms[1])].map(|(end, form)| {
                let form = form.as_deref().map(of);
                form.map_or(end.clone(), |(paths, marks)| Drawing {
                    paths: paths.clone(),
                    marks: Some(marks.clone()),
                    grid: end.grid,
                })
            })
        };
        let whole = ends(|form| &form.whole);
        let morph = matched(&whole);
        let ends = match morph.fades() {
            true => ends(|form| &form.flat),
            false => whole,
        };
        let filled = Between {
            ends,
            morph,
            t: self.t,
        };
        filled.frame(from + (to - from) * self.t, &shown(chosen), window);
    }

    /// The drawing between, its lines `thick` times their width.
    fn frame(&self, thick: f32, brush: &Brush, window: &mut Window) {
        let [a, b] = &self.ends;
        let mut style = *brush.style;
        // Each end's stroke is in its own grid's units.
        style.stroke *= GRID / a.grid + (GRID / b.grid - GRID / a.grid) * self.t;
        let (bounds, style) = (brush.bounds, &style);
        if self.morph.fades() {
            for (end, there) in [(a, 1. - self.t), (b, self.t)] {
                let seen = ((there - (1. - SEEN)) / SEEN).clamp(0., 1.);
                if seen > 0. {
                    let color = brush.color.opacity(seen);
                    let drawing = end.on_24(GONE + (1. - GONE) * seen);
                    drawing.stroke(
                        thick,
                        false,
                        &Brush {
                            bounds,
                            style,
                            color,
                        },
                        window,
                    );
                }
            }
        } else {
            let (paths, marks) = self.morph.marked_at(self.t, style.stroke);
            let frame = Drawing {
                paths,
                marks,
                grid: GRID,
            };
            frame.stroke(thick, false, &Brush { style, ..*brush }, window);
        }
    }
}

/// An icon's way from drawing to drawing, kept by its element: it rests at one of `ends`, or `along` is on its way there.
struct Glide {
    ends: [Drawing; 2],
    morph: Option<Arc<IconMorph>>,
    /// Which end it is at or goes to.
    to: usize,
    along: Motion<f32>,
    chosen: Motion<f32>,
}

impl Glide {
    fn new(drawing: Drawing, chosen: f32) -> Self {
        Self {
            ends: [drawing.clone(), drawing],
            morph: None,
            to: 1,
            along: Motion::new(1.),
            chosen: Motion::new(chosen),
        }
    }

    /// Sends it to `target`, from wherever it is.
    fn go(&mut self, target: Drawing, chosen: f32, transition: &Transition) {
        self.chosen.to(chosen, transition.clone());
        if self.ends[self.to] == target {
            return;
        }
        // Back to the end it came from: the same way, turned round.
        if self.ends[1 - self.to] != target || self.morph.is_none() {
            let from = match (&self.morph, self.along.is_animating()) {
                (Some(morph), true) => {
                    let t = self.along.value();
                    match morph.fades() {
                        // Two half seen icons are no drawing: from the nearer.
                        true => self.ends[usize::from(t >= 0.5)].clone(),
                        false => {
                            let (paths, marks) = morph.marked_at(t, STROKE_AT_GRID);
                            Drawing {
                                paths,
                                marks,
                                grid: GRID,
                            }
                        }
                    }
                }
                _ => self.ends[self.to].clone(),
            };
            let caught = self.along.is_animating();
            self.ends = [from, target];
            // A frame it was caught at is nobody's drawing: not one to keep.
            self.morph = Some(match caught {
                true => match_ends(&self.ends),
                false => matched(&self.ends),
            });
            self.to = 1;
            self.along.set(0.);
        } else {
            self.to = 1 - self.to;
        }
        self.along.to(self.to as f32, transition.clone());
    }

    /// Where it is this frame; None at rest.
    fn between(&mut self, window: &mut Window, cx: &App) -> Option<Between> {
        let t = self.along.sample(window, cx);
        let morph = self.morph.clone().filter(|_| self.along.is_animating())?;
        Some(Between {
            ends: self.ends.clone(),
            morph,
            t,
        })
    }
}

fn match_ends([a, b]: &[Drawing; 2]) -> Arc<IconMorph> {
    let (a, b) = (a.on_24(1.), b.on_24(1.));
    Arc::new(IconMorph::between_marked(
        (&a.paths, a.marks.as_ref()),
        (&b.paths, b.marks.as_ref()),
    ))
}

/// The way between two drawings, matched once. Kept, up to a bound, by the two `Paths`, which an entry holds, so that no other
/// drawing can come to lie at their address.
fn matched(ends: &[Drawing; 2]) -> Arc<IconMorph> {
    const MOST: usize = 128;
    let key = ends.each_ref().map(|end| {
        (
            Arc::as_ptr(&end.paths).cast::<Vec<Seg>>() as usize,
            end.grid.to_bits(),
        )
    });
    if let Some(found) = MATCHED.with_borrow(|kept| kept.get(&key).map(|kept| kept.1.clone())) {
        return found;
    }
    let morph = match_ends(ends);
    MATCHED.with_borrow_mut(|kept| {
        if kept.len() >= MOST {
            kept.clear();
        }
        kept.insert(key, (ends.clone(), morph.clone()));
    });
    morph
}

/// Where two drawings lie, and their grids.
type Ends = [(usize, u32); 2];
type Matched = HashMap<Ends, ([Drawing; 2], Arc<IconMorph>)>;

thread_local! {
    static MATCHED: RefCell<Matched> = RefCell::default();
}

/// Paints the drawing between the theme's icons `a` and `b` at `t` (0 = `a`, 1 = `b`) into `bounds`, as [`Icon::morph`] does,
/// for a widget that paints itself: two icons are matched once and kept.
#[allow(clippy::too_many_arguments, reason = "paint_paths', and two")]
pub fn paint_morph(
    a: &str,
    b: &str,
    t: f32,
    bounds: Bounds<Pixels>,
    style: &IconStyle,
    color: Hsla,
    window: &mut Window,
    cx: &App,
) {
    let set = &theme(cx).set;
    let ends = [named(set, a), named(set, b)];
    let way = Between {
        morph: matched(&ends),
        ends,
        t: t.clamp(0., 1.),
    };
    let brush = Brush {
        bounds,
        style,
        color,
    };
    way.paint((0., 1.), &brush, window);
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
    paint(paths, None, grid, bounds, style, color, true, window)
}

/// Paints `paths`, filled by the rule or stroked; what is built for them is kept unless they will not be painted again (a
/// frame of a morph).
#[allow(clippy::too_many_arguments, reason = "paint_paths_on_grid's, and two")]
fn paint(
    paths: &[Vec<Seg>],
    fill: Option<FillRule>,
    grid: f32,
    bounds: Bounds<Pixels>,
    style: &IconStyle,
    color: Hsla,
    keep: bool,
    window: &mut Window,
) {
    let dpr = window.scale_factor();
    let (origin, side) = square(bounds, style, dpr);
    // A fill's key has its rule where a stroke has its width, which is never under 0.
    let width = match fill {
        None => stroke_width_on_grid(style, side, grid, dpr),
        Some(FillRule::NonZero) => -1.,
        Some(FillRule::EvenOdd) => -2.,
    };
    let build = || built(paths, fill, grid, origin, side, width, style);
    if !keep {
        for path in build() {
            window.paint_path(path, color);
        }
        return;
    }
    // The built (tessellated) paths for this drawing at this snapped geometry, reused across frames:
    // a repaint for something else on screen strokes no icon that stayed put. One that moved (a scroll) builds again,
    // as its curves hold window positions.
    let key = PathKey::for_paint(paths, grid, origin, side, width, style);
    let built = cached(key, build);
    for path in built.iter() {
        window.paint_path(path.clone(), color);
    }
}

/// `paths` on a `grid` x `grid` grid, filled or as strokes `width` wide, in the square `side` wide at `origin`.
fn built(
    paths: &[Vec<Seg>],
    fill: Option<FillRule>,
    grid: f32,
    origin: [f32; 2],
    side: f32,
    width: f32,
    style: &IconStyle,
) -> Vec<Path> {
    let k = side / grid;
    let at = |p: [f32; 2]| point(px(origin[0] + p[0] * k), px(origin[1] + p[1] * k));
    let build = |segs: &Vec<Seg>| {
        let mut b = match fill {
            Some(fill_rule) => gpui::PathBuilder::fill()
                .with_style(gpui::PathStyle::Fill(FillOptions { fill_rule })),
            None => gpui::PathBuilder::stroke(px(width)).with_style(gpui::PathStyle::Stroke(
                StrokeOptions {
                    line_width: width,
                    line_cap: style.cap,
                    line_join: style.join,
                    ..Default::default()
                },
            )),
        };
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
        b.build().ok()
    };
    paths.iter().filter_map(build).collect()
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

impl PathKey {
    fn for_paint(
        paths: &[Vec<Seg>],
        grid: f32,
        origin: [f32; 2],
        side: f32,
        width: f32,
        style: &IconStyle,
    ) -> Self {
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
