//! What a widget is judged by: one table of rules with their limits, and the still ones' measures. The motion rules'
//! measures are in `motion.rs`, the glass ones' in `glass.rs`; every limit is here.

use image::RgbaImage;
use parallax::gpui::MaterialTier;
use parallax::widgets::slider::elastic::Part;

use super::pixels::{self, SIDES, blend, contrast, ground, levels};
use super::plates::{Plate, Trait};
use super::record::{Drawn, Frame, Kind, Rect};
use super::stage::Look;

/// A shadow's height above the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Small,
    Medium,
    Large,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Fail,
    Warn,
    /// Written in the report, judged by nobody.
    Note,
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Rule {
    pub name: &'static str,
    pub severity: Severity,
    pub limit: f32,
    pub unit: &'static str,
    pub why: &'static str,
}

const fn rule(
    name: &'static str,
    severity: Severity,
    limit: f32,
    unit: &'static str,
    why: &'static str,
) -> Rule {
    Rule {
        name,
        severity,
        limit,
        unit,
        why,
    }
}

use Severity::{Fail, Note, Warn};

/// Every rule. "px" is logical unless it says device. To add one: a row, and its measure under the same name.
pub const RULES: &[Rule] = &[
    // Stills.
    rule(
        "draw.tier",
        Fail,
        2.,
        "tier",
        "glass must be drawn as glass, or every glass result is about the fallback",
    ),
    rule(
        "draw.glass",
        Fail,
        12.,
        "level of 255",
        "over white and over black glass looks different; its solid fallback does not",
    ),
    rule(
        "draw.blank",
        Fail,
        1.,
        "item",
        "a widget that draws nothing was not checked",
    ),
    rule(
        "pixel.whole",
        Fail,
        0.01,
        "device px",
        "an edge between two pixels is blurred",
    ),
    rule(
        "pixel.parts",
        Fail,
        1.,
        "device px",
        "a part the widget reports must be where it was drawn",
    ),
    rule(
        "geometry.table",
        Fail,
        0.,
        "px",
        "the widget's own table of derived sizes",
    ),
    rule(
        "geometry.names",
        Note,
        0.,
        "px",
        "alignment by part name, shared by all widgets: a guess for this one",
    ),
    rule(
        "geometry.checks",
        Fail,
        0.,
        "px",
        "the widget's own alignment rules",
    ),
    rule(
        "box.margin",
        Fail,
        1.,
        "px",
        "no needless margins: the box is the control",
    ),
    rule(
        "box.tap",
        Note,
        0.,
        "px",
        "a finger's target may be larger than what is drawn",
    ),
    rule(
        "box.control",
        Fail,
        0.5,
        "px",
        "a control's box is one of the theme's control sizes",
    ),
    rule(
        "box.strip",
        Fail,
        56.,
        "px",
        "a tab strip is no taller than a finger needs, and has no page inside",
    ),
    rule(
        "box.state",
        Fail,
        0.5,
        "px",
        "a state must not change the size",
    ),
    rule("box.gap", Fail, 2., "px", "joined halves touch"),
    rule(
        "surface.seen",
        Fail,
        1.05,
        ": 1",
        "a surface must differ from the page: by its shadow, its edge or its fill",
    ),
    rule(
        "radius.concentric",
        Fail,
        0.5,
        "px",
        "the inner radius is the outer one less the gap",
    ),
    rule(
        "centre.y",
        Fail,
        0.5,
        "px",
        "optical centring: capitals and icons on the middle line",
    ),
    rule(
        "centre.x",
        Fail,
        0.6,
        "px",
        "optical centring: equal room left and right",
    ),
    rule(
        "centre.ink",
        Fail,
        0.6,
        "device px",
        "one sign in a round or square box: its ink in the middle, or between its box's middle and its weight's",
    ),
    rule(
        "line.shared",
        Fail,
        0.6,
        "device px",
        "controls side by side, as tall as each other: their words stand on one line",
    ),
    rule(
        "circle.true",
        Fail,
        0.01,
        "device px",
        "a circle with one sign in it is as wide as it is tall, on whole pixels",
    ),
    rule(
        "text.overlap",
        Fail,
        0.35,
        "of a letter",
        "words must not cross each other",
    ),
    rule(
        "text.surface",
        Fail,
        0.5,
        "px",
        "words must not reach outside their own button or surface",
    ),
    rule(
        "text.outside",
        Fail,
        1.,
        "px",
        "words must not leave the widget",
    ),
    rule("contrast.text", Fail, 4.5, ": 1", "WCAG 1.4.3"),
    rule(
        "contrast.large",
        Fail,
        3.,
        ": 1",
        "WCAG 1.4.3 for letters of 24 px and up, and 1.4.11 for icons",
    ),
    rule(
        "contrast.disabled",
        Note,
        4.5,
        ": 1",
        "WCAG leaves disabled controls out",
    ),
    rule(
        "contrast.edge",
        Fail,
        3.,
        ": 1",
        "WCAG 1.4.11: what shows that a control is there",
    ),
    rule(
        "focus.reach",
        Fail,
        1.,
        "Tab",
        "WCAG 2.1.1: Tab must get to it",
    ),
    rule(
        "focus.outline",
        Fail,
        0.,
        "px",
        "the owner's decision: no outline round a focused widget, unless the theme draws a ring",
    ),
    rule(
        "focus.item",
        Fail,
        1.,
        "fill",
        "an item the arrow keys reach shows it by a fill: no outline does",
    ),
    rule(
        "focus.visible",
        Fail,
        1.,
        "change",
        "WCAG 2.4.7: the keyboard's place must show",
    ),
    rule(
        "focus.contrast",
        Fail,
        3.,
        ": 1",
        "WCAG 1.4.11 for the focus ring",
    ),
    rule(
        "shadow.reach",
        Fail,
        21.,
        "px",
        "tight, with a small taper: small 6, medium 12, large 21",
    ),
    rule(
        "shadow.falls",
        Fail,
        1.,
        "level of 255",
        "a shadow only gets lighter outwards",
    ),
    rule(
        "shadow.bands",
        Fail,
        8.,
        "device px",
        "no bands: no flat run of one level longer than this",
    ),
    rule(
        "shadow.true",
        Warn,
        2.,
        "level of 255",
        "the renderer draws the shadow its token asks for",
    ),
    rule(
        "shadow.cut",
        Fail,
        1.,
        "level of 255",
        "a clip that cuts a shadow shows as a hard edge",
    ),
    rule(
        "shadow.ring",
        Fail,
        1.,
        "device px",
        "a tight ring, one device px on every side",
    ),
    rule(
        "shadow.border",
        Fail,
        0.,
        "border",
        "one edge: the ring, not a border beside a shadow",
    ),
    // Glass.
    rule(
        "glass.flat",
        Fail,
        0.5,
        "device px",
        "frosted glass is flat up to its edge; the middle of any pane does not bend",
    ),
    rule(
        "glass.curve",
        Note,
        0.,
        "px",
        "how the edge bends the page, to read",
    ),
    rule(
        "glass.bends",
        Fail,
        1.5,
        "px",
        "clear and stained glass bends light at its edge",
    ),
    rule(
        "glass.fold",
        Fail,
        0.,
        "device px",
        "the page never runs backwards under the edge",
    ),
    rule(
        "glass.smooth",
        Fail,
        1.5,
        "device px",
        "the bend changes without a crease",
    ),
    rule(
        "glass.mirror",
        Fail,
        1.,
        "device px",
        "a plain pane has no preferred side",
    ),
    rule(
        "glass.fringe",
        Fail,
        3.,
        "device px",
        "colours split by a hair, not by a stripe",
    ),
    rule(
        "glass.edge.white",
        Fail,
        1.8,
        ": 1",
        "the refracting edge is the border: it must show on white",
    ),
    rule(
        "glass.edge.black",
        Fail,
        2.3,
        ": 1",
        "the refracting edge is the border: it must show on black",
    ),
    rule(
        "glass.rim",
        Fail,
        1.,
        "level of 255",
        "frosted glass has no rim on a plain page",
    ),
    // Motion.
    rule(
        "motion.jump",
        Fail,
        3.,
        "px a frame",
        "no teleports: a step that does not shrink when sampled finer",
    ),
    rule(
        "motion.pops",
        Fail,
        0.5,
        "opacity",
        "nothing appears or goes at once",
    ),
    rule(
        "motion.morph",
        Warn,
        1.,
        "px",
        "what opens grows out of what opened it, it does not only fade",
    ),
    rule(
        "motion.centre",
        Fail,
        0.5,
        "device px",
        "a sign stays on its shape's middle, and what grows stays on its own",
    ),
    rule(
        "motion.turns",
        Fail,
        1.,
        "px",
        "no turning back between two inputs",
    ),
    rule(
        "motion.overshoot",
        Fail,
        1.,
        "px",
        "no bounce, except on glass",
    ),
    rule(
        "motion.settles",
        Fail,
        0.52,
        "s",
        "everyday motion is over in half a second",
    ),
    rule(
        "motion.exit",
        Fail,
        0.9,
        "of the entrance",
        "exits are about 20 % faster",
    ),
    rule(
        "motion.exit.short",
        Warn,
        0.65,
        "of the entrance",
        "exits are about 20 % faster, not half as long",
    ),
    rule(
        "motion.speed",
        Fail,
        0.35,
        "of the top speed",
        "an interrupted motion keeps its speed",
    ),
    rule(
        "motion.reduced",
        Fail,
        1.,
        "px",
        "with reduced motion everything lands at once",
    ),
    rule(
        "motion.idle",
        Fail,
        2.,
        "frames a second",
        "nothing is drawn when nothing moves",
    ),
];

