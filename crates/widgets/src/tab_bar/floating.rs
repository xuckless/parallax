//! The neutral look's tab bar: one shape that floats over the page, at the bottom or at the start side, and shrinks
//! to a round one as content scrolls. What it is made of is a [`Material`], and nothing here asks for the platform.
//!
//! Every place it can stand is a [`Form`]: the bar's box, its corner, each item's box and icon. A frame draws the mix of
//! them, by how far the bar is on its way (moves, resizes and springs alike), so it is one shape that morphs.

use gpui::{
    AnyElement, App, Bounds, BoxShadow, CornerShape, Edges, Element, ElementId, Entity,
    FocusHandle, GlobalElementId, Hsla, InspectorElementId, InteractiveElement as _, IntoElement,
    KeyDownEvent, LayoutId, MouseButton, ParentElement as _, Pixels, Point, SharedString, Size,
    StatefulInteractiveElement as _, Style, StyleRefinement, Styled as _, TextRun, ViewElement,
    Window, accesskit, div, point, prelude::FluentBuilder as _, px, relative, size,
};
use parallax_motion::{Curves, Lerp as _, ReduceMotion, Timing, chain::Look};
use std::time::Duration;
use web_time::Instant;

use super::{
    Destination, ItemMotion, SelectHandler, TabBar, TabBarItem, TabBarLayout, TabBarMotion,
    TabBarPart, Touch, item_icon,
};
use crate::{
    ActiveTheme as _, ControlSize, Expansion, LayoutDirection, Material, MaterialExt as _,
    Placement, SizeClass, StyleSheet, StyledExt as _, Tooltip,
    glass_ink::{IconSurface, under_icons},
    glass_motion::{draws_glass, glass_transition},
    measure::measure,
    part_draw::{focus_visible, key_visible},
    pointer::hover_by_touch,
    roving::{self, Arrows, Slot},
    scroll_link::{ScrollBehavior, ScrollLink},
    tabs::Activation,
    theme_text::Typeset as _,
    theme_tokens::{ItemMark, RadiusTokens, SideBarPlace, TabBarShape, TabBarTransitions},
    toggle_control::ThumbMotion,
};

/// How far under that width the window must go for the bar to go back: an edge dragged over the limit does not flicker.
const BAND: Pixels = px(24.);
/// How far a held item's icon gives.
const GIVE: f32 = 0.9;
/// The most of its way a scroll sends the bar off with, a second.
const FASTEST: f32 = 12.;
/// Glass on its way is longer along it, by at most this much of an item, reached at this speed, px a second; and thinner
/// across by some of that.
const STRETCH: (f32, f32, f32) = (0.14, 2400., 0.6);
/// A quiet fill in the icons' ink: the chosen row's, the item's the keyboard is on.
const FILL: f32 = 0.1;
/// A badge's digits over its height.
const COUNT: f32 = 0.72;
/// Under reduced motion the bar fades in at its new place.
const FADE: Duration = Duration::from_millis(120);

/// The theme's numbers for this bar.
#[derive(Clone, Copy)]
pub(super) struct Shape {
    margin: Pixels,
    item_width: Pixels,
    inset: Pixels,
}

/// The floating shape, in a theme whose bar floats and shows the chosen item by its icon.
pub(super) fn shape(cx: &App) -> Option<Shape> {
    let nav = &cx.theme().size.nav;
    match (nav.tab_bar_shape, nav.item_mark) {
        (
            TabBarShape::Floating {
                margin,
                item_width,
                inset,
            },
            ItemMark::Filled { .. } | ItemMark::Icon { .. },
        ) => Some(Shape {
            margin,
            item_width,
            inset,
        }),
        (TabBarShape::Floating { .. }, ItemMark::Pill) | (TabBarShape::Docked, _) => None,
    }
}

/// Whether the bar is open, or shrunk to its chosen icon, and the scroll offset it counts from: the furthest back (open)
/// or forward (shrunk) since it last changed.
#[derive(Clone, Copy)]
enum Turn {
    Open(Pixels),
    Shrunk(Pixels),
}

impl Turn {
    /// After the content moved to `offset`: a turn of less than `reach` counts for nothing.
    fn step(self, offset: Pixels, reach: Pixels) -> Self {
        match self {
            Turn::Open(from) if offset > from + reach => Turn::Shrunk(offset),
            Turn::Open(from) => Turn::Open(from.min(offset)),
            Turn::Shrunk(from) if offset <= px(0.) || offset < from - reach => Turn::Open(offset),
            Turn::Shrunk(from) => Turn::Shrunk(from.max(offset)),
        }
    }
}

/// Where the bar is, or is going.
#[derive(Clone, Copy, PartialEq)]
struct Place {
    side: bool,
    names: bool,
    shrunk: bool,
}

/// What a bar keeps across frames.
struct Dock {
    place: Place,
    turn: Turn,
    /// How far it is at the side, has its names beside the icons, and is shrunk; each 0 to 1, a spring a little past.
    side: ThumbMotion,
    names: ThumbMotion,
    shrink: ThumbMotion,
    /// How far it has come up at a new place under reduced motion.
    fade: ThumbMotion,
    /// The row the chosen fill is on, by its number.
    row: ThumbMotion,
    items: Vec<ItemMotion>,
    touch: Touch,
    link: ScrollLink,
    /// Where the content was, and when: how fast it is scrolled.
    scrolled: (Pixels, Instant),
    header: Pixels,
    badges: Vec<Pixels>,
    /// The material asked for, and what is drawn of it.
    surface: Option<(Material, IconSurface)>,
}

/// The sizes one bar is laid out with.
#[derive(Clone, Copy)]
struct Sizes {
    margin: Pixels,
    inset: Pixels,
    item_width: Pixels,
    /// An item's height, and the shrunk bar's: a control's, or the touch target.
    cell: Pixels,
    icon: Pixels,
    /// Between an icon and its name, and between rows.
    gap: Pixels,
    between: Pixels,
    /// Under a header.
    head: Pixels,
    /// The rows' corner.
    round: Pixels,
    /// A name's width beside its icon, the widest item's, badge and paddings included: a row's.
    row: Pixels,
    /// How far up an icon stands to make room for its name under it.
    lift: Pixels,
    /// The header's height, 0 without.
    header: Pixels,
    count: usize,
}

