//! A drawing: SVG markup with its CSS worked out into parts, each with its look and what moves it.

use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
    time::Duration,
};

use kurbo::{Affine, BezPath, Ellipse, PathEl, Point, Rect, RoundedRect, Shape as _, Size, Vec2};
use parallax::{
    gpui::{App, FontWeight, Rgba, SharedString},
    motion::AppReduceMotion,
};
use roxmltree::{Document, Node};

use crate::{
    Error,
    css::{
        sheet::{Compound, Keyframe, Stylesheet, Subject, resolve},
        timing::{Animation, EASE, Easing, animations},
        value::{self, TransformFn, Variables, colour, number, split},
    },
};

/// How far a line may be from the curve it stands for (a clip, a track), in user units.
const TOLERANCE: f64 = 0.05;
/// [`TOLERANCE`] for large shapes: this part of their size, so a shape of any size becomes a few hundred lines.
const RELATIVE_TOLERANCE: f64 = 1e-5;
/// `<use>` stops at this many parts: ten that each use the one before ten times would be ten thousand million.
const MOST_PARTS: usize = 20_000;
/// More dashes than this on one shape are drawn as a solid line.
const MOST_DASHES: f64 = 10_000.;

/// What surrounds a drawing, which its CSS may read: elements, custom properties, the text colour, and whether
/// motion is reduced.
#[derive(Clone, Debug)]
pub struct Surroundings {
    around: Vec<Compound>,
    variables: Arc<Variables>,
    colour: Rgba,
    reduce_motion: bool,
}

impl Surroundings {
    /// Nothing around it, black as `currentColor`, and motion as the app and the OS want it
    /// ([`AppReduceMotion`]).
    pub fn new(cx: &App) -> Self {
        Self::with_reduce_motion(AppReduceMotion::resolve(cx))
    }

    /// [`Self::new`] where there is no `App`, such as on a background thread.
    pub fn with_reduce_motion(reduce_motion: bool) -> Self {
        Self {
            around: Vec::new(),
            variables: Arc::default(),
            colour: Rgba {
                r: 0.,
                g: 0.,
                b: 0.,
                a: 1.,
            },
            reduce_motion,
        }
    }

    /// Puts the drawing inside one more element, written as a selector: `.pet.walking`, `button:hover`,
    /// `[data-theme=dark]`. The first call is the outermost, so `.pet.walking .leg` in the CSS finds a leg.
    pub fn inside(mut self, element: &str) -> Result<Self, Error> {
        let compound =
            Compound::parse(element).ok_or_else(|| Error::Selector(element.to_owned()))?;
        self.around.push(compound);
        Ok(self)
    }

    /// Sets a custom property, name with its dashes (`--speed`).
    pub fn variable(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        Arc::make_mut(&mut self.variables).insert(name.into(), value.into());
        self
    }

    /// What `currentColor` is.
    pub fn colour(mut self, colour: impl Into<Rgba>) -> Self {
        self.colour = colour.into();
        self
    }
}

/// How long a drawing moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playback {
    Still,
    /// Every animation ends; this is the last one, counted from the first frame.
    Ends(Duration),
    Endless,
}

/// SVG markup with its CSS worked out, ready to paint at any size and moment. Parsing is the costly part: keep the
/// drawing, and parse again only when the markup, the CSS or what is around it changes.
#[derive(Debug)]
pub struct Drawing {
    pub(crate) root: Part,
    view_box: Rect,
    playback: Playback,
    /// Names each animation, so the next drawing's same ones can go on where these are.
    pub(crate) animations: Vec<AnimationKey>,
    skipped: BTreeSet<String>,
}

/// The part it moves, and the animation's name.
pub(crate) type AnimationKey = (String, String);

/// What an animation can change. Each part has a [`Value`] for every one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Property {
    Transform,
    Opacity,
    Fill,
    Stroke,
    StrokeWidth,
    DashOffset,
    /// How far along its `offset-path` it is, 0 to 1.
    OffsetDistance,
}

/// CSS names. `translate`, `rotate` and `scale` join `transform` ([`transforms`]). To animate another property, add a
/// variant, a row, its reading in [`Property::read`] and its use in paint.rs.
const PROPERTIES: &[(Property, &str)] = &[
    (Property::Transform, "transform"),
    (Property::Opacity, "opacity"),
    (Property::Fill, "fill"),
    (Property::Stroke, "stroke"),
    (Property::StrokeWidth, "stroke-width"),
    (Property::DashOffset, "stroke-dashoffset"),
    (Property::OffsetDistance, "offset-distance"),
];

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    Number(f64),
    /// `None` is `none`.
    Paint(Option<Rgba>),
    Transform(Vec<TransformFn>),
}

impl Value {
    fn mix(&self, to: &Self, t: f64) -> Self {
        let part = |a: f32, b: f32| value::mix(a.into(), b.into(), t).clamp(0., 1.) as f32;
        match (self, to) {
            (Self::Number(a), Self::Number(b)) => Self::Number(value::mix(*a, *b, t)),
            (Self::Transform(a), Self::Transform(b)) => {
                Self::Transform(value::mix_transforms(a, b, t))
            }
            // By their light, so fading to transparent does not pass through black.
            (Self::Paint(Some(a)), Self::Paint(Some(b))) => {
                let alpha = part(a.a, b.a);
                let channel = |x: f32, y: f32| match alpha > 0. {
                    true => (part(x * a.a, y * b.a) / alpha).min(1.),
                    false => 0.,
                };
                Self::Paint(Some(Rgba {
                    r: channel(a.r, b.r),
                    g: channel(a.g, b.g),
                    b: channel(a.b, b.b),
                    a: alpha,
                }))
            }
            // Nothing lies between a colour and `none`: it changes half-way. A property has no other two kinds of value.
            _ if t < 0.5 => self.clone(),
            _ => to.clone(),
        }
    }
}