pub fn find(name: &str) -> Rule {
    RULES
        .iter()
        .copied()
        .find(|r| r.name == name)
        .unwrap_or(rule(
            "unknown",
            Fail,
            0.,
            "",
            "a measure names a rule the table does not have",
        ))
}

/// One thing that is wrong, where it was seen.
#[derive(Clone, Debug)]
pub struct Finding {
    pub rule: Rule,
    /// The state or the motion.
    pub state: String,
    pub look: String,
    pub what: String,
    pub got: f32,
    pub limit: f32,
}

/// One still: what was drawn and its picture.
pub struct Still<'a> {
    pub plate: &'a Plate,
    pub state: &'static str,
    pub look: Look,
    pub body: Rect,
    pub frame: Frame,
    pub parts: Vec<Part>,
    pub image: RgbaImage,
    pub tier: MaterialTier,
    /// The theme's control heights, logical px.
    pub controls: Vec<f32>,
    /// Whether the theme draws a focus ring (`parts.ring`): the neutral look does not, by the owner's decision.
    pub ring: bool,
    /// Whether Tab found it, in the focus state.
    pub reached: bool,
}

impl Still<'_> {
    fn finding(&self, name: &str, got: f32, what: impl Into<String>) -> Finding {
        let rule = find(name);
        self.finding_at(name, got, rule.limit, what)
    }

    fn finding_at(&self, name: &str, got: f32, limit: f32, what: impl Into<String>) -> Finding {
        Finding {
            rule: find(name),
            state: self.state.into(),
            look: self.look.name(),
            what: what.into(),
            got,
            limit,
        }
    }

    fn whole_page(&self, r: &Rect) -> bool {
        r.w >= self.image.width() as f32 - 1. && r.h >= self.image.height() as f32 - 1.
    }

    /// What the widget drew: everything but the page and its scrims.
    pub fn drawn(&self) -> impl Iterator<Item = &Drawn> {
        (self.frame.items.iter()).filter(|i| i.seen().is_some() && !self.whole_page(&i.rect))
    }

    /// Whether something drawn later hides `item`.
    fn hidden(&self, item: &Drawn) -> bool {
        let (x, y) = item.rect.centre();
        let point = Rect {
            x,
            y,
            w: 0.1,
            h: 0.1,
        };
        self.frame.items.iter().any(|other| {
            other.order > item.order
                && other.solid()
                && (other.kind == Kind::Glass || other.fill.is_some_and(|f| f.a > 0.3))
                && other.seen().is_some_and(|s| s.holds(&point, 0.))
        })
    }

    fn logical(&self, device: f32) -> f32 {
        device / self.look.scale
    }
}

/// A row of letters or one icon: its glyphs from left to right.
struct Words<'a> {
    glyphs: Vec<&'a Drawn>,
    rect: Rect,
}

