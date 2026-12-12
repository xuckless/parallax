//! Scroll groups: the inlays of one scrolled container move as one OS container, so a scroll step is one op whatever
//! it holds, and no view is laid out again.
//!
//! The app only wraps its scroller ([`InlayScrollGroup`]). The offset is read off the inlays themselves: each remembers
//! where it stood last frame, and the first that does says how far the content moved. So it works with any scroller,
//! and an inlay whose place in the content changed (a row inserted above) simply gets a new place.

use std::cell::Cell;
use std::rc::Rc;

use parallax::gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, NativeViewScrollGroup, Pixels, Point, Window,
};

use crate::engine::Engine;

/// Wraps a scrolling list or page whose rows hold inlays.
///
/// ```ignore
/// InlayScrollGroup::new("feed", uniform_list("rows", 1000, …).size_full())
/// ```
pub struct InlayScrollGroup {
    id: ElementId,
    child: AnyElement,
    /// Set by prepaint.
    group: Option<Rc<Group>>,
}

impl InlayScrollGroup {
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
    id: u32,
    viewport: Cell<Bounds<Pixels>>,
    offset: Cell<Offset>,
    /// Counts the group's layouts, so a [`Stand`] is only compared with the one right after it.
    frame: Cell<u64>,
}

/// Where the content's origin is, from the viewport's.
#[derive(Clone, Copy)]
enum Offset {
    /// As last frame left it: no inlay has said otherwise yet.
    Carried(Point<Pixels>),
    /// Read off this frame's first inlay that was there last frame.
    Read(Point<Pixels>),
}

/// Where an inlay stood in a group's viewport in one frame.
#[derive(Clone, Copy)]
pub(crate) struct Stand {
    group: u32,
    frame: u64,
    at: Point<Pixels>,
}

impl Group {
    /// An inlay is laid out at `origin`, and stood at `before`. The first one with a `before` says how far the content
    /// moved; a row just scrolled in has none, and may well be laid out first, so the offset is final only once the
    /// whole group is laid out ([`Self::placed`]).
    pub fn stand(&self, before: Option<Stand>, origin: Point<Pixels>) -> Stand {
        let now = Stand {
            group: self.id,
            frame: self.frame.get(),
            at: origin - self.viewport.get().origin,
        };
        let before =
            before.filter(|before| (before.group, before.frame + 1) == (now.group, now.frame));
        if let (Offset::Carried(offset), Some(before)) = (self.offset.get(), before) {
            self.offset.set(Offset::Read(offset + (now.at - before.at)));
        }
        now
    }

    fn begin(&self, viewport: Bounds<Pixels>) {
        self.viewport.set(viewport);
        self.frame.set(self.frame.get() + 1);
        self.offset.set(Offset::Carried(self.offset()));
    }

    fn offset(&self) -> Point<Pixels> {
        let (Offset::Carried(offset) | Offset::Read(offset)) = self.offset.get();
        offset
    }

    /// What the group's views are painted with, once all of it is laid out.
    fn placed(&self) -> NativeViewScrollGroup {
        NativeViewScrollGroup {
            id: self.id.into(),
            viewport: self.viewport.get(),
            offset: self.offset(),
        }
    }
}

impl Element for InlayScrollGroup {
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
                    offset: Cell::new(Offset::Carried(Point::default())),
                    frame: Cell::new(0),
                })
            });
            (group.clone(), group)
        });
        group.begin(bounds);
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
        let placed = self.group.as_ref().map(|group| group.placed());
        window.with_native_view_scroll_group(placed, |window| self.child.paint(window, cx));
    }
}