/// A value for each [`Property`], in [`PROPERTIES`]' order.
#[derive(Clone, Debug)]
pub(crate) struct Look([Value; PROPERTIES.len()]);

impl Look {
    pub(crate) fn number(&self, property: Property) -> f64 {
        match self.0[property as usize] {
            Value::Number(number) => number,
            Value::Paint(_) | Value::Transform(_) => 0.,
        }
    }

    pub(crate) fn paint(&self, property: Property) -> Option<Rgba> {
        match self.0[property as usize] {
            Value::Paint(paint) => paint.filter(|colour| colour.a > 0.),
            Value::Number(_) | Value::Transform(_) => None,
        }
    }

    pub(crate) fn transform(&self) -> Affine {
        match &self.0[Property::Transform as usize] {
            Value::Transform(functions) => value::affine(functions),
            Value::Number(_) | Value::Paint(_) => Affine::IDENTITY,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FillRule {
    NonZero,
    EvenOdd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cap {
    Butt,
    Round,
    Square,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Join {
    Miter,
    Round,
    Bevel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Anchor {
    Start,
    Middle,
    End,
}

/// The keywords of the properties that only have keywords.
const FILL_RULES: &[(&str, FillRule)] = &[
    ("nonzero", FillRule::NonZero),
    ("evenodd", FillRule::EvenOdd),
];
const CAPS: &[(&str, Cap)] = &[
    ("butt", Cap::Butt),
    ("round", Cap::Round),
    ("square", Cap::Square),
];
const JOINS: &[(&str, Join)] = &[
    ("miter", Join::Miter),
    ("round", Join::Round),
    ("bevel", Join::Bevel),
];
const ANCHORS: &[(&str, Anchor)] = &[
    ("start", Anchor::Start),
    ("middle", Anchor::Middle),
    ("end", Anchor::End),
];
const WEIGHTS: &[(&str, f32)] = &[("normal", 400.), ("bold", 700.)];

#[derive(Debug)]
pub(crate) enum Content {
    /// Only its children.
    Group,
    Path {
        path: BezPath,
        /// What `stroke-dasharray` counts in: 1, or by `pathLength`; 0 for a solid line.
        dash_scale: f64,
    },
    Text {
        text: SharedString,
        at: Point,
    },
}

/// How strokes and text are drawn: the inherited properties that don't animate.
#[derive(Clone, Debug)]
pub(crate) struct Pen {
    pub(crate) fill_rule: FillRule,
    pub(crate) cap: Cap,
    pub(crate) join: Join,
    pub(crate) miter_limit: f64,
    pub(crate) dashes: Vec<f64>,
    pub(crate) font_size: f64,
    pub(crate) font_weight: FontWeight,
    pub(crate) font_family: Option<SharedString>,
    pub(crate) anchor: Anchor,
}

/// One element of the drawing.
#[derive(Debug)]
pub(crate) struct Part {
    pub(crate) content: Content,
    /// Whether `content` is painted (CSS's `visibility`); a child may be while its parent is not.
    pub(crate) visible: bool,
    pub(crate) pen: Pen,
    look: Look,
    /// The `transform` attribute.
    placed: Affine,
    /// Where a `<use>` or a nested `<svg>` puts its content, inside its transform.
    position: Affine,
    origin: Point,
    moves: Vec<Move>,
    track: Option<Track>,
    /// The convex outline it is cut to, in its own units.
    pub(crate) clip: Option<Arc<Vec<Point>>>,
    pub(crate) children: Vec<Part>,
    /// Around it and its children, before its own transform.
    bounds: Option<Rect>,
}

#[derive(Debug)]
struct Move {
    animation: Animation,
    /// Its place in [`Drawing::animations`].
    index: usize,
    stops: Vec<Stop>,
}

#[derive(Debug)]
struct Stop {
    at: f64,
    easing: Easing,
    values: Vec<(Property, Value)>,
}

impl Move {
    /// Writes into `look` what the keyframes say at `t`; `rest` is the part's look without animations, which stands in
    /// for a missing first or last keyframe.
    fn apply(&self, t: f64, rest: &Look, look: &mut Look) {
        for (property, _) in PROPERTIES {
            let says = |stop: &'_ Stop| {
                let value = stop.values.iter().find(|(p, _)| p == property);
                value.map(|(_, value)| (stop.at, stop.easing, value.clone()))
            };
            let before = self.stops.iter().filter(|stop| stop.at <= t);
            let after = self.stops.iter().filter(|stop| stop.at > t);
            let (from, to) = (
                before.filter_map(says).next_back(),
                // Of the stops at one offset the last written counts, on the way to it too.
                after
                    .filter_map(says)
                    .reduce(|to, next| match next.0 == to.0 {
                        true => next,
                        false => to,
                    }),
            );
            if from.is_none() && to.is_none() {
                continue;
            }
            let own = || rest.0[*property as usize].clone();
            let (start, easing, a) = from.unwrap_or_else(|| (0., self.animation.easing, own()));
            let (end, _, b) = to.unwrap_or_else(|| (1., EASE, own()));
            look.0[*property as usize] = match end > start {
                true => a.mix(&b, easing.ease((t - start) / (end - start))),
                false => a,
            };
        }
    }
}

/// A line a part moves along (`offset-path`).
#[derive(Debug)]
struct Track {
    /// Points, each with how far along it is.
    points: Vec<(Point, f64)>,
    /// Turns to where it is going.
    turns: bool,
}

impl Track {
    /// `offset-path: path("…")`.
    fn parse(offset_path: &str, turns: bool) -> Option<Self> {
        let data = offset_path
            .strip_prefix("path(")?
            .strip_suffix(')')?
            .trim()
            .trim_matches(['"', '\'']);
        let path = BezPath::from_svg(data).ok()?;
        let mut points: Vec<(Point, f64)> = Vec::new();
        for point in outlines(&path).into_iter().next()? {
            let far = points.last().map_or(0., |(p, far)| far + p.distance(point));
            points.push((point, far));
        }
        (points.len() > 1).then_some(Self { points, turns })
    }

    fn at(&self, part: f64) -> Affine {
        let whole = self.points.last().map_or(0., |(_, far)| *far);
        let far = part.clamp(0., 1.) * whole;
        let after = self.points.partition_point(|(_, at)| *at < far);
        let after = after.clamp(1, self.points.len() - 1);
        let ((a, from), (b, to)) = (self.points[after - 1], self.points[after]);
        let spot = a.lerp(b, (far - from) / (to - from).max(f64::EPSILON));
        let turn = if self.turns { (b - a).atan2() } else { 0. };
        Affine::translate(spot.to_vec2()) * Affine::rotate(turn)
    }
}

fn tolerance(path: &BezPath) -> f64 {
    let size = path.control_box().size();
    TOLERANCE.max(size.width.max(size.height) * RELATIVE_TOLERANCE)
}

/// The path as lines of points, one per subpath.
pub(crate) fn outlines(path: &BezPath) -> Vec<Vec<Point>> {
    let mut out: Vec<Vec<Point>> = Vec::new();
    kurbo::flatten(path, tolerance(path), |el| match el {
        PathEl::MoveTo(p) => out.push(vec![p]),
        PathEl::LineTo(p) => match out.last_mut() {
            Some(line) => line.push(p),
            None => out.push(vec![p]),
        },
        PathEl::ClosePath => {
            if let Some(line) = out.last_mut()
                && let Some(first) = line.first().copied()
            {
                line.push(first);
            }
        }
        // `flatten` leaves lines only.
        PathEl::QuadTo(..) | PathEl::CurveTo(..) => {}
    });
    out
}

impl Part {
    fn placed_by(&self, look: &Look) -> Affine {
        let about = |m: Affine| {
            Affine::translate(self.origin.to_vec2()) * m * Affine::translate(-self.origin.to_vec2())
        };
        let track = self.track.as_ref().map_or(Affine::IDENTITY, |track| {
            track.at(look.number(Property::OffsetDistance))
        });
        self.placed * track * about(look.transform()) * self.position
    }

    /// Its look and place; `seconds` says how long each animation has been running.
    pub(crate) fn pose(&self, seconds: &impl Fn(usize) -> f64) -> (Look, Affine) {
        let mut look = self.look.clone();
        for one in &self.moves {
            if let Some(t) = one.animation.progress(seconds(one.index)) {
                one.apply(t, &self.look, &mut look);
            }
        }
        let place = self.placed_by(&look);
        (look, place)
    }
}

impl Drawing {
    /// Reads an SVG document and works out its look: `sheet`, then the `<style>` elements in the SVG, over its
    /// attributes.
    pub fn parse(
        svg: &str,
        sheet: &Stylesheet,
        surroundings: &Surroundings,
    ) -> Result<Self, Error> {
        let document = Document::parse(svg)?;
        let root = document.root_element();
        if root.tag_name().name() != "svg" {
            return Err(Error::NotSvg(root.tag_name().name().to_owned()));
        }
        let view_box = view_box(root).ok_or(Error::NoSize)?;
        let mut sheet = sheet.clone();
        for style in root.descendants().filter(|n| n.has_tag_name_local("style")) {
            style
                .children()
                .filter_map(|n| n.text())
                .for_each(|css| sheet.push(css));
        }
        // Without its own say, reduced motion jumps: to the end of what ends, and what never ends does not start.
        let jump = surroundings.reduce_motion && !sheet.handles_reduced_motion();
        let mut reader = Reader {
            document: &document,
            around: &surroundings.around,
            reduce_motion: surroundings.reduce_motion,
            jump,
            view: view_box.size(),
            animations: Vec::new(),
            parts: 0,
            using: Vec::new(),
            end: Some(0.),
            skipped: sheet.skipped().map(str::to_owned).collect(),
            sheet: &sheet,
        };
        let mut inherited = Inherited::new(surroundings);
        for depth in 1..=surroundings.around.len() {
            let subject = Subject::Around(&surroundings.around[..depth]);
            let declared = sheet.cascade(subject, surroundings.reduce_motion, HashMap::new());
            let declared = resolve(declared, &mut inherited.variables);
            reader.inherit(&mut inherited, &declared);
        }
        let root = reader.part(root, &inherited, "")?;
        Ok(Self {
            root,
            view_box,
            playback: match (reader.animations.is_empty(), reader.end) {
                (true, _) => Playback::Still,
                (false, Some(end)) => {
                    Playback::Ends(Duration::try_from_secs_f64(end).unwrap_or(Duration::MAX))
                }
                (false, None) => Playback::Endless,
            },
            animations: reader.animations,
            skipped: reader.skipped,
        })
    }

    /// The `viewBox`, or the `width` and `height` from (0, 0).
    pub fn view_box(&self) -> Rect {
        self.view_box
    }

    /// Whether it moves, and for how long.
    pub fn playback(&self) -> Playback {
        self.playback
    }

    /// What the SVG and its CSS ask for that isn't drawn, sorted (docs/animated-svg.md): empty when all of it is.
    pub fn skipped(&self) -> impl Iterator<Item = &str> {
        self.skipped.iter().map(String::as_str)
    }
}

/// roxmltree compares namespaces too; a drawing without `xmlns` is as good.
trait LocalName {
    fn has_tag_name_local(&self, name: &str) -> bool;
}

impl LocalName for Node<'_, '_> {
    fn has_tag_name_local(&self, name: &str) -> bool {
        self.is_element() && self.tag_name().name() == name
    }
}

fn view_box(svg: Node) -> Option<Rect> {
    if let Some(view_box) = svg.attribute("viewBox") {
        let numbers: Vec<f64> = view_box
            .split([' ', ',', '\n', '\t'])
            .filter_map(|n| n.parse().ok())
            .collect();
        let &[x, y, w, h] = numbers.as_slice() else {
            return None;
        };
        return (w > 0. && h > 0.).then(|| Rect::new(x, y, x + w, y + h));
    }
    let size = |name| number(svg.attribute(name)?, f64::NAN).filter(|n| *n > 0.);
    Some(Rect::new(0., 0., size("width")?, size("height")?))
}

/// `view_box` as large as fits `into`, in its middle (`preserveAspectRatio`'s default).
pub(crate) fn contain(view_box: Rect, into: Rect) -> Affine {
    let scale = (into.width() / view_box.width()).min(into.height() / view_box.height());
    Affine::translate(into.center().to_vec2())
        * Affine::scale(scale)
        * Affine::translate(-view_box.center().to_vec2())
}

/// What children take from their parents.
#[derive(Clone)]
struct Inherited {
    variables: Arc<Variables>,
    colour: Rgba,
    fill: Option<Rgba>,
    stroke: Option<Rgba>,
    fill_opacity: f64,
    stroke_opacity: f64,
    stroke_width: f64,
    dash_offset: f64,
    visible: bool,
    pen: Pen,
}

impl Inherited {
    fn new(surroundings: &Surroundings) -> Self {
        Self {
            variables: surroundings.variables.clone(),
            colour: surroundings.colour,
            fill: colour("black"),
            stroke: None,
            fill_opacity: 1.,
            stroke_opacity: 1.,
            stroke_width: 1.,
            dash_offset: 0.,
            visible: true,
            pen: Pen {
                fill_rule: FillRule::NonZero,
                cap: Cap::Butt,
                join: Join::Miter,
                miter_limit: 4.,
                dashes: Vec::new(),
                font_size: 16.,
                font_weight: FontWeight::NORMAL,
                font_family: None,
                anchor: Anchor::Start,
            },
        }
    }
}

fn faded(paint: Option<Rgba>, opacity: f64) -> Option<Rgba> {
    paint.map(|colour| Rgba {
        a: colour.a * opacity as f32,
        ..colour
    })
}

/// A paint without `url()`; `None` for a value that isn't one.
fn plain_paint(value: &str, current: Rgba) -> Option<Option<Rgba>> {
    match value {
        "none" => Some(None),
        value if value.eq_ignore_ascii_case("currentcolor") => Some(Some(current)),
        value => colour(value).map(Some),
    }
}

/// `translate`, `rotate`, `scale` and `transform` as one list, in the order CSS applies them; `None` when none is there.
fn transforms<'a>(get: impl Fn(&str) -> Option<&'a str>, whole: Size) -> Option<Vec<TransformFn>> {
    let mut out = None::<Vec<TransformFn>>;
    for name in ["translate", "rotate", "scale", "transform"] {
        let Some(value) = get(name) else { continue };
        let functions = match name {
            "transform" => value::transform(value, whole),
            _ if value == "none" => Some(Vec::new()),
            // `translate: 1px 2px` is `translate(1px, 2px)`.
            _ => {
                let args = split(value, char::is_whitespace).join(",");
                value::transform(&format!("{name}({args})"), whole)
            }
        };
        out.get_or_insert_default().extend(functions?);
    }
    out
}

/// Attributes that are CSS properties too (SVG's presentation attributes). To read another one, add it here and where
/// the property is used.
const PRESENTATION: &[&str] = &[
    "animation",
    "clip-path",
    "color",
    "display",
    "fill",
    "fill-opacity",
    "fill-rule",
    "filter",
    "font-family",
    "font-size",
    "font-weight",
    "mask",
    "opacity",
    "stroke",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-opacity",
    "stroke-width",
    "text-anchor",
    "visibility",
];

/// Elements that are drawn where something points at them, or never.
const NOT_DRAWN: &[&str] = &[
    "clipPath",
    "defs",
    "desc",
    "linearGradient",
    "metadata",
    "radialGradient",
    "style",
    "symbol",
    "title",
];

struct Reader<'a> {
    document: &'a Document<'a>,
    sheet: &'a Stylesheet,
    around: &'a [Compound],
    reduce_motion: bool,
    jump: bool,
    /// The view box's size: what percentages are of.
    view: Size,
    animations: Vec<AnimationKey>,
    /// How many parts there are so far.
    parts: usize,
    /// What the `<use>` elements around this one show.
    using: Vec<Node<'a, 'a>>,
    /// When the last animation ends; `None` once one never does.
    end: Option<f64>,
    skipped: BTreeSet<String>,
}

impl<'a> Reader<'a> {
    fn skip(&mut self, what: impl Into<String>) {
        self.skipped.insert(what.into());
    }

    fn by_id(&self, id: &str) -> Option<Node<'a, 'a>> {
        self.document
            .descendants()
            .find(|node| node.attribute("id") == Some(id))
    }

    /// `url(#id)` and what follows it.
    fn url(value: &str) -> Option<(&str, &str)> {
        let (id, rest) = value.strip_prefix("url(")?.split_once(')')?;
        let id = id.trim().trim_matches(['"', '\'']);
        Some((id.strip_prefix('#')?, rest.trim()))
    }

    /// A paint; `None` for a value that isn't one, which leaves the property as it was.
    fn paint(&mut self, value: &str, current: Rgba) -> Option<Option<Rgba>> {
        if let Some((id, fallback)) = Self::url(value) {
            self.skip(format!("gradient or pattern #{id}: drawn in one colour"));
            return match fallback {
                "" => Some(self.middle_colour(id)),
                fallback => self.paint(fallback, current),
            };
        }
        plain_paint(value, current)
    }

    /// A gradient's stops, evenly mixed.
    fn middle_colour(&self, gradient: &str) -> Option<Rgba> {
        let stops = self.by_id(gradient)?.children();
        let colours: Vec<Rgba> = stops
            .filter(|node| node.has_tag_name_local("stop"))
            .filter_map(|stop| {
                let mut said: HashMap<String, String> = stop
                    .attributes()
                    .map(|a| (a.name().to_owned(), a.value().to_owned()))
                    .collect();
                let subject = Subject::Element(stop, self.around);
                said = self.sheet.cascade(subject, self.reduce_motion, said);
                let opacity = said.get("stop-opacity").and_then(|o| number(o, 1.));
                let colour = said.get("stop-color").map_or("black", String::as_str);
                faded(value::colour(colour), opacity.unwrap_or(1.))
            })
            .collect();
        let count = colours.len() as f32;
        let sum = colours.iter().copied().reduce(|a, b| Rgba {
            r: a.r + b.r,
            g: a.g + b.g,
            b: a.b + b.b,
            a: a.a + b.a,
        })?;
        Some(Rgba {
            r: sum.r / count,
            g: sum.g / count,
            b: sum.b / count,
            a: sum.a / count,
        })
    }

    /// Takes the inherited properties an element declares.
    fn inherit(&mut self, own: &mut Inherited, declared: &HashMap<String, String>) {
        let get = |name: &str| {
            let value = declared.get(name).map(String::as_str);
            value.filter(|value| *value != "inherit")
        };
        let view = self.view.width;
        let set = |to: &mut f64, name: &str, whole: f64| {
            *to = get(name).and_then(|v| number(v, whole)).unwrap_or(*to);
        };
        fn keyword<T: Copy>(to: &mut T, table: &[(&str, T)], value: Option<&str>) {
            if let Some((_, one)) = table.iter().find(|(name, _)| Some(*name) == value) {
                *to = *one;
            }
        }
        if let Some(colour) = get("color").and_then(|v| plain_paint(v, own.colour)?) {
            own.colour = colour;
        }
        for (name, to) in [("fill", &mut own.fill), ("stroke", &mut own.stroke)] {
            if let Some(paint) = get(name).and_then(|v| self.paint(v, own.colour)) {
                *to = paint;
            }
        }
        set(&mut own.fill_opacity, "fill-opacity", 1.);
        set(&mut own.stroke_opacity, "stroke-opacity", 1.);
        set(&mut own.stroke_width, "stroke-width", view);
        set(&mut own.dash_offset, "stroke-dashoffset", view);
        if let Some(visibility) = get("visibility") {
            own.visible = visibility == "visible";
        }
        let pen = &mut own.pen;
        set(&mut pen.miter_limit, "stroke-miterlimit", 1.);
        keyword(&mut pen.fill_rule, FILL_RULES, get("fill-rule"));
        keyword(&mut pen.cap, CAPS, get("stroke-linecap"));
        keyword(&mut pen.join, JOINS, get("stroke-linejoin"));
        keyword(&mut pen.anchor, ANCHORS, get("text-anchor"));
        if let Some(dashes) = get("stroke-dasharray") {
            pen.dashes = dashes
                .split([' ', ','])
                .filter_map(|dash| number(dash, view))
                .collect();
            // An odd list runs twice, so a dash that was drawn is a gap the second time.
            if pen.dashes.len() % 2 == 1 {
                pen.dashes.extend_from_within(..);
            }
            if pen.dashes.iter().sum::<f64>() <= 0. || pen.dashes.iter().any(|dash| *dash < 0.) {
                pen.dashes.clear();
            }
        }
        // `font: bold 14px/1.2 Inter, sans-serif`
        if let Some(font) = get("font") {
            let words = split(font, char::is_whitespace);
            let size = |word: &str| number(word.split('/').next()?.strip_suffix("px")?, 1.);
            if let Some(at) = words.iter().position(|word| size(word).is_some()) {
                pen.font_size = size(words[at]).unwrap_or(pen.font_size);
                pen.font_family = family(&words[at + 1..].join(" "));
                pen.font_weight = words[..at]
                    .iter()
                    .find_map(|word| weight(word))
                    .unwrap_or(FontWeight::NORMAL);
            }
        }
        let parent_size = pen.font_size;
        set(&mut pen.font_size, "font-size", parent_size);
        if let Some(weight) = get("font-weight").and_then(weight) {
            pen.font_weight = weight;
        }
        if let Some(name) = get("font-family") {
            pen.font_family = family(name);
        }
    }

    /// `key` is its name among all parts.
    fn part(&mut self, node: Node<'a, 'a>, parent: &Inherited, key: &str) -> Result<Part, Error> {
        self.parts += 1;
        let mut declared: HashMap<String, String> = node
            .attributes()
            .filter(|a| PRESENTATION.contains(&a.name()))
            .map(|a| (a.name().to_owned(), a.value().to_owned()))
            .collect();
        let subject = Subject::Element(node, self.around);
        declared = self.sheet.cascade(subject, self.reduce_motion, declared);
        let mut own = parent.clone();
        let declared = resolve(declared, &mut own.variables);
        self.inherit(&mut own, &declared);
        let get = |name: &str| declared.get(name).map(String::as_str);
        for effect in ["filter", "mask"] {
            if get(effect).is_some_and(|value| value != "none") {
                self.skip(effect);
            }
        }

        let content = self.content(node, &own)?;
        let children = self.children(node, &own, key)?;
        let bounds = children
            .iter()
            .filter_map(|child| {
                let bounds = child.bounds?;
                Some(child.placed_by(&child.look).transform_rect_bbox(bounds))
            })
            .chain(content_bounds(&content, &own.pen))
            .reduce(|a, b| a.union(b));

        let own_box = matches!(get("transform-box"), Some("fill-box" | "content-box"));
        let position = position(node);
        let reference = match (own_box, bounds) {
            (true, Some(bounds)) => position.transform_rect_bbox(bounds),
            _ => Rect::from_origin_size(Point::ZERO, self.view),
        };
        let whole = reference.size();
        // The root turns about its middle, every other element about the corner.
        let is_root = node.parent_element().is_none();
        let origin = match (get("transform-origin"), is_root) {
            (Some(origin), _) => value::origin(origin, whole),
            (None, true) => value::origin("center", whole),
            (None, false) => Point::ZERO,
        };
        let transform = transforms(get, whole);
        if transform.is_none()
            && get("transform").is_some_and(|t| value::transform(t, whole).is_none())
        {
            self.skip(format!("transform: {}", get("transform").unwrap_or("")));
        }
        let shown = get("display") != Some("none");
        let mut look = Look([
            Value::Transform(transform.clone().unwrap_or_default()),
            Value::Number(match shown {
                true => get("opacity").and_then(|o| number(o, 1.)).unwrap_or(1.),
                false => 0.,
            }),
            Value::Paint(faded(own.fill, own.fill_opacity)),
            Value::Paint(faded(own.stroke, own.stroke_opacity)),
            Value::Number(own.stroke_width),
            Value::Number(own.dash_offset),
            Value::Number(
                get("offset-distance")
                    .and_then(|d| number(d, 1.))
                    .unwrap_or(0.),
            ),
        ]);
        let track = get("offset-path")
            .filter(|path| *path != "none")
            .and_then(|path| {
                let turns = get("offset-rotate").is_none_or(|rotate| rotate.starts_with("auto"));
                let track = Track::parse(path, turns);
                if track.is_none() {
                    self.skip(format!("offset-path: {path}"));
                }
                track
            });
        let moves = match shown {
            true => self.moves(&declared, &own, whole, key, &mut look),
            false => Vec::new(),
        };
        Ok(Part {
            visible: own.visible,
            placed: match transform {
                // CSS's transform takes the attribute's place.
                Some(_) => Affine::IDENTITY,
                None => attribute_transform(node)?,
            },
            position,
            clip: get("clip-path")
                .filter(|clip| *clip != "none")
                .map(|clip| self.clip(clip))
                .transpose()?
                .flatten(),
            pen: own.pen,
            origin: reference.origin() + origin.to_vec2(),
            content,
            look,
            moves,
            track,
            children,
            bounds,
        })
    }

    fn content(&mut self, node: Node, own: &Inherited) -> Result<Content, Error> {
        let tag = node.tag_name().name();
        match tag {
            "svg" | "g" | "a" | "use" | "symbol" | "switch" => return Ok(Content::Group),
            "text" => {
                if node.children().any(|child| child.is_element()) {
                    self.skip("elements inside <text>");
                }
                let text: String = node.children().filter_map(|child| child.text()).collect();
                let text: Vec<&str> = text.split_whitespace().collect();
                return Ok(Content::Text {
                    text: text.join(" ").into(),
                    at: Point::new(
                        length(node, "x", self.view.width).unwrap_or(0.),
                        length(node, "y", self.view.height).unwrap_or(0.),
                    ),
                });
            }
            _ => {}
        }
        let Some(path) = shape(node, self.view)? else {
            self.skip(format!("<{tag}>"));
            return Ok(Content::Group);
        };
        let mut dash_scale = 1.;
        if !own.pen.dashes.is_empty() {
            let length = path.perimeter(tolerance(&path));
            let counted = node.attribute("pathLength").and_then(|n| number(n, 1.));
            if let Some(counted) = counted.filter(|n| *n > 0.) {
                dash_scale = length / counted;
            }
            let period = own.pen.dashes.iter().sum::<f64>() * dash_scale;
            if length > period * MOST_DASHES {
                self.skip("stroke-dasharray: too many dashes");
                // No dashes: a solid line.
                dash_scale = 0.;
            }
        }
        Ok(Content::Path { path, dash_scale })
    }

    fn children(
        &mut self,
        node: Node<'a, 'a>,
        own: &Inherited,
        key: &str,
    ) -> Result<Vec<Part>, Error> {
        let mut nodes: Vec<Node> = Vec::new();
        let is_use = node.has_tag_name_local("use");
        if is_use {
            // `href`, or the older `xlink:href`.
            let href = node.attributes().find(|a| a.name() == "href");
            let id = href.and_then(|a| a.value().strip_prefix('#'));
            match id.and_then(|id| self.by_id(id)) {
                Some(used)
                    if self.parts < MOST_PARTS
                        && !self.using.contains(&used)
                        && !node.ancestors().any(|around| around == used) =>
                {
                    nodes.push(used);
                }
                _ => self.skip(format!(
                    "<use> of {}",
                    href.map_or("nothing", |a| a.value())
                )),
            }
        } else if !node.has_tag_name_local("text") {
            nodes.extend(node.children().filter(|child| {
                child.is_element() && !NOT_DRAWN.contains(&child.tag_name().name())
            }));
        }
        let mut seen: HashMap<String, usize> = HashMap::new();
        let using = self.using.len();
        if is_use {
            self.using.extend(&nodes);
        }
        let children = nodes
            .into_iter()
            .map(|child| {
                // The same part of the next drawing has the same name, so its animations go on.
                let name = child.attribute("id").map_or_else(
                    || {
                        let class = child.attribute("class").unwrap_or("");
                        format!("{}.{class}", child.tag_name().name())
                    },
                    |id| format!("#{id}"),
                );
                let count = seen.entry(name.clone()).or_default();
                *count += 1;
                self.part(child, own, &format!("{key}/{name}:{count}"))
            })
            .collect();
        self.using.truncate(using);
        children
    }

    /// The animations of one element. Under a jump they are gone, with the ends of those that end in `look`.
    fn moves(
        &mut self,
        declared: &HashMap<String, String>,
        own: &Inherited,
        whole: Size,
        key: &str,
        look: &mut Look,
    ) -> Vec<Move> {
        let mut out = Vec::new();
        for animation in animations(declared) {
            let Some(keyframes) = self.sheet.keyframes(&animation.name) else {
                self.skip(format!("animation {}: no @keyframes", animation.name));
                continue;
            };
            let stops = keyframes
                .iter()
                .map(|keyframe| self.stop(keyframe, animation.easing, own, whole))
                .collect();
            let end = animation.end();
            let one = Move {
                index: self.animations.len(),
                animation,
                stops,
            };
            if self.jump {
                if let Some(t) = end.and_then(|end| one.animation.progress(end)) {
                    let rest = look.clone();
                    one.apply(t, &rest, look);
                }
                continue;
            }
            self.end = self.end.zip(end).map(|(a, b)| a.max(b));
            self.animations
                .push((key.to_owned(), one.animation.name.clone()));
            out.push(one);
        }
        out
    }

    fn stop(&mut self, keyframe: &Keyframe, easing: Easing, own: &Inherited, whole: Size) -> Stop {
        let said: HashMap<String, String> = keyframe
            .set
            .iter()
            .filter_map(|(k, v)| Some((k.clone(), value::substitute(v, &own.variables)?)))
            .collect();
        let get = |name: &str| said.get(name).map(String::as_str);
        let read = |property: Property, name: &str| match property {
            Property::Transform => transforms(get, whole).map(Value::Transform),
            Property::Opacity | Property::OffsetDistance => {
                number(get(name)?, 1.).map(Value::Number)
            }
            Property::StrokeWidth | Property::DashOffset => {
                number(get(name)?, self.view.width).map(Value::Number)
            }
            Property::Fill | Property::Stroke => {
                let opacity = match property {
                    Property::Fill => own.fill_opacity,
                    _ => own.stroke_opacity,
                };
                let paint = plain_paint(get(name)?, own.colour)?;
                Some(Value::Paint(faded(paint, opacity)))
            }
        };
        let values: Vec<(Property, Value)> = PROPERTIES
            .iter()
            .filter_map(|(property, name)| Some((*property, read(*property, name)?)))
            .collect();
        for name in said.keys() {
            let joins_transform = matches!(name.as_str(), "translate" | "rotate" | "scale");
            if !joins_transform && !PROPERTIES.iter().any(|(_, known)| known == name) {
                self.skipped.insert(format!("animating {name}"));
            }
        }
        Stop {
            at: keyframe.at,
            easing: keyframe.easing.unwrap_or(easing),
            values,
        }
    }

    fn clip(&mut self, clip: &str) -> Result<Option<Arc<Vec<Point>>>, Error> {
        let node = Self::url(clip)
            .and_then(|(id, _)| self.by_id(id))
            .filter(|node| {
                node.has_tag_name_local("clipPath")
                    && node.attribute("clipPathUnits") != Some("objectBoundingBox")
            });
        let shapes: Vec<Node> = node
            .iter()
            .flat_map(|node| node.children())
            .filter(|child| child.is_element())
            .collect();
        if let &[only] = shapes.as_slice()
            && let Some(mut path) = shape(only, self.view)?
        {
            path.apply_affine(attribute_transform(only)?);
            if let [outline] = outlines(&path).as_slice()
                && is_convex(outline)
            {
                return Ok(Some(Arc::new(outline.clone())));
            }
        }
        self.skip(format!("clip-path {clip}: only one convex shape can cut"));
        Ok(None)
    }
}

fn weight(s: &str) -> Option<FontWeight> {
    let named = WEIGHTS.iter().find(|(name, _)| *name == s).map(|(_, w)| *w);
    named
        .or_else(|| s.parse().ok().filter(|w| (1. ..=1000.).contains(w)))
        .map(FontWeight)
}

/// The first family of a list; `None`, the font around the drawing, for CSS's own names for the usual ones.
fn family(s: &str) -> Option<SharedString> {
    const USUAL: &[&str] = &["", "inherit", "sans-serif", "system-ui", "ui-sans-serif"];
    let first = s.split(',').next()?.trim().trim_matches(['"', '\'']);
    (!USUAL.contains(&first)).then(|| first.to_owned().into())
}

fn length(node: Node, name: &str, whole: f64) -> Option<f64> {
    number(node.attribute(name)?, whole)
}

fn attribute_transform(node: Node) -> Result<Affine, Error> {
    let Some(value) = node.attribute("transform") else {
        return Ok(Affine::IDENTITY);
    };
    let t: svgtypes::Transform = value
        .parse()
        .map_err(|_| Error::Transform(value.to_owned()))?;
    Ok(Affine::new([t.a, t.b, t.c, t.d, t.e, t.f]))
}

/// Where a `<use>` or a nested `<svg>` puts its content.
fn position(node: Node) -> Affine {
    let is_nested = node.has_tag_name_local("svg") && node.parent_element().is_some();
    if !is_nested && !node.has_tag_name_local("use") {
        return Affine::IDENTITY;
    }
    let get = |name| length(node, name, f64::NAN).filter(|n| n.is_finite());
    let at = Vec2::new(get("x").unwrap_or(0.), get("y").unwrap_or(0.));
    let inner = is_nested.then(|| view_box(node)).flatten();
    match (inner, get("width"), get("height")) {
        (Some(inner), Some(w), Some(h)) => {
            contain(inner, Rect::from_origin_size(at.to_point(), (w, h)))
        }
        _ => Affine::translate(at),
    }
}

/// A basic shape as a path; `None` when the element is not one.
fn shape(node: Node, view: Size) -> Result<Option<BezPath>, Error> {
    let x = |name| length(node, name, view.width).unwrap_or(0.);
    let y = |name| length(node, name, view.height).unwrap_or(0.);
    let either = view.to_vec2().hypot() / std::f64::consts::SQRT_2;
    // A shape without a size, or with a negative one, draws nothing.
    let ellipse = |rx: f64, ry: f64| match rx > 0. && ry > 0. {
        true => Ellipse::new((x("cx"), y("cy")), (rx, ry), 0.).to_path(TOLERANCE / 10.),
        false => BezPath::new(),
    };
    Ok(Some(match node.tag_name().name() {
        "path" => {
            let data = node.attribute("d").unwrap_or("");
            BezPath::from_svg(data).map_err(|error| Error::Path(error.to_string()))?
        }
        "circle" => {
            let r = length(node, "r", either).unwrap_or(0.);
            ellipse(r, r)
        }
        "ellipse" => ellipse(x("rx"), y("ry")),
        "line" => {
            let mut path = BezPath::new();
            path.move_to((x("x1"), y("y1")));
            path.line_to((x("x2"), y("y2")));
            path
        }
        "rect" => {
            let size = Size::new(x("width"), y("height"));
            if size.width <= 0. || size.height <= 0. {
                return Ok(Some(BezPath::new()));
            }
            // One radius stands for both.
            let rx = length(node, "rx", view.width).or_else(|| length(node, "ry", view.height));
            let ry = length(node, "ry", view.height).or_else(|| length(node, "rx", view.width));
            let rx = rx.unwrap_or(0.).clamp(0., size.width / 2.);
            let ry = ry.unwrap_or(0.).clamp(0., size.height / 2.);
            // Round corners in a space where both radii are the same.
            let squash = if rx > 0. && ry > 0. { ry / rx } else { 1. };
            let radius = if rx > 0. && ry > 0. { rx } else { 0. };
            let corners = RoundedRect::new(0., 0., size.width, size.height / squash, radius);
            let place = Affine::translate((x("x"), y("y")));
            place * Affine::scale_non_uniform(1., squash) * corners.to_path(TOLERANCE / 10.)
        }
        tag @ ("polygon" | "polyline") => {
            let points = svgtypes::PointsParser::from(node.attribute("points").unwrap_or(""));
            let mut path = BezPath::new();
            for (i, point) in points.enumerate() {
                match i {
                    0 => path.move_to(point),
                    _ => path.line_to(point),
                }
            }
            if tag == "polygon" && !path.is_empty() {
                path.close_path();
            }
            path
        }
        _ => return Ok(None),
    }))
}

fn content_bounds(content: &Content, pen: &Pen) -> Option<Rect> {
    match content {
        Content::Group => None,
        Content::Path { path, .. } => (!path.is_empty()).then(|| path.bounding_box()),
        // Near enough for turning and growing about its middle; the text is measured when it is painted.
        Content::Text { text, at } => {
            let width = text.chars().count() as f64 * pen.font_size * 0.55;
            let left = at.x
                - match pen.anchor {
                    Anchor::Start => 0.,
                    Anchor::Middle => width / 2.,
                    Anchor::End => width,
                };
            let (top, bottom) = (at.y - pen.font_size * 0.9, at.y + pen.font_size * 0.25);
            Some(Rect::new(left, top, left + width, bottom))
        }
    }
}

/// Whether the outline always turns the same way, and once round only.
fn is_convex(outline: &[Point]) -> bool {
    let mut points = outline.to_vec();
    points.dedup_by(|a, b| a.distance(*b) < 1e-6);
    if points.len() > 1 && points[0].distance(points[points.len() - 1]) < 1e-6 {
        points.pop();
    }
    let count = points.len();
    let turns = (0..count).map(|i| {
        let (a, b, c) = (points[i], points[(i + 1) % count], points[(i + 2) % count]);
        let (into, out) = (b - a, c - b);
        into.cross(out).atan2(into.dot(out))
    });
    let (left, right) = turns.fold((0., 0.), |(left, right), turn| match turn > 0. {
        true => (left + turn, right),
        false => (left, right - turn),
    });
    let once = |turned: f64| turned < std::f64::consts::TAU + 0.01;
    count > 2 && (left < 0.01 || right < 0.01) && once(left) && once(right)
}
