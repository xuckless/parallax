//! One surface that becomes another: a panel that opens out of what opened it (`MenuOpen::FromTrigger`), a toast or a badge
//! that takes a new size with its new words. The surface is painted between the two boxes, its glass, rim, shadow and
//! corners along with it. An opening panel starts beside its trigger and never covers it, and takes its width before its
//! height. Words are never squeezed, moved or cut: each row stands in its place and fades in behind the passing edge
//! ([`by_edge`]). Paint only: the panel has its last layout from the first frame.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ContentMask, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, Pixels, Point, RoundedMask, Size, StyleRefinement, Styled, Window,
    point, px, size,
};

use crate::ActiveTheme as _;
use crate::Placement;
use crate::animate::{layout_only, paint_style};
use crate::part_draw::Anchored;

/// The share of the way in which the surface comes. It leaves the last of a way back out: an empty box would creep there.
const SURFACE: (f32, f32) = (0.1, 0.35);
/// How much of a surface that takes a new size may still be hidden, on its larger side, as its new words come: about the
/// room round them, so the moving edge cuts none. A large one has more of it, a share of what it grows by.
const CLEAR: (Pixels, f32) = (px(16.), 0.15);
/// How a panel takes its width, then its height: the share of the way by which it has it, and how much it leads.
pub(crate) const WIDTH: (f32, f32) = (0.42, 2.);
pub(crate) const HEIGHT: (f32, f32) = (1., 1.3);
/// As `HEIGHT`, for a panel whose content comes in one piece: that has to wait for the whole of it.
const HEIGHT_OF_ONE: (f32, f32) = (0.75, 1.3);
/// How far inside the edge a row is wholly there.
const SOFT: Pixels = px(28.);
/// The end of the way, in which a row comes that the panel's own edge cuts at rest.
const CUT: f32 = 0.85;
/// From one panel to the next: the shares of the way by which the old words have gone, and in which the new ones come.
const GOES_BY: f32 = 0.3;
const COMES: (f32, f32) = (0.1, 0.45);

/// What a surface starts as.
#[derive(Clone, Copy)]
pub(crate) enum From {
    /// What opened it: the trigger's box beside the trigger, with a corner of this radius.
    Trigger(Anchored, Pixels),
    /// The panel that was here, whose words go as the new ones come.
    Panel(Bounds<Pixels>),
    /// Itself at another size, at `Point` (0 to 1) of the new one; new words come in.
    Size(Size<Pixels>, Point<f32>),
    /// As `Size`, its words drawn as they are.
    Box(Size<Pixels>, Point<f32>),
}

/// Where a moving panel's edge is, for its rows ([`by_edge`]): the panel tells it as it paints, before them. Nothing
/// while the panel is at rest.
#[derive(Clone, Default)]
pub(crate) struct Unfolding(Rc<Cell<Option<Edge>>>);

#[derive(Clone, Copy)]
struct Edge {
    /// The panel as drawn, and as it will be.
    shape: Bounds<Pixels>,
    rest: Bounds<Pixels>,
    /// How far it is on its way, 0 to 1.
    at: f32,
}

impl Unfolding {
    /// The panel has landed: its rows are all there.
    pub(crate) fn rest(&self) {
        self.0.set(None);
    }

    /// The panel's box as last drawn, while it moves.
    pub(crate) fn shape(&self) -> Option<Bounds<Pixels>> {
        self.0.get().map(|edge| edge.shape)
    }

    /// How much of `row` shows, whose words stand `pad` inside it: none while the edge is over them, all a moment later.
    fn shows(&self, row: Bounds<Pixels>, pad: Pixels) -> f32 {
        let Some(Edge { shape, rest, at }) = self.0.get() else {
            return 1.;
        };
        let room = |of: Bounds<Pixels>| {
            [
                row.left() + pad - of.left(),
                row.top() + pad - of.top(),
                of.right() - row.right() + pad,
                of.bottom() - row.bottom() + pad,
            ]
        };
        (room(shape).into_iter().zip(room(rest)))
            .map(|(now, rest)| match rest < Pixels::ZERO {
                true => (at - CUT) / (1. - CUT),
                false => now / rest.min(SOFT).max(px(1.)),
            })
            .fold(1., f32::min)
            .max(0.)
    }
}