fn words<'a>(still: &'a Still) -> Vec<Words<'a>> {
    let mut ink: Vec<&Drawn> = still
        .drawn()
        .filter(|i| i.kind == Kind::Ink && !still.hidden(i))
        .collect();
    ink.sort_by(|a, b| a.rect.x.total_cmp(&b.rect.x));
    let shapes: Vec<Rect> = (still.drawn().filter(|i| i.solid()))
        .map(|i| i.rect)
        .collect();
    let mut rows: Vec<Words> = Vec::new();
    for glyph in ink {
        let r = glyph.rect;
        // Two tabs side by side hold two words, however near they come.
        let parted = |row: &Rect| {
            (shapes.iter())
                .any(|s| s.holds(&r, 0.) && s.x > row.centre().0 && s.x >= row.right() - 1.)
        };
        let near = rows.iter_mut().find(|row| {
            let tall = row.rect.h.max(r.h);
            // A chosen part of a date has its own colour and ground.
            row.glyphs[0].fill == glyph.fill
                && r.x - row.rect.right() < 0.45 * tall
                && !parted(&row.rect)
                && r.y < row.rect.bottom()
                && r.bottom() > row.rect.y
        });
        match near {
            Some(row) => {
                row.rect = row.rect.join(&r);
                row.glyphs.push(glyph);
            }
            None => rows.push(Words {
                glyphs: vec![glyph],
                rect: r,
            }),
        }
    }
    rows
}

type Measure = fn(&Still) -> Vec<Finding>;

/// The measures of one still. To add one: a function here.
const MEASURES: &[Measure] = &[
    tier,
    blank,
    whole,
    parts,
    margin,
    strip,
    control,
    gap,
    surface,
    concentric,
    signs,
    shared_line,
    overlap,
    on_surface,
    text_contrast,
    edge_contrast,
    shadows,
];

pub fn judge(still: &Still) -> Vec<Finding> {
    MEASURES.iter().flat_map(|m| m(still)).collect()
}

fn tier(s: &Still) -> Vec<Finding> {
    if s.tier == MaterialTier::Full {
        return Vec::new();
    }
    vec![s.finding(
        "draw.tier",
        s.tier as u8 as f32,
        format!("drawn at {:?}", s.tier),
    )]
}

fn blank(s: &Still) -> Vec<Finding> {
    if s.drawn().next().is_some() {
        return Vec::new();
    }
    vec![s.finding("draw.blank", 0., "nothing was drawn")]
}

fn off_whole(r: &Rect) -> f32 {
    [r.x, r.y, r.right(), r.bottom()]
        .iter()
        .map(|e| (e - e.round()).abs())
        .fold(0., f32::max)
}

/// Held, a control is drawn a little smaller (`parts.press_morph.scale`): no edge of it falls on a pixel's then.
const HELD: &str = "press";

fn whole(s: &Still) -> Vec<Finding> {
    if s.state == HELD {
        return Vec::new();
    }
    // GPUI rounds a quad's edges itself, which hides the fault: a generic widget's own parts are read before that.
    let limit = find("pixel.whole").limit;
    // A part drawn as a stroke (an arc, a tick) has round or slanting edges: they lie on no grid.
    let stroke = |r: &Rect| {
        s.drawn()
            .filter(|i| i.kind == Kind::Path)
            .any(|i| r.gaps(&i.rect).iter().all(|gap| gap.abs() < 2.))
    };
    let parts = s.parts.iter().filter(|p| p.opacity > 0.).filter_map(|p| {
        let b = p.bounds;
        let r = Rect {
            x: b.origin.x,
            y: b.origin.y,
            w: b.size.width,
            h: b.size.height,
        };
        (!stroke(&r)).then(|| (p.name.to_string(), off_whole(&r)))
    });
    let quads = s
        .drawn()
        .filter(|i| i.kind == Kind::Quad)
        .map(|i| (named(i), off_whole(&i.rect)));
    parts
        .chain(quads)
        .filter(|(_, off)| *off > limit)
        .map(|(name, off)| s.finding("pixel.whole", off, format!("{name} edge off the grid")))
        .collect()
}

/// Parts that are one filled shape: their quad must be there. Text, icons and hit areas are not.
const SHAPES: [&str; 9] = [
    "bg",
    "track",
    "rail",
    "thumb",
    "knob",
    "panel",
    "bar",
    "indicator",
    "field",
];

fn parts(s: &Still) -> Vec<Finding> {
    let limit = find("pixel.parts").limit;
    let mut out = Vec::new();
    for part in (s.parts.iter()).filter(|p| p.opacity > 0.5 && SHAPES.contains(&p.name)) {
        let b = part.bounds;
        let r = Rect {
            x: b.origin.x,
            y: b.origin.y,
            w: b.size.width,
            h: b.size.height,
        };
        let nearest = s
            .drawn()
            .filter(|i| i.solid() || i.kind == Kind::Path)
            .map(|i| {
                let g = r.gaps(&i.rect);
                g.iter().map(|v| v.abs()).fold(0., f32::max)
            })
            .fold(f32::MAX, f32::min);
        if nearest > limit && nearest < f32::MAX {
            out.push(s.finding(
                "pixel.parts",
                nearest,
                format!("{} is drawn elsewhere", part.name),
            ));
        }
    }
    out
}

fn named(i: &Drawn) -> String {
    format!("{:?} {:.0}x{:.0}", i.kind, i.rect.w, i.rect.h).to_lowercase()
}

/// Whether it can be told from the page behind it: a sheet of page colour is empty room.
fn told(s: &Still, i: &Drawn) -> bool {
    let page = pixels::page(&s.image);
    match i.kind {
        Kind::Shadow => false,
        Kind::Quad => [i.fill, i.border]
            .into_iter()
            .flatten()
            .any(|c| levels(blend(c, page), page) >= 2.),
        _ => true,
    }
}

/// What the widget paints in its own box, its shadow and a popup left out.
fn painted(s: &Still) -> Option<Rect> {
    // What has a shadow is told from the page by it.
    let lifted: Vec<&Drawn> = raised(s).into_iter().map(|(body, _)| body).collect();
    s.drawn()
        .filter(|i| told(s, i) || lifted.iter().any(|l| std::ptr::eq(*l, *i)))
        .filter_map(|i| i.seen())
        .filter(|r| r.cut(&s.body).is_some())
        .reduce(|a, b| a.join(&b))
}

fn margin(s: &Still) -> Vec<Finding> {
    // A surface that cannot be seen has no margins to judge: `surface.seen` tells that.
    if s.state != "rest" || s.plate.is(Trait::Loose) || s.plate.is(Trait::Surface) {
        return Vec::new();
    }
    let Some(paint) = painted(s) else {
        return Vec::new();
    };
    let mut gaps = s.body.gaps(&paint).map(|g| s.logical(g));
    // A switch or a checkbox is as tall as the controls it stands beside: that room is its row's.
    if s.controls
        .iter()
        .any(|c| (s.logical(s.body.h) - c).abs() < 0.5)
    {
        (gaps[1], gaps[3]) = (0., 0.);
    }
    // A bar as wide as its place has room beside its words.
    if s.plate.is(Trait::Fills) {
        (gaps[0], gaps[2]) = (0., 0.);
    }
    let got = gaps.iter().copied().fold(0., f32::max);
    if got <= find("box.margin").limit {
        return Vec::new();
    }
    let what = format!(
        "the box is {:.0}x{:.0}, the widget in it {:.0}x{:.0}: empty {:.0} left, {:.0} above, {:.0} right, {:.0} below",
        s.logical(s.body.w),
        s.logical(s.body.h),
        s.logical(paint.w),
        s.logical(paint.h),
        gaps[0].max(0.),
        gaps[1].max(0.),
        gaps[2].max(0.),
        gaps[3].max(0.),
    );
    let rule = if s.look.touch {
        "box.tap"
    } else {
        "box.margin"
    };
    vec![s.finding(rule, got, what)]
}