impl Sizes {
    /// Beside an icon in its cell.
    fn pad(&self) -> Pixels {
        (self.cell - self.icon) / 2.
    }

    fn bar(&self) -> Pixels {
        self.cell + self.inset * 2.
    }

    fn column(&self, names: f32) -> Size<Pixels> {
        let rows = self.count as f32;
        let header = match self.header > px(0.) {
            true => self.header + self.head,
            false => px(0.),
        };
        size(
            mix(self.cell, self.row, names) + self.inset * 2.,
            self.cell * rows + self.between * (rows - 1.).max(0.) + self.inset * 2. + header,
        )
    }

    fn below(&self, safe: &Edges<Pixels>) -> Pixels {
        below(self.margin, safe)
    }
}

/// Between the bar and the screen's bottom edge: its margin, inside a home indicator's strip, or clear of buttons.
fn below(margin: Pixels, safe: &Edges<Pixels>) -> Pixels {
    match safe.bottom > margin * 2. {
        true => safe.bottom + margin / 2.,
        false => margin,
    }
}

/// The bar in one place, in an area whose start edge is on the left.
struct Form {
    frame: Bounds<Pixels>,
    corner: Pixels,
    cells: Vec<Bounds<Pixels>>,
    icons: Vec<Point<Pixels>>,
}

impl Form {
    /// Along the bottom of an `area`, `below` its edge, as wide as its items and centred.
    fn bottom(sizes: &Sizes, area: Size<Pixels>, safe: &Edges<Pixels>, below: Pixels) -> Self {
        let room = area.width - safe.left - safe.right - sizes.margin * 2.;
        let width = (sizes.item_width * sizes.count as f32 + sizes.inset * 2.).min(room);
        let frame = Bounds::new(
            point(
                safe.left + sizes.margin + (room - width) / 2.,
                area.height - below - sizes.bar(),
            ),
            size(width, sizes.bar()),
        );
        let each = (width - sizes.inset * 2.) / sizes.count.max(1) as f32;
        let cells: Vec<_> = (0..sizes.count)
            .map(|ix| {
                let at = point(sizes.inset + each * ix as f32, sizes.inset);
                Bounds::new(frame.origin + at, size(each, sizes.cell))
            })
            .collect();
        Self {
            frame,
            corner: sizes.bar() / 2.,
            icons: cells
                .iter()
                .map(|cell| cell.center() - point(px(0.), sizes.lift))
                .collect(),
            cells,
        }
    }

    /// Shrunk to one round item at the start of `open`.
    fn shrunk(sizes: &Sizes, open: &Form) -> Self {
        let frame = Bounds::new(
            point(open.frame.left(), open.frame.bottom() - sizes.cell),
            size(sizes.cell, sizes.cell),
        );
        Self {
            frame,
            corner: sizes.cell / 2.,
            cells: vec![frame; sizes.count],
            icons: vec![frame.center(); sizes.count],
        }
    }

    /// A column at the start side.
    fn side(
        sizes: &Sizes,
        area: Size<Pixels>,
        safe: &Edges<Pixels>,
        tall: Pixels,
        names: f32,
        at: SideBarPlace,
    ) -> Self {
        let whole = sizes.column(names);
        let height = whole.height.min(tall);
        let frame = Bounds::new(
            point(
                safe.left + sizes.margin,
                match at {
                    SideBarPlace::Middle => (area.height - height) / 2.,
                    SideBarPlace::Top => safe.top + sizes.margin,
                },
            ),
            size(whole.width, height),
        );
        let first = whole.height - sizes.inset - (sizes.cell + sizes.between) * sizes.count as f32
            + sizes.between;
        let cells: Vec<_> = (0..sizes.count)
            .map(|ix| {
                let down = first + (sizes.cell + sizes.between) * ix as f32;
                Bounds::new(
                    frame.origin + point(sizes.inset, down),
                    size(whole.width - sizes.inset * 2., sizes.cell),
                )
            })
            .collect();
        Self {
            frame,
            corner: mix(
                (sizes.cell + sizes.inset * 2.) / 2.,
                sizes.round + sizes.inset,
                names,
            ),
            icons: cells
                .iter()
                .map(|cell| cell.origin + point(sizes.cell / 2., sizes.cell / 2.))
                .collect(),
            cells,
        }
    }

    /// `t` of the way to `other`.
    fn toward(&self, other: &Form, t: f32) -> Self {
        let mixed = |a: &Bounds<Pixels>, b: &Bounds<Pixels>| mix_bounds(*a, *b, t);
        Self {
            frame: mixed(&self.frame, &other.frame),
            corner: mix(self.corner, other.corner, t),
            cells: (self.cells.iter().zip(&other.cells))
                .map(|(a, b)| mixed(a, b))
                .collect(),
            icons: (self.icons.iter().zip(&other.icons))
                .map(|(a, b)| mix_point(*a, *b, t))
                .collect(),
        }
    }

    /// On the way to the column, which is not a straight one: the bar draws together towards the side first, and grows
    /// up from there, so it is one drop that moves and never a sheet across the page.
    fn gathered(&self, column: &Form, t: f32) -> Self {
        // A spring's little too much goes to both.
        let past = t - t.clamp(0., 1.);
        let across = smooth(part_of(t, 0., 0.65)) + past;
        let up = smooth(part_of(t, 0.35, 1.)) + past;
        let mixed = |a: &Bounds<Pixels>, b: &Bounds<Pixels>| {
            let (left, right) = (
                mix(a.left(), b.left(), across),
                mix(a.right(), b.right(), across),
            );
            let (top, bottom) = (mix(a.top(), b.top(), up), mix(a.bottom(), b.bottom(), up));
            Bounds::from_corners(point(left, top), point(right, bottom))
        };
        Self {
            frame: mixed(&self.frame, &column.frame),
            corner: mix(self.corner, column.corner, t),
            cells: (self.cells.iter().zip(&column.cells))
                .map(|(a, b)| mixed(a, b))
                .collect(),
            icons: (self.icons.iter().zip(&column.icons))
                .map(|(a, b)| point(mix(a.x, b.x, across), mix(a.y, b.y, up)))
                .collect(),
        }
    }

