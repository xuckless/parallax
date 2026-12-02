//! Putting a part's styles on an element: the states known while rendering through [`PartStyles::resolve`], and the
//! pointer states GPUI tracks while painting (hover, press) as GPUI's own hover and active styles, on the element or
//! on a named ancestor group (docs/widgets-styling.md).

use gpui::{SharedString, StatefulInteractiveElement, Styled};

use crate::{PartStyles, State};

/// How GPUI shows a pointer state: while the pointer hovers, or presses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pointer {
    Hover,
    Press,
}

/// `element` refined as `part` in the `active` states, and with each `(state, pointer)` style shown by GPUI while the
/// pointer hovers or presses it (or, with a `group`, that ancestor group).
pub(crate) fn apply_part<P: Copy + Eq, E: StatefulInteractiveElement + Styled>(
    parts: &PartStyles<P>,
    part: P,
    element: E,
    active: &[State],
    pointer: &[(State, Pointer)],
    group: Option<SharedString>,
) -> E {
    let mut element = element;
    gpui::Refineable::refine(element.style(), &parts.resolve(part, active));
    pointer.iter().fold(element, |element, &(state, pointer)| {
        let refinement = parts.state_style(part, state);
        let style = move |mut style: gpui::StyleRefinement| {
            gpui::Refineable::refine(&mut style, &refinement);
            style
        };
        match (pointer, group.clone()) {
            (Pointer::Hover, None) => element.hover(style),
            (Pointer::Hover, Some(group)) => element.group_hover(group, style),
            (Pointer::Press, None) => element.active(style),
            (Pointer::Press, Some(group)) => element.group_active(group, style),
        }
    })
}
