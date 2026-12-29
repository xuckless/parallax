//! A toast as wide as its words: the surface is laid out once for the width it would take by itself and once at the
//! width the stack gives it. Taffy answers only the second for a box whose width is set, and the first is what the stack
//! needs to set it.

use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, Style, Window, relative, size,
};

/// What a toast measured on its last frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Measured {
    /// Where it was drawn, border included.
    pub(super) bounds: Bounds<Pixels>,
    /// The width of its words, icon and buttons on one line each.
    pub(super) natural: Pixels,
}

/// `surface` across the width of its (positioned) parent, as tall as it needs there; what it measured goes to `into`.
pub(super) struct Hug {
    surface: AnyElement,
    into: Rc<Cell<Measured>>,
}

pub(super) fn hug(surface: impl IntoElement, into: Rc<Cell<Measured>>) -> Hug {
    Hug {
        surface: surface.into_any_element(),
        into,
    }
}

impl Element for Hug {
    type RequestLayoutState = ();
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
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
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
    ) {
        let mut lay = |width| {
            let room = size(width, AvailableSpace::MinContent);
            self.surface.layout_as_root(room, window, cx)
        };
        // A whole px more than a fraction of one: the last word must not wrap.
        let natural = lay(AvailableSpace::MaxContent).width.ceil();
        let placed = lay(AvailableSpace::Definite(bounds.size.width));
        self.surface.prepaint_at(bounds.origin, window, cx);
        let measured = Measured {
            bounds: Bounds::new(bounds.origin, placed),
            natural,
        };
        let was = self.into.replace(measured);
        // The stack places a toast by last frame's size: a new one asks for the frame that does.
        if (was.bounds.size, was.natural) != (placed, natural) {
            window.request_animation_frame();
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.surface.paint(window, cx);
    }
}