    /// Drawn out along the way it is `going`, px a second, and which way it is pulled, at most 1 long.
    fn stretched(mut self, going: Point<Pixels>, cell: Pixels) -> (Self, Point<f32>) {
        let speed = going.x.as_f32().hypot(going.y.as_f32());
        if speed < 1. {
            return (self, Point::default());
        }
        let much = (speed / STRETCH.1).min(1.);
        let (x, y) = (going.x.as_f32() / speed, going.y.as_f32() / speed);
        let by = cell * STRETCH.0 * much;
        let grown = size(
            by * (x.abs() - y.abs() * STRETCH.2),
            by * (y.abs() - x.abs() * STRETCH.2),
        );
        self.frame.origin.x -= grown.width / 2.;
        self.frame.origin.y -= grown.height / 2.;
        self.frame.size = self.frame.size + grown;
        (self, point(x * much, y * much))
    }

    /// Mirrored in an area `width` wide, for a language read from the right.
    fn mirrored(mut self, width: Pixels) -> Self {
        let turn = |b: &mut Bounds<Pixels>| b.origin.x = width - b.origin.x - b.size.width;
        turn(&mut self.frame);
        self.cells.iter_mut().for_each(turn);
        for icon in &mut self.icons {
            icon.x = width - icon.x;
        }
        self
    }
}

fn mix(a: Pixels, b: Pixels, t: f32) -> Pixels {
    a + (b - a) * t
}

fn mix_point(a: Point<Pixels>, b: Point<Pixels>, t: f32) -> Point<Pixels> {
    point(mix(a.x, b.x, t), mix(a.y, b.y, t))
}

fn mix_bounds(a: Bounds<Pixels>, b: Bounds<Pixels>, t: f32) -> Bounds<Pixels> {
    Bounds::new(
        mix_point(a.origin, b.origin, t),
        size(
            mix(a.size.width, b.size.width, t),
            mix(a.size.height, b.size.height, t),
        ),
    )
}

/// `t` leaving and arriving softly.
fn smooth(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}

/// Whether `material` is glass that bends the page: its rim is its edge, and it may bounce.
fn bends(material: &Material) -> bool {
    matches!(material, Material::Backdrop(glass) if glass.refract > 0.)
}

/// How much of `t`'s way from `from` to `to` is done, 0 to 1.
fn part_of(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0., 1.)
}

/// A bar in this frame: how far it is in each of its moves, and its sizes.
pub(super) struct Now {
    dock: Entity<Dock>,
    handles: Vec<FocusHandle>,
    place: Place,
    side: f32,
    names: f32,
    shrink: f32,
    /// How fast it shrinks and goes to the side, of the whole way a second.
    going: [f32; 2],
    fade: f32,
    row: f32,
    hidden: Pixels,
    sizes: Sizes,
    surface: IconSurface,
    motion: TabBarMotion,
    safe: Edges<Pixels>,
    rtl: bool,
}

impl Now {
    /// The safe area at the start edge.
    fn start(&self) -> Pixels {
        match self.rtl {
            true => self.safe.right,
            false => self.safe.left,
        }
    }

    /// What the bar takes at the bottom, and at the start, when it is there.
    fn below(&self) -> Pixels {
        self.sizes.bar() + self.sizes.below(&self.safe)
    }

    fn beside(&self) -> Pixels {
        self.start() + self.sizes.margin + self.sizes.column(self.names).width
    }

    /// The room a page leaves at its edges, the safe area included. A shrunk or hidden bar leaves the page as it is.
    fn room(&self) -> Edges<Pixels> {
        let start = mix(self.start(), self.beside(), self.side);
        let (left, right) = match self.rtl {
            true => (self.safe.left, start),
            false => (start, self.safe.right),
        };
        Edges {
            top: self.safe.top,
            bottom: mix(self.below(), self.safe.bottom, self.side),
            left,
            right,
        }
    }
}

/// The room a floating bar takes at the bottom of a window, the safe area included.
pub(super) fn bottom_room(window: &Window, cx: &App) -> Option<Pixels> {
    let shape = shape(cx)?;
    let safe = window.insets().safe_area;
    Some(cell(cx) + shape.inset * 2. + below(shape.margin, &safe))
}

fn cell(cx: &App) -> Pixels {
    let size = &cx.theme().size;
    size.control(ControlSize::Medium)
        .height
        .max(size.min_touch_target)
}

