//! One surface that becomes another: a panel that opens out of what opened it (`MenuOpen::FromTrigger`), a toast or a badge
//! that takes a new size with its new words. The surface is painted between the two boxes, its glass, rim, shadow and
//! corners along with it. An opening panel starts beside its trigger and never covers it; words are never squeezed or cut,
//! they come once there is a surface under them. Paint only: the panel has its last layout from the first frame.

use gpui::{
    AnyElement, App, Bounds, ContentMask, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, Pixels, Point, RoundedMask, Size, StyleRefinement, Styled, Window,
    point, px, size,
};

use crate::Placement;
use crate::animate::{layout_only, paint_style};
use crate::part_draw::Anchored;

/// The share of the way by which the surface is there.
const SURFACE_BY: f32 = 0.25;
/// How much of the panel may still be hidden, on its larger side, as its words come: about the room round them, so the
/// moving edge cuts none. A large panel has more of it, a share of what it grows by.
const CLEAR: (Pixels, f32) = (px(16.), 0.15);

/// What a surface starts as.
#[derive(Clone, Copy)]
pub(crate) enum From {
    /// What opened it: the trigger's box beside the trigger, with a corner of this radius.
    Trigger(Anchored, Pixels),
    /// Itself at another size, at `Point` (0 to 1) of the new one; new words come in.
    Size(Size<Pixels>, Point<f32>),
    /// As `Size`, its words drawn as they are.
    Box(Size<Pixels>, Point<f32>),
}

/// `panel` `reveal` of the way from what it was.
pub(crate) fn unfold<E: Styled + IntoElement>(mut panel: E, reveal: f32, from: From) -> AnyElement {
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
    }
    .into_any_element()
}

struct Unfold {
    panel: AnyElement,
    look: StyleRefinement,
    reveal: f32,
    from: From,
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

/// `from` to `to`, `t` of the way.
fn between(from: Bounds<Pixels>, to: Bounds<Pixels>, t: f32) -> Bounds<Pixels> {
    let mix = |a: Pixels, b: Pixels| a + (b - a) * t;
    Bounds::new(
        point(mix(from.left(), to.left()), mix(from.top(), to.top())),
        size(
            mix(from.size.width, to.size.width),
            mix(from.size.height, to.size.height),
        ),
    )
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
        // (the box it starts as, its corner if not its own, whether the surface itself comes in, and its words)
        let (from, radius, comes, speaks) = match self.from {
            From::Trigger(anchored, radius) => {
                (start(&anchored, bounds, radius), Some(radius), true, true)
            }
            From::Size(was, at) => (placed(was, bounds, at), None, false, true),
            From::Box(was, at) => (placed(was, bounds, at), None, false, false),
        };
        let shape = between(from, bounds, t);
        let radii = own
            .map(|to| radius.map_or(*to, |from| from + (*to - from) * t))
            .clamp_radii_for_quad_size(shape.size);
        surface.corner_radii = radii.map(|radius| (*radius).into());
        let shown = if comes { (t / SURFACE_BY).min(1.) } else { 1. };
        window.with_element_opacity(Some(shown), |window| {
            surface.paint(shape, window, cx, |_, _| {});
        });
        let grows =
            (bounds.size.width - from.size.width).max(bounds.size.height - from.size.height);
        let words = match speaks {
            true => (1. - grows * (1. - t) / CLEAR.0.max(grows * CLEAR.1)).clamp(0., t),
            false => 1.,
        };
        // Painted from the first frame, seen or not: what is painted takes keys and presses.
        let mask = ContentMask {
            bounds: shape,
            rounded: RoundedMask {
                bounds: shape,
                radii,
            },
        };
        window.with_content_mask(Some(mask), |window| {
            window.with_element_opacity(Some(words), |window| self.panel.paint(window, cx));
        });
    }
}