/// A strip of tabs is a strip: what the app shows under it is the app's.
fn strip(s: &Still) -> Vec<Finding> {
    let h = s.logical(s.body.h);
    if s.state != "rest" || !s.plate.is(Trait::Strip) || h <= find("box.strip").limit {
        return Vec::new();
    }
    let what = format!(
        "{:.0}x{h:.0}: it brings content of its own besides its tabs",
        s.logical(s.body.w)
    );
    vec![s.finding("box.strip", h, what)]
}

fn control(s: &Still) -> Vec<Finding> {
    if s.state != "rest" || !s.plate.is(Trait::Control) || s.look.touch {
        return Vec::new();
    }
    let h = s.logical(s.body.h);
    let off = (s.controls.iter())
        .map(|c| (h - c).abs())
        .fold(f32::MAX, f32::min);
    let limit = find("box.control").limit;
    if off <= limit {
        return Vec::new();
    }
    let what = format!("{h:.0} px tall; the theme's controls are {:?}", s.controls);
    vec![s.finding("box.control", off, what)]
}

/// Between two joined halves no strip of page shows: read along the middle of the body.
fn gap(s: &Still) -> Vec<Finding> {
    let Some(limit) = s.plate.traits.iter().find_map(|t| match t {
        Trait::Joined(px) => Some(*px),
        _ => None,
    }) else {
        return Vec::new();
    };
    if s.state != "rest" {
        return Vec::new();
    }
    let Some(paint) = painted(s) else {
        return Vec::new();
    };
    let page = pixels::page(&s.image);
    // Above the words, inside the fill.
    let y = (paint.y + paint.h * 0.2) as i32;
    let (mut run, mut worst) = (0, 0);
    let inside = paint.x as i32 + 4..paint.right() as i32 - 4;
    for x in inside {
        let bare = pixels::at(&s.image, x, y).is_some_and(|c| levels(c, page) < 2.);
        run = if bare { run + 1 } else { 0 };
        worst = worst.max(run);
    }
    let got = s.logical(worst as f32);
    if got <= limit + 0.01 {
        return Vec::new();
    }
    vec![s.finding_at(
        "box.gap",
        got,
        limit,
        format!("{got:.1} px of page between the halves"),
    )]
}

/// The largest thing with a shadow, or that calls itself raised, differs from the page.
fn surface(s: &Still) -> Vec<Finding> {
    if s.plate.level().is_none() && !s.plate.is(Trait::Surface) {
        return Vec::new();
    }
    let page = pixels::page(&s.image);
    let larger = |a: &&Drawn, b: &&Drawn| (a.rect.w * a.rect.h).total_cmp(&(b.rect.w * b.rect.h));
    let lifted = raised(s).into_iter().map(|(body, _)| body).max_by(larger);
    // What opens is not there yet at rest.
    if lifted.is_none() && !s.plate.is(Trait::Surface) {
        return Vec::new();
    }
    let Some(body) = lifted.or_else(|| s.drawn().filter(|i| i.solid()).max_by(larger)) else {
        return vec![s.finding(
            "surface.seen",
            1.,
            "it has no fill, edge or glass of its own",
        )];
    };
    let ring = |by: f32| {
        let r = body.rect.grow(by);
        let (cx, cy) = r.centre();
        [
            (r.x, cy),
            (r.right() - 1., cy),
            (cx, r.y),
            (cx, r.bottom() - 1.),
        ]
        .iter()
        .filter_map(|(x, y)| pixels::at(&s.image, *x as i32, *y as i32))
        .map(|c| contrast(c, page))
        .fold(1., f32::max)
    };
    let got = [2., 1., 0., -1., -3.]
        .map(ring)
        .into_iter()
        .fold(1., f32::max);
    let limit = find("surface.seen").limit;
    if got >= limit {
        return Vec::new();
    }
    let what = format!("{} is {got:.2} : 1 against the page", named(body));
    vec![s.finding("surface.seen", got, what)]
}

fn concentric(s: &Still) -> Vec<Finding> {
    if s.state == "focus" && !s.ring {
        return Vec::new();
    }
    let limit = find("radius.concentric").limit;
    let shapes: Vec<&Drawn> = s
        .drawn()
        .filter(|i| i.solid() && !i.line && i.rect.w > 8. && i.rect.h > 8.)
        .collect();
    let mut out = Vec::new();
    for inner in &shapes {
        // The nearest shape around it.
        let outer = shapes
            .iter()
            .filter(|o| !std::ptr::eq(**o, *inner) && o.rect.holds(&inner.rect, 0.01))
            .filter(|o| o.rect.away(&inner.rect) > 0.5)
            .min_by(|a, b| {
                a.rect
                    .away(&inner.rect)
                    .total_cmp(&b.rect.away(&inner.rect))
            });
        let Some(outer) = outer else { continue };
        let [left, top, right, bottom] = outer.rect.gaps(&inner.rect);
        // Corner → the two gaps that meet there.
        let corners = [(left, top), (right, top), (right, bottom), (left, bottom)];
        for (corner, (a, b)) in corners.into_iter().enumerate() {
            let around = outer.radii[corner].min(outer.rect.w.min(outer.rect.h) / 2.);
            // Only where the inner corner sits in the outer one's curve, as deep on both sides.
            if (a - b).abs() > 1. || a >= around || around < 1. {
                continue;
            }
            let half = inner.rect.w.min(inner.rect.h) / 2.;
            // A continuous corner loses more to run parallel (RadiusTokens::within).
            let less = match inner.continuous && outer.continuous {
                true => 1.2 * a,
                false => a,
            };
            if less >= around {
                continue;
            }
            let want = (around - less).min(half);
            let got = inner.radii[corner].min(half);
            let off = s.logical((got - want).abs());
            // A corner the outer shape's own clip rounds is right whatever its quad says.
            let clipped = got < 0.5 && a < 0.5;
            if off > limit && !clipped {
                let what = format!(
                    "{} in {}: radius {:.1}, wants {:.1} ({:.1} less the gap of {:.1})",
                    named(inner),
                    named(outer),
                    s.logical(got),
                    s.logical(want),
                    s.logical(around),
                    s.logical(less)
                );
                out.push(s.finding("radius.concentric", off, what));
                break;
            }
        }
    }
    out
}