fn sizes(bar: &TabBar, shape: Shape, dock: &Dock, window: &Window, cx: &App) -> Sizes {
    let theme = cx.theme();
    let (tokens, nav) = (theme.size, theme.size.nav);
    let scale = cx.text_scale_factor();
    let cell = cell(cx);
    let control = tokens.control(ControlSize::Medium);
    let name = theme.text.control(ControlSize::Medium);
    let pad = (cell - nav.icon_size) / 2.;
    let mut font = window.text_style().font();
    font.weight = name.weight;
    let widest = bar.items.iter().enumerate().map(|(ix, item)| {
        let run = TextRun {
            len: item.label.len(),
            font: font.clone(),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let text = window
            .text_system()
            .shape_line(item.label.clone(), name.size * scale, &[run], None)
            .width;
        let badge = match (&item.badge, item.dot) {
            (Some(_), _) => dock.badges.get(ix).copied().unwrap_or(nav.badge_size) + control.gap,
            (None, true) => nav.badge_size / 2. + control.gap,
            (None, false) => px(0.),
        };
        text.ceil() + badge
    });
    let widest = widest.fold(px(0.), |a, b| a.max(b));
    let caption = theme.text.caption.line(scale) + tokens.overlay_offset / 2.;
    let under = bar.labels == Some(true);
    Sizes {
        margin: shape.margin,
        inset: shape.inset,
        item_width: shape.item_width,
        cell,
        icon: nav.icon_size,
        gap: control.gap,
        between: tokens.overlay_offset,
        head: theme.lists.section_gap,
        round: match theme.radius.shape {
            // The bar keeps the corner it had before the other surfaces grew softer: its shape is `tab_bar_corners`.
            CornerShape::Continuous => {
                let round =
                    RadiusTokens::CIRCULAR.lg * (control.height / px(crate::sizing::DESIGN_TARGET));
                px(crate::slider::elastic::even(round.as_f32()))
            }
            _ => theme.radius.lg,
        },
        row: (pad * 2. + nav.icon_size + control.gap + widest).min(nav.wide_rail_expanded_width),
        lift: if under { caption / 2. } else { px(0.) },
        header: match bar.header {
            Some(_) => dock.header,
            None => px(0.),
        },
        count: bar.items.len(),
    }
}

/// Where `bar` belongs in this window, given where it is.
fn place(
    bar: &TabBar,
    hosted: bool,
    dock: &Dock,
    sizes: &Sizes,
    safe: &Edges<Pixels>,
    window: &Window,
    cx: &App,
) -> Place {
    let view = window.viewport_size();
    let fits = sizes.column(0.).height
        <= view.height - safe.top - safe.bottom - cx.theme().size.nav.app_bar_height;
    let side = match bar.layout {
        TabBarLayout::Bottom => false,
        TabBarLayout::Side | TabBarLayout::Rail | TabBarLayout::WideRail(_) => true,
        TabBarLayout::ByWidth => {
            let band = if dock.place.side { BAND } else { px(0.) };
            hosted && fits && view.width >= SizeClass::Medium.starts() - band
        }
    };
    // Never by the width: the names are the app's choice.
    let names = bar
        .labels
        .unwrap_or(bar.layout == TabBarLayout::WideRail(Expansion::Expanded));
    let shrunk = matches!(dock.turn, Turn::Shrunk(_)) && !side && bar.selected.is_some();
    Place {
        side,
        names: side && names,
        shrunk,
    }
}

/// The bar's state brought to this frame.
fn now(bar: &TabBar, hosted: bool, shape: Shape, window: &mut Window, cx: &mut App) -> Now {
    let reduce = cx.theme().motion.reduce_motion;
    let selected = bar.selected.unwrap_or(0) as f32;
    let offset = bar.shrink.offset();
    let safe = match bar.safe_area {
        true => window.insets().safe_area,
        false => Edges::default(),
    };
    let still = ThumbMotion::stopping;
    let at = cx.background_executor().now();
    let dock = window.use_keyed_state(
        SharedString::from(format!("{}-dock", bar.id)),
        cx,
        |_, _| Dock {
            place: Place {
                side: false,
                names: false,
                shrunk: false,
            },
            turn: Turn::Open(offset),
            side: still(-1., reduce),
            names: still(0., reduce),
            shrink: still(0., reduce),
            fade: still(1., ReduceMotion::Never),
            row: still(selected, reduce),
            items: Vec::new(),
            touch: Touch::None,
            link: ScrollLink {
                last: bar.hide.offset(),
                collapsed: px(0.),
            },
            scrolled: (offset, at),
            header: px(0.),
            badges: Vec::new(),
            surface: None,
        },
    );
    let material = bar.material.unwrap_or(cx.theme().material.tab_bar);
    let mut motion = TabBarMotion::from_theme(&cx.theme().motion);
    // Glass that bends the page bounces a little; a flat pane and a solid settle.
    let springy = match bends(&material) {
        true => material,
        false => Material::Solid(material.fill()),
    };
    motion.shape = glass_transition(springy, |glass| glass.bar, motion.shape, window, cx);
    let handles = roving::focus_handles(
        SharedString::from(format!("{}-items", bar.id)),
        bar.items.len(),
        window,
        cx,
    );
    let keyed = handles.iter().any(|handle| focus_visible(handle, window));
    let sizes = sizes(bar, shape, dock.read(cx), window, cx);
    let to = place(bar, hosted, dock.read(cx), &sizes, &safe, window, cx);
    let rtl = LayoutDirection::global(cx).is_rtl();
    if let Some(build) = &bar.motion {
        motion = build(motion);
    }
    let shape_by = motion.shape.clone();
    let slide = motion.indicator.clone();
    dock.clone().update(cx, |state, cx| {
        let surface = match state.surface {
            Some((made_of, surface)) if made_of == material => surface,
            _ => under_icons(material),
        };
        state.surface = Some((material, surface));
        state.turn = match (&bar.shrink, keyed || to.side) {
            (super::ScrollSource::None, _) | (_, true) => Turn::Open(offset),
            (_, false) => {
                let end = offset + bar.shrink.remaining();
                state.turn.step(offset.min(end), sizes.cell / 3.)
            }
        };
        let (last, since) = std::mem::replace(&mut state.scrolled, (offset, at));
        let passed = (at - since).as_secs_f32().max(1. / 120.);
        let speed = (offset - last).as_f32() / passed;
        let to = Place {
            shrunk: matches!(state.turn, Turn::Shrunk(_)) && !to.side && bar.selected.is_some(),
            ..to
        };
        let on = |on: bool| f32::from(u8::from(on));
        // The first frame stands where it belongs.
        if state.side.target() < 0. {
            state.side = still(on(to.side), reduce);
            state.names = still(on(to.names), reduce);
            state.place = to;
        }
        if state.place != to {
            state.place = to;
            if reduce.resolve(cx.reduce_motion()) {
                state.fade = still(0., ReduceMotion::Never);
            }
        }
        // The bar's end goes as fast as the hand that scrolls.
        let shrunk = on(to.shrunk);
        if state.shrink.target() != shrunk && !reduce.resolve(cx.reduce_motion()) {
            let travel = sizes.item_width.as_f32() * sizes.count as f32;
            let speed = (speed / travel).clamp(-FASTEST, FASTEST);
            state.shrink.fling(shrunk, speed, shape_by.clone(), at);
        }
        let by = |t: &parallax_motion::Transition| Some(t.clone());
        let behavior = match to.side {
            true => ScrollBehavior::Pinned,
            false => ScrollBehavior::EnterAlways,
        };
        let limit = sizes.bar() + sizes.below(&safe);
        state.link = state.link.step(behavior, bar.hide.offset(), limit);
        let fade = Timing::new(FADE, Curves::EASE_OUT).into();
        Now {
            side: state.side.sample(on(to.side), by(&shape_by), window, cx),
            names: state.names.sample(on(to.names), by(&shape_by), window, cx),
            shrink: state.shrink.sample(shrunk, by(&shape_by), window, cx),
            going: [state.shrink.velocity(), state.side.velocity()],
            fade: state.fade.sample(1., Some(fade), window, cx),
            row: state.row.sample(selected, by(&slide), window, cx),
            hidden: state.link.collapsed,
            place: to,
            dock,
            handles,
            sizes,
            surface: IconSurface {
                material: match draws_glass(window) {
                    true => surface.material,
                    false => Material::Solid(material.fill()),
                },
                ..surface
            },
            motion,
            safe,
            rtl,
        }
    })
}

impl TabBar {
    /// Lays the bar over the page of whoever asks, and says what room the page leaves for it at its edges. None: this
    /// look's bar takes its own place.
    pub(crate) fn host(&mut self, window: &mut Window, cx: &mut App) -> Option<Edges<Pixels>> {
        let shape = shape(cx)?;
        let now = now(self, true, shape, window, cx);
        let room = now.room();
        self.hosted = Some(Box::new(now));
        Some(room)
    }
}

pub(super) fn render(
    mut bar: TabBar,
    shape: Shape,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if let Some(page) = bar.over.take() {
        let room = bar.host(window, cx).unwrap_or_default();
        return div()
            .relative()
            .size_full()
            .child(page(room, window, cx))
            .child(bar)
            .into_any_element();
    }
    let hosted = bar.hosted.take();
    let over = hosted.is_some();
    let now = match hosted {
        Some(now) => *now,
        None => now(&bar, false, shape, window, cx),
    };
    let count = bar.items.len();
    let handles = &now.handles;
    let disabled: Vec<bool> = bar.items.iter().map(|item| item.disabled).collect();
    let slots: Vec<Slot> = (0..count)
        .map(|ix| Slot {
            disabled: disabled[ix],
            selected: bar.selected == Some(ix),
            focused: handles[ix].is_focused(window),
        })
        .collect();
    let stop = roving::tab_stop(&slots);
    let looks = looks(&bar, &now, window, cx);
    let arrows = match now.place.side {
        true => Arrows::Vertical,
        false => Arrows::Horizontal,
    };
    let on_key = {
        let (handles, on_select) = (handles.clone(), bar.on_select.clone());
        let (activation, selected) = (bar.activation, bar.selected);
        move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
            let Some(target) = roving::move_focus(event, arrows, &handles, &disabled, window, cx)
            else {
                return;
            };
            if let (Activation::Automatic, true, Some(on_select)) =
                (activation, selected != Some(target), &on_select)
            {
                on_select(target, window, cx);
            }
        }
    };
    let (hidden, side) = (now.hidden, now.place.side);
    let (below, beside) = (now.below(), now.beside());
    // The bar's own size is the room it is placed in; everything else about its style is the shape's.
    let own = StyleRefinement {
        size: std::mem::take(&mut bar.style.size),
        min_size: std::mem::take(&mut bar.style.min_size),
        max_size: std::mem::take(&mut bar.style.max_size),
        ..StyleRefinement::default()
    };
    let root = std::mem::replace(&mut bar.base, div().id("tab-bar"));
    root.accessibility_id(bar.id.clone())
        .role(gpui::Role::TabList)
        .aria_orientation(match side {
            true => accesskit::Orientation::Vertical,
            false => accesskit::Orientation::Horizontal,
        })
        .when_some(bar.accessibility_label.clone(), |this, label| {
            this.aria_label(label)
        })
        .on_key_down(on_key)
        .map(|this| match (over, side) {
            (true, _) => this.absolute().top_0().left_0().size_full(),
            // In a column of its own, as tall or as wide as the room it takes.
            (false, true) => this.relative().flex_none().w(beside).h_full(),
            (false, false) => this
                .relative()
                .flex_none()
                .w_full()
                .h(below - hidden)
                .when(hidden > px(0.), |this| this.overflow_hidden()),
        })
        .refine_style(&own)
        .child(Placed::new(move |area, window, cx| {
            draw(bar, now, stop, looks, area, window, cx)
        }))
        .into_any_element()
}

