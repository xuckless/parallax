//! App styles per part and state of a widget (the styling contract, docs/widgets-styling.md): one table of rows
//! `(part, state or none, refinement)`, resolved over the theme's look in one order: the part's base rows, then each
//! active state's rows in the widget's state order (disabled last). Hover and press come from GPUI's pointer
//! tracking, so they land on top of the rest while the widget takes input.

use gpui::{Refineable as _, SharedString, StatefulInteractiveElement, StyleRefinement, Styled};

use crate::StateStyle;

/// How GPUI shows a pointer state on an element: on the element itself, or while a named ancestor group is hovered
/// or pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pointer {
    Hover,
    Press,
}

/// Style rows for a widget's parts `P` in states `S`; each widget names its own (`TogglePart`, `SliderPart`).
pub struct PartStyles<P, S> {
    rows: Vec<(P, Option<S>, StyleRefinement)>,
}

impl<P, S> Default for PartStyles<P, S> {
    fn default() -> Self {
        Self { rows: Vec::new() }
    }
}

impl<P, S> Clone for PartStyles<P, S>
where
    P: Clone,
    S: Clone,
{
    fn clone(&self) -> Self {
        Self {
            rows: self.rows.clone(),
        }
    }
}

impl<P: Copy + PartialEq, S: Copy + PartialEq> PartStyles<P, S> {
    /// Refines `part` in every state.
    pub fn part(mut self, part: P, build: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.rows
            .push((part, None, build(StateStyle::default()).into_refinement()));
        self
    }

    /// Refines `part` while `state` holds, over its base rows.
    pub fn part_state(
        mut self,
        part: P,
        state: S,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.rows.push((
            part,
            Some(state),
            build(StateStyle::default()).into_refinement(),
        ));
        self
    }

    /// The rows of `part` in `state` (`None`: its base), in the order the app gave them.
    fn rows(&self, part: P, state: Option<S>) -> impl Iterator<Item = &StyleRefinement> {
        self.rows
            .iter()
            .filter(move |(p, s, _)| *p == part && *s == state)
            .map(|(_, _, refinement)| refinement)
    }

    /// `part`'s refinement with the `active` states, given in the widget's state order.
    pub(crate) fn resolve(&self, part: P, active: &[S]) -> StyleRefinement {
        crate::state_style::resolve_style(
            &StyleRefinement::default(),
            self.rows(part, None).chain(
                active
                    .iter()
                    .flat_map(|&state| self.rows(part, Some(state))),
            ),
        )
    }

    /// `element` refined as `part` in the `active` states, and with each `(state, pointer)` row shown by GPUI while
    /// the pointer hovers or presses it (or, with a `group`, that ancestor group).
    pub(crate) fn apply<E: StatefulInteractiveElement + Styled>(
        &self,
        part: P,
        element: E,
        active: &[S],
        pointer: &[(S, Pointer)],
        group: Option<SharedString>,
    ) -> E {
        let mut element = element;
        element.style().refine(&self.resolve(part, active));
        pointer.iter().fold(element, |element, &(state, pointer)| {
            let mut refinement = StyleRefinement::default();
            let mut any = false;
            for row in self.rows(part, Some(state)) {
                refinement.refine(row);
                any = true;
            }
            if !any {
                return element;
            }
            let style = move |mut style: StyleRefinement| {
                style.refine(&refinement);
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
}
