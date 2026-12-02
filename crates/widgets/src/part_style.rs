//! Putting a part's styles on an element: the states known while rendering through [`PartStyles::resolve`], and the
//! states GPUI tracks while painting (hover, press, keyboard focus) as GPUI's own hover, active and focus-visible
//! styles, on the element or on a named ancestor group (docs/widgets-styling.md).

use gpui::{Hsla, SharedString, StatefulInteractiveElement, StyleRefinement, Styled};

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

/// A control's usual paint-time rows: the theme's `ring` colour on keyboard focus, and `pressed` (the theme's press
/// look) while it takes input, or no press row for `None`.
pub(crate) fn ring_and_press(ring: Hsla, pressed: Option<StyleRefinement>) -> Vec<PointerStyle> {
    let ring = (
        State::FocusVisible,
        Pointer::FocusVisible,
        StyleRefinement::default().border_color(ring),
    );
    std::iter::once(ring)
        .chain(pressed.map(|pressed| (State::Pressed, Pointer::Press, pressed)))
        .collect()
}

/// `element` refined as `part` in the `active` states, then [`apply_pointer`]. Call it last on the element: it refines
/// the style built so far.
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
    apply_pointer(parts, part, element, pointer, group)
}

/// `element` with each pointer row's style (its theme look, then the app's style for `part` in its state) shown by
/// GPUI while the pointer hovers or presses it (or, with a `group`, that ancestor group), or while it has keyboard
/// focus. Alone, for an element that shows one paint-time state of a part drawn by another element (a row's focus
/// ring on its outer box).
pub(crate) fn apply_pointer<P: Copy + Eq, E: StatefulInteractiveElement + Styled>(
    parts: &PartStyles<P>,
    part: P,
    element: E,
    pointer: &[PointerStyle],
    group: Option<SharedString>,
) -> E {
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
