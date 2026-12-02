//! Putting a part's styles on an element: the states known while rendering through [`PartStyles::resolve`], and the
//! states GPUI tracks while painting (hover, press, keyboard focus) as GPUI's own hover, active and focus-visible
//! styles, on the element or on a named ancestor group (docs/widgets-styling.md).

use gpui::{SharedString, StatefulInteractiveElement, StyleRefinement, Styled};

use crate::{PartStyles, State};

/// How GPUI shows a paint-time state: while the pointer hovers, while it presses, or while the element has keyboard
/// focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pointer {
    Hover,
    Press,
    /// Keyboard focus on the element itself: GPUI has no group form, so a `group` never applies to it.
    FocusVisible,
}

/// One paint-time style: the widget's theme look for `state` (`StyleRefinement::default()` for none), with the app's
/// `state` style refined over it, shown by GPUI as `pointer` says.
pub(crate) type PointerStyle = (State, Pointer, StyleRefinement);

/// `state` shown as `pointer` with no theme look of its own: only the app's style.
pub(crate) fn bare(state: State, pointer: Pointer) -> PointerStyle {
    (state, pointer, StyleRefinement::default())
}

/// `element` refined as `part` in the `active` states, and with each pointer row's style (its theme look, then the
/// app's style for its state) shown by GPUI while the pointer hovers or presses it (or, with a `group`, that ancestor
/// group), or while it has keyboard focus. Call it last on the element: it refines the style built so far.
pub(crate) fn apply_part<P: Copy + Eq, E: StatefulInteractiveElement + Styled>(
    parts: &PartStyles<P>,
    part: P,
    element: E,
    active: &[State],
    pointer: &[PointerStyle],
    group: Option<SharedString>,
) -> E {
    let mut element = element;
    gpui::Refineable::refine(element.style(), &parts.resolve(part, active));
    pointer
        .iter()
        .fold(element, |element, (state, pointer, theme)| {
            let mut refinement = theme.clone();
            gpui::Refineable::refine(&mut refinement, &parts.state_style(part, *state));
            let style = move |mut style: StyleRefinement| {
                gpui::Refineable::refine(&mut style, &refinement);
                style
            };
            match (pointer, group.clone()) {
                (Pointer::Hover, None) => element.hover(style),
                (Pointer::Hover, Some(group)) => element.group_hover(group, style),
                (Pointer::Press, None) => element.active(style),
                (Pointer::Press, Some(group)) => element.group_active(group, style),
                (Pointer::FocusVisible, None | Some(_)) => element.focus_visible(style),
            }
        })
}