/// (chosen, pointed at, held) of each item, 0 to 1.
fn looks(bar: &TabBar, now: &Now, window: &mut Window, cx: &mut App) -> Vec<[f32; 3]> {
    let reduce = cx.theme().motion.reduce_motion;
    let (mark, hover) = (
        now.motion.mark.clone(),
        TabBarTransitions::of(&cx.theme().motion).hover,
    );
    let springy = match bends(&now.surface.material) {
        true => now.surface.material,
        false => Material::Solid(now.surface.ink),
    };
    let press = glass_transition(springy, |glass| glass.press, hover.clone(), window, cx);
    now.dock.update(cx, |state, cx| {
        let touch = state.touch;
        state.items.truncate(bar.items.len());
        (0..bar.items.len())
            .map(|ix| {
                let on = |on: bool| f32::from(u8::from(on));
                let chosen = on(bar.selected == Some(ix));
                let held = on(touch == Touch::Pressed(ix));
                let hot = held.max(on(touch == Touch::Hovered(ix)));
                if state.items.len() == ix {
                    state.items.push(ItemMotion {
                        chosen: ThumbMotion::stopping(chosen, reduce),
                        hot: ThumbMotion::stopping(hot, reduce),
                        held: ThumbMotion::stopping(held, reduce),
                    });
                }
                let item = &mut state.items[ix];
                [
                    item.chosen.sample(chosen, Some(mark.clone()), window, cx),
                    item.hot.sample(hot, Some(hover.clone()), window, cx),
                    item.held.sample(held, Some(press.clone()), window, cx),
                ]
            })
            .collect()
    })
}