fn overlap(s: &Still) -> Vec<Finding> {
    let mut out = Vec::new();
    let ink: Vec<&Drawn> = (s.drawn())
        .filter(|i| i.kind == Kind::Ink && !s.hidden(i) && i.alpha() > 0.3)
        .collect();
    let limit = find("text.overlap").limit;
    let mut worst = 0f32;
    for (i, a) in ink.iter().enumerate() {
        for b in &ink[i + 1..] {
            if let Some(cut) = a.rect.cut(&b.rect) {
                let small = (a.rect.w * a.rect.h).min(b.rect.w * b.rect.h);
                // Marks over a letter (an accent, an underline's gap) are thin: only letters count.
                if small > 9. * s.look.scale * s.look.scale {
                    worst = worst.max(cut.w * cut.h / small);
                }
            }
        }
    }
    if worst > limit {
        out.push(s.finding(
            "text.overlap",
            worst,
            "letters of two words lie on each other",
        ));
    }
    if !s.plate.is(Trait::Loose) && s.state != "open" {
        let slack = find("text.outside").limit;
        for row in words(s) {
            let gaps = s.body.gaps(&row.rect).map(|g| s.logical(-g));
            let past = gaps[0].max(gaps[2]);
            if past > slack && row.rect.cut(&s.body).is_some() {
                let what = format!("words end {past:.0} px outside the widget");
                out.push(s.finding("text.outside", past, what));
            }
        }
    }
    out
}

/// Every row of words lies inside the smallest shape it stands on: its button, its row, its panel.
fn on_surface(s: &Still) -> Vec<Finding> {
    let mut out = Vec::new();
    let window = Rect {
        x: 0.,
        y: 0.,
        w: self_w(s),
        h: self_h(s),
    };
    for row in words(s) {
        // What the window cuts off is cut from the words and from their surface alike.
        let Some(row_seen) = row.rect.cut(&window) else {
            continue;
        };
        let (x, y) = row_seen.centre();
        let own = s
            .drawn()
            .filter(|i| i.solid() && (i.kind == Kind::Glass || i.fill.is_some_and(|f| f.a > 0.02)))
            .filter(|i| told(s, i) && !s.hidden(i))
            .filter_map(|i| i.seen())
            .filter(|r| r.x < x && x < r.right() && r.y < y && y < r.bottom())
            // A thumb or a caret under a letter carries no words.
            .filter(|r| r.w > row_seen.w * 0.5 && r.h > row_seen.h * 0.8)
            .min_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)));
        let Some(own) = own else { continue };
        let past = own.gaps(&row_seen).map(|g| s.logical(-g));
        let got = past.iter().copied().fold(0., f32::max);
        if got > find("text.surface").limit {
            let what = format!(
                "words {:.0} px wide reach {got:.1} px outside their own {:.0}x{:.0} surface",
                s.logical(row_seen.w),
                s.logical(own.w),
                s.logical(own.h)
            );
            out.push(s.finding("text.surface", got, what));
        }
    }
    out
}

/// What to look at from close by: the largest thing raised, else the largest shape that is told from the page.
pub fn subject_of(s: &Still) -> Rect {
    let larger = |a: &Rect, b: &Rect| (a.w * a.h).total_cmp(&(b.w * b.h));
    let raised = raised(s).into_iter().map(|(body, _)| body.rect);
    let shapes = s
        .drawn()
        .filter(|i| i.solid() && told(s, i))
        .filter_map(|i| i.seen());
    raised
        .max_by(larger)
        .or_else(|| shapes.max_by(larger))
        .or_else(|| painted(s))
        .unwrap_or(s.body)
}

/// Words and icons against what they stand on.
fn text_contrast(s: &Still) -> Vec<Finding> {
    let mut out = Vec::new();
    for row in words(s) {
        let Some(fill) = row.glyphs[0].fill else {
            continue;
        };
        let on = ground(&s.image, row.rect.grow(2.));
        let got = contrast(blend(fill, on), on);
        let tall = s.logical(row.rect.h);
        // One glyph by itself is an icon; letters of 24 px have capitals of about 17.
        let large = row.glyphs.len() == 1 || tall > 17.;
        let rule = match (s.state, large) {
            ("disabled", _) => "contrast.disabled",
            (_, true) => "contrast.large",
            (_, false) => "contrast.text",
        };
        if got < find(rule).limit - 0.005 {
            let at = (
                s.logical(row.rect.x - s.body.x),
                s.logical(row.rect.y - s.body.y),
            );
            let what = format!(
                "{} at ({:.0}, {:.0}) is {got:.2} : 1",
                if row.glyphs.len() == 1 {
                    "icon"
                } else {
                    "text"
                },
                at.0,
                at.1
            );
            out.push(s.finding(rule, got, what));
        }
    }
    out
}

/// What shows that a control is there: the strongest of its fill, border and drawn edge against the page.
fn edge_contrast(s: &Still) -> Vec<Finding> {
    if !s.plate.is(Trait::Edged) || s.state != "rest" {
        return Vec::new();
    }
    let page = pixels::page(&s.image);
    let got = s
        .drawn()
        .filter(|i| i.kind != Kind::Ink && i.kind != Kind::Shadow)
        .filter(|i| i.rect.h > 2. && i.rect.cut(&s.body).is_some())
        .flat_map(|i| [i.fill, i.border])
        .flatten()
        .map(|c| contrast(blend(c, page), page))
        .fold(1., f32::max);
    if got >= find("contrast.edge").limit {
        return Vec::new();
    }
    vec![s.finding(
        "contrast.edge",
        got,
        format!("its strongest edge is {got:.2} : 1"),
    )]
}

/// The shape a shadow belongs to: the solid one nearest to it, drawn after it.
fn caster<'a>(s: &'a Still, shadow: &Drawn) -> Option<&'a Drawn> {
    s.drawn()
        // An outline (a focus ring) casts nothing.
        .filter(|i| i.solid() && (i.kind == Kind::Glass || i.fill.is_some_and(|f| f.a > 0.02)))
        .filter(|i| i.order >= shadow.order)
        .filter(|i| i.rect.away(&shadow.rect) < 80. * s.look.scale)
        .min_by(|a, b| {
            a.rect
                .away(&shadow.rect)
                .total_cmp(&b.rect.away(&shadow.rect))
        })
}