/// `row` of a panel that unfolds: in its place from the first frame, and seen once the edge has passed its words, which
/// stand `pad` inside it. On the way back it goes just ahead of the edge.
pub(crate) fn by_edge(row: impl IntoElement, edge: &Unfolding, pad: Pixels) -> AnyElement {
    ByEdge {
        row: row.into_any_element(),
        edge: edge.clone(),
        pad,
    }
    .into_any_element()
}

/// `panel` `reveal` of the way from what it was. `rows`: the edge its rows follow; without it an opening panel's
/// content comes in one piece.
pub(crate) fn unfold<E: Styled + IntoElement>(
    mut panel: E,
    reveal: f32,
    from: From,
    rows: Option<&Unfolding>,
) -> Unfold {
    let mut look = panel.style().clone();
    let mut bare = layout_only(&look);
    bare.backdrop = None;
    (bare.opacity, look.opacity) = (None, None);
    *panel.style() = bare;
    Unfold {
        panel: panel.into_any_element(),
        look,
        reveal,
        from,
        rows: rows.cloned(),
        leaving: None,
    }
}

pub(crate) struct Unfold {
    panel: AnyElement,
    look: StyleRefinement,
    reveal: f32,
    from: From,
    rows: Option<Unfolding>,
    /// The words of the panel before ([`From::Panel`]), their edge and their box.
    leaving: Option<(AnyElement, Unfolding, Bounds<Pixels>)>,
}

impl Unfold {
    /// The words of the panel that stood in `rest`, whose rows follow `edge`: they fade where they are.
    pub(crate) fn leaving<E: Styled + IntoElement>(
        mut self,
        mut panel: E,
        edge: Unfolding,
        rest: Bounds<Pixels>,
    ) -> Self {
        if self.reveal < GOES_BY {
            let mut bare = layout_only(panel.style());
            (bare.backdrop, bare.opacity) = (None, None);
            *panel.style() = bare;
            self.leaving = Some((panel.into_any_element(), edge, rest));
        }
        self
    }
}

struct ByEdge {
    row: AnyElement,
    edge: Unfolding,
    pad: Pixels,
}

impl Element for ByEdge {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.row.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.row.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let shows = self.edge.shows(bounds, self.pad);
        window.with_element_opacity(Some(shows), |window| self.row.paint(window, cx));
    }
}

/// The box the panel at `rest` starts as: the trigger's size, moved beside it to the panel's near edge. A point (a
/// context menu's) starts as a box of twice its corner.
fn start(anchored: &Anchored, rest: Bounds<Pixels>, radius: Pixels) -> Bounds<Pixels> {
    let target = anchored.target;
    let least = radius * 2.;
    let width = target.size.width.max(least).min(rest.size.width);
    let height = target.size.height.max(least).min(rest.size.height);
    let within = |at: Pixels, from: Pixels, to: Pixels| at.max(from).min(to.max(from));
    let x = within(target.left(), rest.left(), rest.right() - width);
    let y = within(target.top(), rest.top(), rest.bottom() - height);
    let origin = match anchored.placement {
        Some(Placement::Bottom) => point(x, rest.top()),
        Some(Placement::Top) => point(x, rest.bottom() - height),
        Some(Placement::Right) => point(rest.left(), y),
        Some(Placement::Left) => point(rest.right() - width, y),
        None => point(x, y),
    };
    Bounds::new(origin, size(width, height))
}

/// A box of `was` at `at` of `rest`.
fn placed(was: Size<Pixels>, rest: Bounds<Pixels>, at: Point<f32>) -> Bounds<Pixels> {
    let spare = rest.size - was;
    let origin = rest.origin + point(spare.width * at.x, spare.height * at.y);
    Bounds::new(origin, was)
}