#[allow(clippy::too_many_arguments, reason = "one frame's parts, used once")]
fn draw(
    mut bar: TabBar,
    now: Now,
    stop: Option<usize>,
    looks: Vec<[f32; 3]>,
    area: Size<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let (sizes, mut surface) = (&now.sizes, now.surface);
    let (side, names, shrink) = (now.side, now.names, now.shrink);
    let corners = theme.size.nav.tab_bar_corners;
    let parts = theme
        .styles
        .tab_bar
        .then(&StyleSheet::instance(TabBarPart::Root, &bar.style))
        .then(&bar.parts);
    // Glass that bends the page at its rim has that rim for its edge; anything else has the theme's.
    let edge = match surface.material {
        Material::Backdrop(glass) if glass.refract > 0. => {
            let soft = |shadow: &&BoxShadow| shadow.blur_radius > px(0.);
            let shadows = theme.shadow.md.iter().filter(soft).cloned().collect();
            StyleRefinement::default().shadow(shadows)
        }
        Material::Backdrop(_) | Material::Solid(_) => {
            theme.raised(&theme.shadow.md, theme.colors.border)
        }
    };

    let tall = area.height - now.safe.top - now.safe.bottom - sizes.inset * 2.;
    let below = sizes.below(&now.safe) - now.hidden;
    // The start side is on the left until it is all mirrored.
    let safe = match now.rtl {
        true => Edges {
            left: now.safe.right,
            right: now.safe.left,
            ..now.safe
        },
        false => now.safe,
    };
    let bottom = Form::bottom(sizes, area, &safe, below);
    let round = Form::shrunk(sizes, &bottom);
    let column = Form::side(
        sizes,
        area,
        &safe,
        tall,
        names,
        theme.size.nav.side_bar_place,
    );
    // How far it travels, a second.
    let ends = round.frame.top_right() - bottom.frame.top_right();
    let moves = column.frame.center() - bottom.frame.center();
    let [shrinks, goes] = now.going;
    let going = point(
        ends.x * shrinks + moves.x * goes,
        ends.y * shrinks + moves.y * goes,
    );
    let form = bottom.toward(&round, shrink).gathered(&column, side);
    let (form, pull) = match bends(&surface.material) {
        true => form.stretched(going, sizes.cell),
        false => (form, Point::default()),
    };
    let form = match now.rtl {
        true => form.mirrored(area.width),
        false => form,
    };
    // The light on its rim leans back against the way it goes.
    if let Material::Backdrop(glass) = &mut surface.material {
        let x = if now.rtl { -pull.x } else { pull.x };
        glass.light_x -= x;
        glass.light_y -= pull.y;
    }
    let (frame, count) = (form.frame, sizes.count);
    // How far each kind of name shows.
    let labelled = names * side;
    let beside = part_of(labelled, 0.4, 1.);
    let under = match bar.labels {
        Some(true) => 1. - part_of(shrink, 0., 0.3).max(part_of(side, 0., 0.3)),
        Some(false) | None => 0.,
    };

    let header = bar.header.take().filter(|_| side > 0.).map(|header| {
        let dock = now.dock.clone();
        div()
            .absolute()
            .top(sizes.inset)
            .left(sizes.inset)
            .right(sizes.inset)
            .flex()
            .justify_center()
            .opacity(side.clamp(0., 1.))
            .child(header)
            .child(measure(move |bounds, _, cx| {
                dock.update(cx, |dock, _| {
                    std::mem::replace(&mut dock.header, bounds.size.height) != bounds.size.height
                })
            }))
            .refine_style(&parts.resolve(TabBarPart::Header, &[]))
    });
    // The chosen row's fill, sliding from row to row.
    let fill = (beside > 0. && bar.selected.is_some()).then(|| {
        let at = now.row.clamp(0., (count.max(1) - 1) as f32);
        let (from, to) = (at.floor() as usize, at.ceil() as usize);
        let rect = mix_bounds(form.cells[from], form.cells[to], at.fract());
        placed(Bounds::new(rect.origin - frame.origin, rect.size))
            .rounded(RadiusTokens::inside(form.corner, sizes.inset))
            .corner_shape(corners)
            .bg(surface.ink.opacity(FILL * beside))
            .refine_style(&parts.resolve(TabBarPart::Indicator, &[crate::State::Selected]))
    });
    let selected = bar.selected;
    let on_select = bar.on_select.take();
    let out = sizes.inset;
    let tips = labelled < 0.5 && bar.labels != Some(true) && !now.place.shrunk;
    let items: Vec<AnyElement> = std::mem::take(&mut bar.items)
        .into_iter()
        .enumerate()
        .map(|(ix, item)| {
            // The others leave quickly, the furthest from the chosen first, and come back in order from it: as the bar
            // shrinks, and as it draws together on its way to the side.
            let far = ix.abs_diff(selected.unwrap_or(0)) as f32 / count.max(1) as f32;
            let seen = match selected == Some(ix) {
                true => 1.,
                false => {
                    let open = f32::min(1. - shrink, (side - 0.5).abs() * 2.);
                    part_of(open, 0.12 + 0.5 * far, 0.45 + 0.5 * far)
                }
            };
            let cell = form.cells[ix];
            let one = Item {
                ix,
                cell: cell.size,
                icon: form.icons[ix] - cell.origin,
                corner: RadiusTokens::inside(form.corner, sizes.inset),
                looks: looks[ix],
                seen,
                under,
                beside,
                labelled,
            };
            let id = SharedString::from(format!("{}-item-{ix}", bar.id));
            let label = item.label.clone();
            let row = one.draw(
                &bar.id,
                item,
                &now,
                &parts,
                (selected == Some(ix), count),
                (&now.handles[ix], stop == Some(ix)),
                on_select.clone(),
                window,
                cx,
            );
            let at = placed(Bounds::new(cell.origin - frame.origin, cell.size));
            match tips {
                false => at.child(row),
                true => at.child(
                    Tooltip::new(SharedString::from(format!("{id}-tip")), label)
                        .placement(match (now.place.side, now.rtl) {
                            (false, _) => Placement::Top,
                            (true, false) => Placement::Right,
                            (true, true) => Placement::Left,
                        })
                        // As thick as the bar, so the name stands clear of the bar and not only of the item.
                        .absolute()
                        .size_full()
                        .map(|tip| match now.place.side {
                            false => tip.top(-out).h(cell.size.height + out * 2.).py(out),
                            true => tip.left(-out).w(cell.size.width + out * 2.).px(out),
                        })
                        .trigger(
                            div()
                                .id(SharedString::from(format!("{id}-box")))
                                .size_full()
                                .child(row),
                        ),
                ),
            }
            .into_any_element()
        })
        .collect();
    // Shrunk, the bar is one button that opens it.
    let opens = now.place.shrunk.then(|| {
        let (dock, offset) = (now.dock.clone(), bar.shrink.offset());

        div()
            .id(SharedString::from(format!("{}-open", bar.id)))
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            // Its icon gives as an open bar's does.
            .on_mouse_down(
                MouseButton::Left,
                touches(&dock, Touch::Pressed(selected.unwrap_or(0))),
            )
            .on_mouse_up(MouseButton::Left, touches(&dock, Touch::None))
            .on_mouse_up_out(MouseButton::Left, touches(&dock, Touch::None))
            .on_click(move |_, _, cx| {
                dock.update(cx, |dock, cx| {
                    dock.turn = Turn::Open(offset);
                    cx.notify();
                })
            })
    });
    let whole = sizes.column(names).height;
    let cut = now.place.side && whole > tall;
    let content = div()
        .id(SharedString::from(format!("{}-content", bar.id)))
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .when(cut, |this| this.overflow_y_scroll())
        .child(
            div()
                .relative()
                .w_full()
                .when(cut, |this| this.h(whole))
                .children(header)
                .children(fill)
                .children(items),
        );
    placed(frame)
        .block_mouse_except_scroll()
        .rounded(form.corner)
        .corner_shape(corners)
        .refine_style(&edge)
        .material(surface.material)
        .text_color(surface.quiet)
        .opacity(now.fade)
        .refine_style(&parts.resolve(TabBarPart::Root, &[]))
        .child(content)
        .children(opens)
        .into_any_element()
}