/// How far a shadow of each level may show, logical px.
const fn reach(level: Level) -> f32 {
    match level {
        Level::Small => 6.,
        Level::Medium => 12.,
        Level::Large => 21.,
    }
}

/// Every shape with an outer shadow, and its shadows.
pub fn raised<'a>(s: &'a Still) -> Vec<(&'a Drawn, Vec<&'a Drawn>)> {
    let mut out: Vec<(&Drawn, Vec<&Drawn>)> = Vec::new();
    for shadow in s.drawn().filter(|i| i.kind == Kind::Shadow && !i.inset) {
        let Some(body) = caster(s, shadow) else {
            continue;
        };
        match out.iter_mut().find(|(b, _)| std::ptr::eq(*b, body)) {
            Some((_, list)) => list.push(shadow),
            None => out.push((body, vec![shadow])),
        }
    }
    out
}

fn shadows(s: &Still) -> Vec<Finding> {
    let mut out = Vec::new();
    // A focus ring is drawn as a shadow too, and is meant to be dark. The shadow under it was judged at rest.
    if s.state == "focus" {
        return out;
    }
    let page = pixels::page(&s.image);
    let level = s.plate.level().unwrap_or(Level::Large);
    // Only a surface as large as this one's own level is judged by it; a thumb on it is small.
    let largest = raised(s)
        .iter()
        .map(|(b, _)| b.rect.w * b.rect.h)
        .fold(0., f32::max);
    for (body, list) in raised(s) {
        let name = named(body);
        let own = body.rect.w * body.rect.h >= largest * 0.5;
        let limit = if own {
            reach(level)
        } else {
            reach(Level::Small)
        };
        let refracts = body.kind == Kind::Glass && body.frost < 0.5;
        // The ring: a hard shadow one device px wide on every side.
        let ring = list
            .iter()
            .filter(|r| r.sigma < 0.05)
            .map(|r| r.rect.gaps(&body.rect))
            .min_by(|a, b| spread(a).total_cmp(&spread(b)));
        match ring {
            _ if refracts => {}
            None => out.push(s.finding("shadow.ring", 0., format!("{name} has no ring"))),
            Some(g) if spread(&g) > 0.05 => {
                let what = format!(
                    "{name}: the ring is {:.1} {:.1} {:.1} {:.1}",
                    g[0], g[1], g[2], g[3]
                );
                out.push(s.finding("shadow.ring", 1. + spread(&g), what));
            }
            Some(_) => {}
        }
        // Its own border, or an outline drawn over it.
        let outline = s
            .drawn()
            .filter(|i| i.kind == Kind::Quad && i.rect == body.rect);
        let border = outline.filter_map(|i| i.border).find(|b| b.a > 0.02);
        if let Some(border) = border {
            let what = format!(
                "{name} has a border ({:.0} % ink) and a shadow",
                border.a * 100.
            );
            out.push(s.finding("shadow.border", 1., what));
        }
        // Cut: the clip ends where the shadow still shows.
        for shadow in &list {
            for (side, side_name, _) in SIDES {
                let room = shadow.clip.gaps(&body.rect).map(|g| -g)[side as usize].abs();
                let inside = shadow.clip.gaps(&body.rect)[side as usize];
                let window = [0., 0., self_w(s), self_h(s)][side as usize];
                let edge = [
                    shadow.clip.x,
                    shadow.clip.y,
                    shadow.clip.right(),
                    shadow.clip.bottom(),
                ][side as usize];
                let at_window = (edge - window).abs() < 1.;
                let left = pixels::formula(&[shadow], side, body.rect, room.max(0.), page);
                if inside >= 0. && !at_window && left > find("shadow.cut").limit + 1. {
                    let what = format!(
                        "{name}: cut {:.0} px below its {side_name} edge, {left:.0} levels lost",
                        s.logical(room)
                    );
                    out.push(s.finding("shadow.cut", left, what.replace("below its", "from its")));
                }
            }
        }
        let far = (90. * s.look.scale) as i32;
        for fall in pixels::falloffs(&s.image, &s.frame, body.rect, far) {
            let shown = |v: &f32| *v >= 2.;
            let px = fall.mean.iter().rposition(shown).map_or(0, |i| i + 1);
            let got = s.logical(px as f32);
            if got > limit + 0.5 {
                let what = format!("{name}: shows {got:.0} px out on the {}", fall.name);
                out.push(s.finding_at("shadow.reach", got, limit, what));
            }
            // Past the ring's own pixel the shadow only falls.
            let rise = (fall.mean.iter().skip(2))
                .zip(fall.mean.iter().skip(1))
                .map(|(out, inn)| out - inn)
                .fold(0., f32::max);
            if rise > find("shadow.falls").limit {
                let what = format!("{name}: gets darker outwards on the {}", fall.name);
                out.push(s.finding("shadow.falls", rise, what));
            }
            let run = longest_run(&fall.line);
            if run as f32 > find("shadow.bands").limit {
                let what = format!("{name}: a band {run} device px wide on the {}", fall.name);
                out.push(s.finding("shadow.bands", run as f32, what));
            }
            let (off, at) = (fall.mean.iter().enumerate())
                .map(|(d, got)| {
                    let asked = pixels::formula(&list, fall.side, body.rect, d as f32, page);
                    ((got - asked).abs(), d)
                })
                // Glass softens its own first pixel into the page.
                .skip(usize::from(body.kind == Kind::Glass))
                .fold((0., 0), |a, b| if b.0 > a.0 { b } else { a });
            if off > find("shadow.true").limit && s.state != HELD {
                let what = format!(
                    "{name}: {off:.1} levels off its own formula {at} device px out on the {}",
                    fall.name
                );
                out.push(s.finding("shadow.true", off, what));
            }
        }
    }
    out
}

fn self_w(s: &Still) -> f32 {
    s.image.width() as f32
}
fn self_h(s: &Still) -> f32 {
    s.image.height() as f32
}

/// How far a ring is from one device px on its worst side.
fn spread(g: &[f32; 4]) -> f32 {
    g.iter().map(|v| (v - 1.).abs()).fold(0., f32::max)
}

/// The longest stretch of one level that is neither the page nor the first pixel's own.
fn longest_run(line: &[f32]) -> usize {
    let (mut best, mut run, mut last) = (0, 0, -1f32);
    for v in line {
        run = if *v == last { run + 1 } else { 1 };
        last = *v;
        // One level of 255 is seen by nobody.
        if *v >= 2. {
            best = best.max(run);
        }
    }
    best
}