/// `from` to `to`, `t.x` of the way across and `t.y` down.
fn between(from: Bounds<Pixels>, to: Bounds<Pixels>, t: Point<f32>) -> Bounds<Pixels> {
    let mix = |a: Pixels, b: Pixels, t: f32| a + (b - a) * t;
    Bounds::new(
        point(
            mix(from.left(), to.left(), t.x),
            mix(from.top(), to.top(), t.y),
        ),
        size(
            mix(from.size.width, to.size.width, t.x),
            mix(from.size.height, to.size.height, t.y),
        ),
    )
}

/// How much of the way from `a` to `b` `t` has gone.
fn share(t: f32, (a, b): (f32, f32)) -> f32 {
    ((t - a) / (b - a)).clamp(0., 1.)
}

/// How much of a length is there `t` of the way, which has all of it `by` a share of that and `leads` before.
pub(crate) fn ahead(t: f32, (by, leads): (f32, f32)) -> f32 {
    1. - (1. - (t / by).min(1.)).powf(leads)
}

impl Element for Unfold {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.panel.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some((words, _, rest)) = &mut self.leaving {
            words.prepaint_as_root(rest.origin, rest.size.into(), window, cx);
        }
        self.panel.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let t = self.reveal.clamp(0., 1.);
        let mut surface = paint_style(StyleRefinement::default(), &self.look);
        let own = surface.corner_radii.to_pixels(window.rem_size());
        // A panel leads with its width; a surface that takes a new size keeps its proportions on the way.
        let opens = |height| point(ahead(t, WIDTH), ahead(t, height));
        // (the box it starts as, its corner if not its own, how far it has grown, how much of the surface shows)
        let (from, radius, grown, shown) = match (self.from, &self.rows) {
            (From::Trigger(anchored, radius), rows) => (
                start(&anchored, bounds, radius),
                Some(radius),
                opens(rows.as_ref().map_or(HEIGHT_OF_ONE, |_| HEIGHT)),
                share(t, SURFACE),
            ),
            (From::Panel(was), _) => (was, None, opens(HEIGHT), 1.),
            (From::Size(was, at) | From::Box(was, at), _) => {
                (placed(was, bounds, at), None, point(t, t), 1.)
            }
        };
        let shape = between(from, bounds, grown);
        let radii = own
            .map(|to| radius.map_or(*to, |from| from + (*to - from) * grown.y))
            .clamp_radii_for_quad_size(shape.size);
        surface.corner_radii = radii.map(|radius| (*radius).into());
        window.with_element_opacity(Some(shown), |window| {
            surface.paint(shape, window, cx, |_, _| {});
        });
        let edge = Edge {
            shape,
            rest: bounds,
            at: t,
        };
        let words = match (self.from, &self.rows) {
            (From::Box(..), _) => 1.,
            (From::Panel(_), _) => share(t, COMES),
            (From::Trigger(..), Some(_)) => shown,
            (From::Trigger(..), None) => {
                let one = Unfolding(Rc::new(Cell::new(Some(edge))));
                shown * one.shows(bounds, cx.theme().size.popover_padding)
            }
            (From::Size(..), _) => {
                let grows = (bounds.size.width - from.size.width)
                    .max(bounds.size.height - from.size.height);
                (1. - grows * (1. - t) / CLEAR.0.max(grows * CLEAR.1)).clamp(0., t)
            }
        };
        if let Some(rows) = &self.rows {
            rows.0.set(Some(edge));
        }
        // Painted from the first frame, seen or not: what is painted takes keys and presses.
        let mask = ContentMask {
            bounds: shape,
            rounded: RoundedMask {
                bounds: shape,
                radii,
            },
        };
        window.with_content_mask(Some(mask), |window| {
            if let Some((words, edge, rest)) = &mut self.leaving {
                edge.0.set(Some(Edge {
                    shape,
                    rest: *rest,
                    at: 1.,
                }));
                window
                    .with_element_opacity(Some(1. - t / GOES_BY), |window| words.paint(window, cx));
            }
            window.with_element_opacity(Some(words), |window| self.panel.paint(window, cx));
        });
    }
}