fn placed(at: Bounds<Pixels>) -> gpui::Div {
    div()
        .absolute()
        .left(at.origin.x)
        .top(at.origin.y)
        .w(at.size.width)
        .h(at.size.height)
}

/// One item in this frame, measured from its cell's corner.
struct Item {
    ix: usize,
    cell: Size<Pixels>,
    /// The middle of its icon.
    icon: Point<Pixels>,
    corner: Pixels,
    looks: [f32; 3],
    /// How much of it shows as the bar shrinks.
    seen: f32,
    under: f32,
    beside: f32,
    labelled: f32,
}

impl Item {
    #[allow(clippy::too_many_arguments, reason = "one frame's parts, used once")]
    fn draw(
        self,
        id: &SharedString,
        item: TabBarItem,
        now: &Now,
        parts: &StyleSheet<TabBarPart>,
        (selected, count): (bool, usize),
        (handle, tab_stop): (&FocusHandle, bool),
        on_select: Option<SelectHandler>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let theme = cx.theme();
        let (colors, nav, sizes, surface) = (theme.colors, theme.size.nav, &now.sizes, now.surface);
        let (caption, name, count_role) = (
            theme.text.caption,
            theme.text.control(ControlSize::Medium),
            theme.text.caption_small,
        );
        let (badge_pad, corners) = (theme.size.overlay_offset, nav.tab_bar_corners);
        let scale = cx.text_scale_factor();
        let [chosen, hot, held] = self.looks;
        let (ix, cell, middle) = (self.ix, self.cell, self.icon);
        let icon = item_icon(item.icon, item.selected_icon, chosen, nav.item_mark, cx);
        let icon = icon.map(|icon| match held != 0. {
            true => Look::Scale {
                scale: f32::lerp(1., GIVE, held),
                alignment: point(0.5, 0.5),
            }
            .wrap(icon),
            false => icon,
        });
        let side = sizes.icon;
        let icon_box = Bounds::new(middle - point(side / 2., side / 2.), size(side, side));
        // The item the keyboard is on: round about its icon, or the whole of its row.
        let keyed = key_visible(handle, window, cx).then(|| {
            let around = size(sizes.cell, sizes.cell).min(&cell);
            let round = Bounds::new(middle - point(around.width / 2., cell.height / 2.), around);
            let whole = Bounds::new(Point::default(), cell);
            placed(mix_bounds(round, whole, self.labelled))
                .debug_selector(|| "tab-bar-key-fill".into())
                .rounded(mix(sizes.cell / 2., self.corner, self.labelled))
                .corner_shape(corners)
                .bg(surface.ink.opacity(FILL))
        });
        let ink = match item.disabled {
            true => surface.quiet.opacity(0.5),
            false => Hsla::lerp(surface.quiet, surface.ink, chosen.max(hot)),
        };
        let dot = item.badge.is_none();
        let tall = nav.badge_size * if dot { 0.5 } else { 1. };
        let badge = item
            .badge
            .or_else(|| item.dot.then(|| gpui::Empty.into_any_element()));
        let state = &now.dock;
        let wide = match dot {
            true => tall,
            false => (state.read(cx).badges.get(ix).copied()).unwrap_or(tall),
        };
        let (dock, rtl) = (state.clone(), now.rtl);
        let badges = badge.map(|badge| {
            // Just off the icon's top end corner, so the whole icon shows, and growing outwards; with names, at the row's end.
            let room = (sizes.bar() - tall) / 2. - badge_pad / 2.;
            let out = (side * if dot { 0.56 } else { 0.66 }).min(room);
            let end = cell.width - sizes.pad();
            let from_start = match rtl {
                true => cell.width - middle.x,
                false => middle.x,
            };
            // In a slim column the digits stop at the bar's edge.
            let corner =
                (from_start + out - tall / 2.).min(cell.width + sizes.inset - wide - px(1.));
            let left = mix(corner, end - wide, self.labelled);
            let top = mix(
                middle.y - out - tall / 2.,
                (cell.height - tall) / 2.,
                self.labelled,
            );
            div()
                .absolute()
                .top(top)
                .map(|this| match rtl {
                    true => this.right(left),
                    false => this.left(left),
                })
                .min_w(tall)
                .h(tall)
                .when(!dot, |this| this.px(tall / 4.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(tall / 2.)
                .bg(colors.danger)
                .text_color(colors.danger_foreground)
                .typeset(count_role, scale)
                .text_size((tall * COUNT).min(count_role.size))
                .child(badge)
                .child(measure(move |bounds, _, cx| {
                    dock.update(cx, |dock, _| {
                        dock.badges.resize(count.max(ix + 1), tall);
                        std::mem::replace(&mut dock.badges[ix], bounds.size.width)
                            != bounds.size.width
                    })
                }))
        });
        let text = item.label.clone();
        // Under the icon, both together in the middle; beside it, up to the badge or the row's end.
        let under = (self.under > 0.).then(|| {
            div()
                .absolute()
                .left_0()
                .w_full()
                .top(middle.y + side / 2. + sizes.lift * 2. - caption.line(scale))
                .text_center()
                .truncate()
                .typeset(caption, scale)
                .opacity(self.under)
                .child(text.clone())
        });
        let beside = (self.beside > 0.).then(|| {
            let start = sizes.pad() + side + sizes.gap;
            let ends = match badges.is_some() {
                true => sizes.pad() + wide + sizes.gap,
                false => sizes.pad(),
            };
            let line = name.line(scale);
            div()
                .absolute()
                .top((cell.height - line) / 2.)
                .map(|this| match rtl {
                    true => this.right(start).text_right(),
                    false => this.left(start),
                })
                .w((cell.width - start - ends).max(px(0.)))
                .overflow_hidden()
                .whitespace_nowrap()
                .when(self.beside >= 1., |this| this.text_ellipsis())
                .typeset(name, scale)
                .opacity(self.beside)
                .child(text.clone())
        });
        let state = now.dock.clone();
        let live = !item.disabled;
        Destination {
            id: format!("{id}-item-{ix}").into(),
            label: item.label,
            description: item.badge_label,
            ix,
            count,
            selected,
            disabled: item.disabled,
            handle: handle.clone(),
            tab_stop,
            on_select,
            corner: self.corner,
            parts,
            part: TabBarPart::Item,
            press: None,
            hover: None,
        }
        .render(window, cx, |row, states| {
            row.size_full()
                .text_color(ink)
                .opacity(self.seen)
                .when(live, |this| touched(this, ix, state))
                .children(keyed)
                .child(
                    placed(icon_box)
                        .flex()
                        .items_center()
                        .justify_center()
                        .children(icon)
                        .refine_style(&parts.resolve(TabBarPart::Icon, states)),
                )
                .children(
                    under
                        .map(|under| under.refine_style(&parts.resolve(TabBarPart::Label, states))),
                )
                .children(
                    beside.map(|beside| {
                        beside.refine_style(&parts.resolve(TabBarPart::Label, states))
                    }),
                )
                .children(
                    badges
                        .map(|badge| badge.refine_style(&parts.resolve(TabBarPart::Badge, states))),
                )
        })
    }
}

/// Tells `dock` what the pointer does.
fn touch_with(dock: &Entity<Dock>, touch: Touch, cx: &mut App) {
    dock.update(cx, |dock, cx| {
        if dock.touch != touch {
            dock.touch = touch;
            cx.notify();
        }
    });
}

/// [`touch_with`] as a handler of any event.
fn touches<E>(dock: &Entity<Dock>, touch: Touch) -> impl Fn(&E, &mut Window, &mut App) + 'static {
    let dock = dock.clone();
    move |_, _, cx| touch_with(&dock, touch, cx)
}

/// `row` telling `dock` what the pointer does to item `ix`.
fn touched(
    row: gpui::Stateful<gpui::Div>,
    ix: usize,
    dock: Entity<Dock>,
) -> gpui::Stateful<gpui::Div> {
    let (over, down, up, out) = (dock.clone(), dock.clone(), dock.clone(), dock);
    row.on_hover(move |hovered, window, cx| match hovered {
        true if !hover_by_touch(window) => touch_with(&over, Touch::Hovered(ix), cx),
        false if over.read(cx).touch == Touch::Hovered(ix) => touch_with(&over, Touch::None, cx),
        true | false => {}
    })
    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
        touch_with(&down, Touch::Pressed(ix), cx)
    })
    .on_mouse_up(MouseButton::Left, move |_, window, cx| {
        let touch = match hover_by_touch(window) {
            true => Touch::None,
            false => Touch::Hovered(ix),
        };
        touch_with(&up, touch, cx)
    })
    .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
        if out.read(cx).touch == Touch::Pressed(ix) {
            touch_with(&out, Touch::None, cx)
        }
    })
}