/// Capitals and icons on the middle line of the shape around them; across too where the widget centres its content.
/// Read on a still at scale 4, where a letter's box is a quarter px true.
pub fn centring(s: &Still) -> Vec<Finding> {
    let mut out = Vec::new();
    let rows = words(s);
    let shapes: Vec<&Drawn> = s
        .drawn()
        .filter(|i| i.solid() && s.logical(i.rect.h) <= 64. && s.logical(i.rect.h) >= 14.)
        .filter(|i| i.fill.is_some_and(|f| f.a > 0.02) || i.border.is_some_and(|b| b.a > 0.02))
        .collect();
    for shape in &shapes {
        let inside: Vec<&Words> = rows
            .iter()
            .filter(|r| {
                shape.rect.holds(&r.rect, 0.)
                    && !shapes.iter().any(|o| {
                        !std::ptr::eq(*o, *shape)
                            && shape.rect.holds(&o.rect, 0.)
                            && o.rect.away(&shape.rect) > 1.
                            && o.rect.holds(&r.rect, 0.)
                    })
            })
            .collect();
        // Two lines in one shape are laid out by the widget, not centred one by one.
        let lines = inside
            .iter()
            .any(|a| inside.iter().any(|b| a.rect.bottom() <= b.rect.y + 1.));
        // Nor is a word under or over an icon.
        let small = |i: &&Drawn| i.kind == Kind::Path || (i.solid() && s.logical(i.rect.h) <= 32.);
        let stacked = s.drawn().filter(small).any(|i| {
            shape.rect.holds(&i.rect, 0.)
                && (inside.iter())
                    .any(|r| r.rect.y >= i.rect.bottom() - 1. || i.rect.y >= r.rect.bottom() - 1.)
        });
        if inside.is_empty() || lines || stacked {
            continue;
        }
        let middle = shape.rect.centre();
        for row in &inside {
            // Its capital, or the tallest letter that stands on the line: a small letter's middle is lower.
            let mut feet: Vec<f32> = row.glyphs.iter().map(|g| g.rect.bottom()).collect();
            feet.sort_by(f32::total_cmp);
            let line = feet[feet.len() / 2] + s.look.scale;
            let tall = (row.glyphs.iter().map(|g| g.rect))
                .filter(|r| r.bottom() <= line)
                .max_by(|a, b| a.h.total_cmp(&b.h));
            let Some(tall) = tall.filter(|r| s.logical(r.h) > 8.6) else {
                continue;
            };
            let off = s.logical(tall.centre().1 - middle.1);
            if off.abs() > find("centre.y").limit {
                let what = format!("{:+.2} px off the middle of {}", off, named(shape));
                out.push(s.finding("centre.y", off.abs(), what));
            }
        }
        if s.plate.is(Trait::Centred) {
            let all = (inside.iter().map(|r| r.rect)).reduce(|a, b| a.join(&b));
            if let Some(all) = all {
                let off = s.logical(all.centre().0 - middle.0);
                if off.abs() > find("centre.x").limit {
                    let what = format!("{:+.2} px off the middle of {}", off, named(shape));
                    out.push(s.finding("centre.x", off.abs(), what));
                }
            }
        }
    }
    out
}

/// The line a row of letters stands on: where most of its tall letters end. None when fewer than two agree: a hyphen, a
/// sign or a lone "y" does not tell.
fn base_line(row: &Words) -> Option<f32> {
    let tallest = row.glyphs.iter().map(|g| g.rect.h).fold(0., f32::max);
    let feet: Vec<f32> = (row.glyphs.iter().map(|g| g.rect))
        .filter(|r| r.h > 0.6 * tallest)
        .map(|r| r.bottom())
        .collect();
    let on = |line: f32| feet.iter().filter(|f| (*f - line).abs() < 0.5).count();
    let line = feet
        .iter()
        .copied()
        .max_by(|a, b| on(*a).cmp(&on(*b)).then(b.total_cmp(a)))?;
    (on(line) >= 2 && on(line) * 2 >= feet.len()).then_some(line)
}

/// The words of controls side by side stand on one line. Only controls of one line each: a label over its value, or a
/// title over its text, has lines of its own.
fn shared_line(s: &Still) -> Vec<Finding> {
    let shapes: Vec<&Drawn> = s
        .drawn()
        .filter(|i| i.solid() && (20. ..=64.).contains(&s.logical(i.rect.h)))
        .collect();
    let rows = words(s);
    // Each control that holds words, with the rows in it.
    let mut held: Vec<(&Drawn, Vec<&Words>)> = Vec::new();
    for row in &rows {
        let Some(shape) = shapes
            .iter()
            .filter(|i| i.rect.holds(&row.rect, 0.))
            .min_by(|a, b| a.rect.w.total_cmp(&b.rect.w))
        else {
            continue;
        };
        match held.iter_mut().find(|(i, _)| i.rect.away(&shape.rect) < 1.) {
            Some((_, rows)) => rows.push(row),
            None => held.push((shape, vec![row])),
        }
    }
    let lines: Vec<(&Drawn, f32)> = held
        .iter()
        .filter(|(_, rows)| {
            !(rows.iter()).any(|a| rows.iter().any(|b| a.rect.bottom() <= b.rect.centre().1))
        })
        .filter_map(|(shape, rows)| Some((*shape, rows.iter().find_map(|r| base_line(r))?)))
        .collect();
    let mut out = Vec::new();
    for (ix, (a, line)) in lines.iter().enumerate() {
        let off = lines[ix + 1..].iter().find(|(b, other)| {
            (a.rect.y - b.rect.y).abs() < 0.5
                && (a.rect.h - b.rect.h).abs() < 0.5
                && (a.rect.right() <= b.rect.x + 0.5 || b.rect.right() <= a.rect.x + 0.5)
                && (line - other).abs() > find("line.shared").limit
        });
        if let Some((b, other)) = off {
            let off = line - other;
            let what = format!(
                "{off:+.1} device px between the words of {} and {}",
                named(a),
                named(b)
            );
            out.push(s.finding("line.shared", off.abs(), what));
        }
    }
    out
}

