//! The element that paints a page through its transition: layout-transparent (the page lays out as if unwrapped),
//! it paints the frame's backdrop, then the page scaled, moved and faded (patches 0097 and 0098), with Cupertino's
//! edge shadow beside it.

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId,
    PaintTransform, Pixels, Window, fill, linear_color_stop, linear_gradient, point, size,
};

use super::{PageFrame, PageTransition, TextDirection, frame};
use crate::navigator::RouteContext;

/// `_CupertinoEdgeShadowPainter`: the shadow spans 5% of the page.
const EDGE_SHADOW_WIDTH: f32 = 0.05;

/// A page wrapped in a built-in [`PageTransition`] (made by [`PageTransition::build`]).
pub struct PageTransitionElement {
    transition: PageTransition,
    route: RouteContext,
    page: AnyElement,
}

impl PageTransitionElement {
    /// `page`, painted through `transition` as `route`'s animations stand.
    pub fn new(transition: PageTransition, route: RouteContext, page: AnyElement) -> Self {
        Self {
            transition,
            route,
            page,
        }
    }
}

/// The paint transform of `frame` for a page laid out at `bounds`: its centre-origin transform, moved to the centre.
fn paint_transform(frame: &PageFrame, bounds: Bounds<Pixels>) -> PaintTransform {
    PaintTransform::translate(-bounds.center())
        .then(frame.transform)
        .then(PaintTransform::translate(bounds.center()))
}

impl Element for PageTransitionElement {
    type RequestLayoutState = ();
    type PrepaintState = PageFrame;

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
        (self.page.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> PageFrame {
        let frame = frame(self.transition, &self.route, bounds.size);
        window.with_paint_transform(paint_transform(&frame, bounds), |window| {
            window
                .with_element_opacity(Some(frame.opacity), |window| self.page.prepaint(window, cx))
        });
        frame
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        frame: &mut PageFrame,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(backdrop) = frame.backdrop {
            window.paint_quad(fill(bounds, backdrop));
        }
        window.with_paint_transform(paint_transform(frame, bounds), |window| {
            window.with_element_opacity(Some(frame.opacity), |window| {
                if let Some(shadow) = frame.edge_shadow {
                    // The gradient's first colour sits on the start edge and fades out away from the page.
                    let width = bounds.size.width * EDGE_SHADOW_WIDTH;
                    let (x, angle) = match self.route.text_direction {
                        TextDirection::Ltr => (bounds.left() - width, 90.),
                        TextDirection::Rtl => (bounds.right(), 270.),
                    };
                    let shadow_bounds =
                        Bounds::new(point(x, bounds.top()), size(width, bounds.size.height));
                    let gradient = linear_gradient(
                        angle,
                        linear_color_stop(shadow.opacity(0.), 0.),
                        linear_color_stop(shadow, 1.),
                    );
                    window.paint_quad(fill(shadow_bounds, gradient));
                }
                self.page.paint(window, cx);
            })
        });
    }
}