type Build = Box<dyn FnOnce(Size<Pixels>, &mut Window, &mut App) -> AnyElement>;

/// Fills its parent and builds its child once it knows how large that is, in the same frame: a bar placed by last
/// frame's size would trail a window being resized.
struct Placed(Option<Build>);

impl Placed {
    fn new(
        build: impl FnOnce(Size<Pixels>, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self(Some(Box::new(build)))
    }
}

impl Element for Placed {
    type RequestLayoutState = ();
    type PrepaintState = Option<AnyElement>;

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
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let mut child = self.0.take()?(bounds.size, window, cx);
        // An absolute child is placed in a box as large as this one.
        let mut child = div()
            .relative()
            .w(bounds.size.width)
            .h(bounds.size.height)
            .child(std::mem::replace(
                &mut child,
                gpui::Empty.into_any_element(),
            ))
            .into_any_element();
        child.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
        Some(child)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        child: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(child) = child {
            child.paint(window, cx);
        }
    }
}

/// A [`TabBar`] as an element: the bar itself until it is laid out, so a frame that is given one can tell.
pub struct TabBarElement(Option<TabBar>);

impl TabBarElement {
    pub(super) fn new(bar: TabBar) -> Self {
        Self(Some(bar))
    }

    pub(crate) fn bar(&mut self) -> Option<&mut TabBar> {
        self.0.as_mut()
    }
}

impl Element for TabBarElement {
    type RequestLayoutState = AnyElement;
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
    ) -> (LayoutId, AnyElement) {
        let mut child = match self.0.take() {
            Some(bar) => ViewElement::new(bar).into_any_element(),
            None => gpui::Empty.into_any_element(),
        };
        (child.request_layout(window, cx), child)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        child.paint(window, cx);
    }
}
