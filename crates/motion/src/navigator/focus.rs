// Ported from flutter/flutter packages/flutter/lib/src/widgets/focus_manager.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7): `FocusScopeNode`'s remembered child (`_focusedChildren`,
// `focusedChild`) and `setFirstFocus` → `_doRequestFocus(findFirstFocus: true)`; and the web engine's route default
// focus (engine/src/flutter/lib/web_ui/lib/src/engine/semantics/route.dart `_setDefaultFocus`: a new route's first
// focusable node takes focus). Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! A focus scope for a page: one per navigator route and per `TabStacks` tab (Flutter's route `FocusScope`).

use std::{cell::Cell, rc::Rc};

use gpui::{AnyElement, App, FocusHandle, IntoElement, Styled, WeakFocusHandle, Window, canvas};

/// Whether a page switch inside `container` (a navigator, tab stacks) may move focus: focus is in it or nowhere.
/// Flutter's `setFirstFocus` moves focus only while the enclosing scope has it; Parallax has no scope tree, so the
/// container stands in for it, and a switch never takes focus from a tab bar or a sidebar beside it.
pub fn may_move_focus(container: &FocusHandle, window: &Window, cx: &App) -> bool {
    window.focused(cx).is_none() || container.contains_focused(window, cx)
}

/// Where an entered scope's focus goes next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entering {
    /// Focus is where entering put it.
    Settled,
    /// The scope itself has focus and its page has not been painted yet: once it is, its first focusable takes focus.
    FirstFocusable,
}

/// A page's focus scope: its own handle, tracked on the page's root element, and the element in it that last had
/// focus. Entering it focuses that element again, or else the page's first focusable once the page is painted (the
/// page itself when it has none). Landing on an element, not on the page, keeps assistive technology's focus on a
/// node: on the web, keys reach GPUI through the focused semantics element.
pub struct FocusScope {
    handle: FocusHandle,
    /// `_focusedChildren.last`: weak, so an element that went away is skipped as Flutter skips a child that can no
    /// longer take focus.
    last: Option<WeakFocusHandle>,
    /// Shared with the paint step [`Self::first_focusable`] adds, which settles it.
    entering: Rc<Cell<Entering>>,
}

impl FocusScope {
    /// A scope with its own focus handle and no element remembered yet.
    pub fn new(cx: &mut App) -> Self {
        Self {
            handle: cx.focus_handle(),
            last: None,
            entering: Rc::new(Cell::new(Entering::Settled)),
        }
    }

    /// The handle the page's root element tracks.
    pub fn handle(&self) -> &FocusHandle {
        &self.handle
    }

    /// Remembers the focused element when it is in this scope; focus elsewhere keeps what the scope remembered.
    pub fn leave(&mut self, window: &Window, cx: &App) {
        if self.handle.contains_focused(window, cx) {
            self.last = window.focused(cx).map(|focused| focused.downgrade());
        }
    }

    /// `setFirstFocus`: focuses the remembered element if it still exists, else the scope itself, then (through
    /// [`Self::first_focusable`]) its first focusable.
    pub fn enter(&self, window: &mut Window, cx: &mut App) {
        match self.last.as_ref().and_then(WeakFocusHandle::upgrade) {
            Some(last) => {
                self.entering.set(Entering::Settled);
                window.focus(&last, cx);
            }
            None => {
                self.entering.set(Entering::FirstFocusable);
                window.focus(&self.handle, cx);
            }
        }
    }

    /// The last child of the page's root element while the scope waits to focus its first focusable: painted with
    /// the page (never while the page is hidden), it moves focus right after that draw, from the page to the next Tab
    /// stop, and back to the page when that stop is outside it.
    pub fn first_focusable(&self) -> Option<AnyElement> {
        if self.entering.get() == Entering::Settled {
            return None;
        }
        let (entering, handle) = (self.entering.clone(), self.handle.clone());
        let element = canvas(
            |_, _, _| (),
            move |_, (), window, cx| {
                entering.set(Entering::Settled);
                // Deferred past this draw, whose Tab stops `focus_next` reads.
                window.defer(cx, move |window, cx| {
                    if !handle.is_focused(window) {
                        return;
                    }
                    window.focus_next(cx);
                    if !handle.contains_focused(window, cx) {
                        window.focus(&handle, cx);
                    }
                });
            },
        )
        .absolute()
        .size_0()
        .into_any_element();
        Some(element)
    }
}