/// One sign (an icon, a letter, up to three digits) alone in a round or square box: read from the picture, so a glyph's
/// side bearings and an icon's own drawing count, and an edge's shade gives its place between two pixels.
pub fn signs(s: &Still) -> Vec<Finding> {
    let mut out = Vec::new();
    let boxes: Vec<&Drawn> = s
        .drawn()
        .filter(|i| i.solid() && (10. ..=72.).contains(&s.logical(i.rect.h)) && !s.hidden(i))
        .filter(|i| s.logical((i.rect.w - i.rect.h).abs()) <= 0.5)
        .filter(|i| i.fill.is_some_and(|f| f.a > 0.02) || i.border.is_some_and(|b| b.a > 0.02))
        .collect();
    for shape in &boxes {
        let r = shape.rect;
        // A mark, a bar or a dot in it is its sign.
        let holds = |out: &Rect, i: &Drawn| {
            i.order >= shape.order && out.holds(&i.rect, 0.) && out.away(&i.rect) > 1.
        };
        if !s.drawn().any(|i| holds(&r, i)) || !shape.clip.holds(&r, 0.) {
            continue;
        }
        // The innermost box round the sign, and nothing over its edge.
        let around = boxes
            .iter()
            .any(|o| holds(&r, o) && s.drawn().any(|i| holds(&o.rect, i)));
        let across = s.drawn().any(|i| {
            i.order >= shape.order
                && !matches!(i.kind, Kind::Ink | Kind::Path)
                && i.rect.cut(&r).is_some()
                && !r.holds(&i.rect, 0.5)
                && !i.rect.holds(&r, 0.)
        });
        if around || across {
            continue;
        }
        // Inside its edge.
        let rim = match shape.border.is_some_and(|b| b.a > 0.02) {
            true => 1. + s.look.scale,
            false => 1.,
        };
        let Some(sign) = pixels::sign(&s.image, r, rim) else {
            continue;
        };
        let (mx, my) = r.centre();
        let off = [
            pixels::outside(mx, sign.middle.0, sign.weight.0),
            pixels::outside(my, sign.middle.1, sign.weight.1),
        ];
        let worst = off[0].abs().max(off[1].abs());
        if worst > find("centre.ink").limit {
            let what = format!(
                "the sign in {} is {:+.2} across, {:+.2} down off its middle, device px",
                named(shape),
                off[0],
                off[1]
            );
            out.push(s.finding("centre.ink", worst, what));
        }
        let uneven = (r.w - r.h).abs().max((r.x - r.x.round()).abs());
        let uneven = uneven.max((r.y - r.y.round()).abs());
        let round = shape.radii[0] * 2. >= r.w.min(r.h) - 0.5;
        // A press gives by a scale of its own.
        if round && uneven > find("circle.true").limit && s.state != "press" {
            let what = format!("{} is {:.2} x {:.2} device px", named(shape), r.w, r.h);
            out.push(s.finding("circle.true", uneven, what));
        }
    }
    out
}

/// What the keyboard's focus changes: something must show, and show enough.
pub fn focus(rest: &Still, focused: &Still) -> Vec<Finding> {
    if !rest.plate.is(Trait::Focusable) {
        return Vec::new();
    }
    let mut out = Vec::new();
    if !focused.reached {
        out.push(focused.finding("focus.reach", 0., "Tab does not stop at it"));
    }
    // The widget's own edge: a field may colour it, an outline goes round it.
    // An item inside it (a tab with no fill at rest) may take a fill of its own: that is the widget's too.
    let filled = focused.drawn().filter(|i| {
        i.kind == Kind::Quad
            && i.fill.is_some_and(|f| f.a > 0.02)
            && i.border.is_none_or(|b| b.a <= 0.02)
            && rest.body.holds(&i.rect, 0.5)
    });
    let edge = filled
        .fold(painted(rest).unwrap_or(rest.body), |edge, i| {
            edge.join(&i.rect)
        })
        .grow(0.5);
    let mut best = 1f32;
    let (mut changed, mut outside) = (0, 0);
    for ((x, y, a), b) in (rest.image.enumerate_pixels()).zip(focused.image.pixels()) {
        let of = |p: &image::Rgba<u8>| [p[0], p[1], p[2]].map(f32::from);
        let (a, b) = (of(a), of(b));
        if levels(a, b) >= 8. {
            changed += 1;
            best = best.max(contrast(a, b));
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            outside +=
                usize::from(x < edge.x || y < edge.y || x > edge.right() || y > edge.bottom());
        }
    }
    if !focused.ring {
        // One inside the widget (round a tab, a row) goes where no edge is at rest.
        let inside = focused.drawn().find(|i| {
            i.kind == Kind::Quad
                && i.fill.is_none_or(|f| f.a < 0.02)
                && i.border.is_some_and(|b| b.a > 0.1)
                && !(rest.drawn())
                    .any(|r| r.border.is_some_and(|b| b.a > 0.02) && r.rect.away(&i.rect) < 1.5)
        });
        if outside >= 24 {
            let what = format!("focus draws {outside} pixels outside the widget's own edge");
            out.push(focused.finding("focus.outline", outside as f32, what));
        } else if let Some(i) = inside {
            let what = format!("focus draws an outline: {}", named(i));
            out.push(focused.finding("focus.outline", focused.logical(i.rect.w), what));
        }
        return out;
    }
    // A caret alone is a few pixels: a ring or an edge goes round.
    if changed < 24 {
        out.push(focused.finding("focus.visible", changed as f32, "focus changes nothing"));
        return out;
    }
    if best < find("focus.contrast").limit {
        let what = format!("focus changes the picture by {best:.2} : 1 at most");
        out.push(focused.finding("focus.contrast", best, what));
    }
    out
}

/// The row, day or tab an arrow key went to has a fill that was not there at rest.
pub fn arrow(rest: &Still, moved: &Still) -> Vec<Finding> {
    let filled = |i: &&Drawn| {
        i.solid()
            && i.fill.is_some_and(|f| f.a > 0.02)
            // A bar under a tab counts, a hairline does not.
            && moved.logical(i.rect.w.max(i.rect.h)) >= 14.
            && moved.logical(i.rect.w.min(i.rect.h)) >= 2.
            && i.rect.cut(&rest.body).is_some()
    };
    let new = |i: &Drawn| {
        !(rest.drawn().filter(filled)).any(|r| r.fill == i.fill && r.rect.away(&i.rect) < 1.)
    };
    let shows = moved.drawn().filter(filled).any(new);
    match shows {
        true => Vec::new(),
        false => vec![moved.finding("focus.item", 0., "an arrow key fills nothing new")],
    }
}

/// A state keeps the widget's size.
pub fn sizes(rest: &Still, other: &Still) -> Vec<Finding> {
    if ["open", "long", "invalid"].contains(&other.state) {
        return Vec::new();
    }
    let (w, h) = (
        other.logical(other.body.w - rest.body.w),
        other.logical(other.body.h - rest.body.h),
    );
    let got = w.abs().max(h.abs());
    if got <= find("box.state").limit {
        return Vec::new();
    }
    vec![other.finding("box.state", got, format!("grows by {w:+.1} x {h:+.1} px"))]
}
