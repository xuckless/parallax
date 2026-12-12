//! Scroll groups: the inlays of one scrolled container move as one OS container, so a scroll step is one op whatever
//! it holds, and no view is laid out again.
//!
//! The app only wraps its scroller ([`InlayGroup`]). The offset is read off the inlays themselves: each keeps its place
//! in the content, and the first one of a frame that already has one says how far the content moved. So it works with
//! any scroller, and an inlay whose place in the content changed (a row inserted above) simply gets a new place.

use std::cell::Cell;
use std::rc::Rc;

use parallax::gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, NativeViewGroup, Pixels, Point, Window,
};

use crate::engine::Engine;

/// Wraps a scrolling list or page whose rows hold inlays.
///
/// ```ignore
/// InlayGroup::new("feed", uniform_list("rows", 1000, …).size_full())
/// ```
pub struct InlayGroup {
    id: ElementId,
    child: AnyElement,
    /// Set by prepaint.
    group: Option<Rc<Group>>,
}

impl InlayGroup {
    pub fn new(id: impl Into<ElementId>, child: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            child: child.into_any_element(),
            group: None,
        }
    }
}

/// A group's state between frames.
pub(crate) struct Group {
    /// Stable for the container's life, and unique in the app.
    pub id: u32,
    pub viewport: Cell<Bounds<Pixels>>,
    offset: Cell<Offset>,
}

/// Where the content's origin is, from the viewport's.
#[derive(Clone, Copy)]
enum Offset {
    /// As last frame left it: no inlay has said otherwise yet.
    Carried(Point<Pixels>),
    /// Read off this frame's first inlay.
    Read(Point<Pixels>),
}

/// An inlay's place in a group's content.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    group: u32,
    at: Point<Pixels>,
}

impl Group {
    /// An inlay laid out at `origin` that was at `before` in the content: its place now.
    pub fn place(&self, before: Option<Place>, origin: Point<Pixels>) -> Place {
        let from_viewport = origin - self.viewport.get().origin;
        let offset = match (self.offset.get(), before) {
            (Offset::Carried(_), Some(before)) if before.group == self.id => {
                let offset = from_viewport - before.at;
                self.offset.set(Offset::Read(offset));
                offset
            }
            (Offset::Carried(offset) | Offset::Read(offset), _) => offset,
        };
        Place {
            group: self.id,
            at: from_viewport - offset,
        }
    }
}

impl Element for InlayGroup {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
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
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let engine = Engine::of(cx);
        let Some(id) = id else {
            self.child.prepaint(window, cx);
            return;
        };
        let group = window.with_element_state(id, |group: Option<Rc<Group>>, _| {
            let group = group.unwrap_or_else(|| {
                Rc::new(Group {
                    id: engine.next_id(),
                    viewport: Cell::new(bounds),
                    offset: Cell::new(Offset::Read(Point::default())),
                })
            });
            (group.clone(), group)
        });
        group.viewport.set(bounds);
        let (Offset::Carried(offset) | Offset::Read(offset)) = group.offset.get();
        group.offset.set(Offset::Carried(offset));
        // Inner groups win over outer ones: the stack's top is what an inlay moves with.
        engine.groups.borrow_mut().push(group.clone());
        self.child.prepaint(window, cx);
        engine.groups.borrow_mut().pop();
        self.group = Some(group);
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
        // Only now is the offset final: every inlay inside has been laid out.
        let placed = self.group.as_ref().map(|group| {
            let (Offset::Carried(offset) | Offset::Read(offset)) = group.offset.get();
            NativeViewGroup {
                id: group.id.into(),
                viewport: group.viewport.get(),
                offset,
            }
        });
        window.with_native_view_group(placed, |window| self.child.paint(window, cx));
    }
}
