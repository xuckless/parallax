// Ported from longbridge/gpui-kit crates/base/src/state_style.rs @ 57db94a. Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Added: the part × state table (`State`, `PartStyles`) and the motion override (`Customize`) every widget shares,
// generalising gpui-base's per-widget semantic style structs. See docs/widgets-styling.md.

//! App overrides for a widget's look: a style per part and per (part, state), layered in one fixed order, and the
//! `Customize` builder type widgets take their `<Widget>Motion` overrides with. See docs/widgets-styling.md.

use gpui::{Refineable as _, StyleRefinement, Styled, prelude::FluentBuilder};

/// An app's change to a widget value built from the theme (its `<Widget>Motion`): `.motion(|m| m.open(spring))`.
pub type Customize<T> = Box<dyn FnOnce(T) -> T>;

/// A state a part style can key on. One list for every widget; each widget documents which it sets.
///
/// Declaration order is the layering order: a later state wins over an earlier one where both set a field, and
/// `Disabled` is last. Add a state where it belongs in that order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum State {
    /// The pointer is over it (never set by a touch).
    Hovered,
    /// A pointer or finger is pressing it.
    Pressed,
    /// It has focus, from any input (a text field's caret shows).
    Focused,
    /// It has keyboard focus, shown with a ring.
    FocusVisible,
    /// Chosen or toggled on (a toggle button, the active row).
    Selected,
    /// A check box, switch or radio is on.
    Checked,
    /// A check box is indeterminate (mixed).
    Mixed,
    /// The popup it controls is open, or it is the open popup.
    Open,
    /// Its value fails validation.
    Invalid,
    /// Waiting on work it started (a loading button): inert but focusable.
    Busy,
    /// It shows its value but takes no edits (a read-only text field).
    ReadOnly,
    /// Content scrolls under it (an app bar over a scrolled list: Material 3's scrolled-under tint).
    ScrolledUnder,
    /// It ignores input.
    Disabled,
}

/// An app's styles for a widget's parts: one per part, and one per (part, state). `P` is the widget's
/// `<Widget>Part` enum. Built with `.part(…)` and `.part_state(…)` on the widget, read when it renders.
pub struct PartStyles<P> {
    // (part, state or none for the part's base style, style); a few rows, so a list beats a map.
    rows: Vec<(P, Option<State>, StyleRefinement)>,
}

impl<P> Default for PartStyles<P> {
    fn default() -> Self {
        Self { rows: Vec::new() }
    }
}

impl<P: Copy + Eq> PartStyles<P> {
    /// Refines `part` in every state.
    pub fn part(self, part: P, build: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.push(part, None, build)
    }

    /// Refines `part` while the widget is in `state`.
    pub fn part_state(
        self,
        part: P,
        state: State,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.push(part, Some(state), build)
    }

    fn push(
        mut self,
        part: P,
        state: Option<State>,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.rows
            .push((part, state, build(StateStyle::default()).into_refinement()));
        self
    }

    /// `part`'s style with the states in `active` (in any order): its base style, then each active state's in
    /// [`State`] order, `Disabled` last. Rows for one key apply in the order the app gave them.
    pub fn resolve(&self, part: P, active: &[State]) -> StyleRefinement {
        let mut active = active.to_vec();
        active.sort();
        let keyed = |state: Option<State>| {
            self.rows
                .iter()
                .filter(move |(p, s, _)| *p == part && *s == state)
                .map(|(_, _, style)| style)
        };
        resolve_style(
            &StyleRefinement::default(),
            keyed(None).chain(active.into_iter().flat_map(|state| keyed(Some(state)))),
        )
    }

    /// `part`'s style for one `state` alone, for a state GPUI applies itself while painting (`.group_active`,
    /// `.focus_visible`, `.hover`).
    pub fn state_style(&self, part: P, state: State) -> StyleRefinement {
        resolve_style(
            &StyleRefinement::default(),
            self.rows
                .iter()
                .filter(|(p, s, _)| *p == part && *s == Some(state))
                .map(|(_, _, style)| style),
        )
    }
}

/// A semantic-state style builder.
///
/// Visual modifiers come from GPUI's [`Styled`] trait. Unlike a bare
/// [`StyleRefinement`], this wrapper also supports [`FluentBuilder`] helpers
/// such as `when`, `when_some`, and `when_none`.
#[derive(Default)]
pub struct StateStyle {
    refinement: StyleRefinement,
}

impl StateStyle {
    pub(crate) fn into_refinement(self) -> StyleRefinement {
        self.refinement
    }
}

impl Styled for StateStyle {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.refinement
    }
}

impl FluentBuilder for StateStyle {}

/// Resolves the final style of a control from its instance style and the
/// semantic-state styles that are currently active.
///
/// The layering order is fixed for every control:
///
/// 1. the instance style supplied through GPUI's [`Styled`] builder chain,
/// 2. value states such as `checked`, `pressed`, `selected`, or `focused`,
/// 3. `disabled`, which is always resolved last.
///
/// Callers pass their active states in the order above; inactive states
/// are simply omitted from the iterator.
pub(crate) fn resolve_style<'a>(
    instance: &StyleRefinement,
    active_states: impl IntoIterator<Item = &'a StyleRefinement>,
) -> StyleRefinement {
    let mut style = StyleRefinement::default();
    style.refine(instance);
    for state in active_states {
        style.refine(state);
    }
    style
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(build: impl FnOnce(StateStyle) -> StateStyle) -> StyleRefinement {
        build(StateStyle::default()).into_refinement()
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Part {
        Surface,
        Label,
    }

    /// The part × state table: a part's base style, then its active states in `State` order (disabled last),
    /// whatever order the widget lists them in; another part's rows never apply.
    #[test]
    fn part_styles_layer_base_then_states_in_order() {
        let styles = PartStyles::default()
            .part_state(Part::Surface, State::Disabled, |s| s.opacity(0.5))
            .part(Part::Surface, |s| s.opacity(0.9).border_1())
            .part_state(Part::Surface, State::Hovered, |s| s.opacity(0.8))
            .part_state(Part::Surface, State::Pressed, |s| s.opacity(0.7))
            .part(Part::Label, |s| s.opacity(0.1));
        // (name, active states, expected opacity)
        let rows: [(&str, &[State], f32); 5] = [
            ("base style alone", &[], 0.9),
            ("a state over the base", &[State::Hovered], 0.8),
            (
                "the later state wins",
                &[State::Pressed, State::Hovered],
                0.7,
            ),
            ("disabled last", &[State::Disabled, State::Pressed], 0.5),
            ("an unstyled state changes nothing", &[State::Open], 0.9),
        ];
        for (name, active, opacity) in rows {
            let style = styles.resolve(Part::Surface, active);
            assert_eq!(style.opacity, Some(opacity), "{name}");
            assert!(
                style.border_widths.left.is_some(),
                "{name}: the base style's other fields stay"
            );
        }
        assert_eq!(
            styles.resolve(Part::Label, &[State::Hovered]).opacity,
            Some(0.1)
        );
        assert_eq!(
            styles.state_style(Part::Surface, State::Pressed).opacity,
            Some(0.7)
        );
        assert_eq!(
            styles.state_style(Part::Label, State::Pressed).opacity,
            None
        );
    }

    /// gpui-base's four `resolve_style` tests as rows: (name, instance, active states, expected opacity).
    #[test]
    fn resolve_style_layers_states_over_the_instance() {
        let instance = state(|style| style.opacity(0.9).border_1());
        let checked = state(|style| style.opacity(0.8));
        let disabled = state(|style| style.opacity(0.5));
        let rows: [(&str, Vec<&StyleRefinement>, f32); 3] = [
            (
                "instance_style_is_the_baseline_when_no_state_is_active",
                vec![],
                0.9,
            ),
            (
                "an_active_state_overrides_the_instance_style",
                vec![&checked],
                0.8,
            ),
            (
                "later_states_override_earlier_states",
                vec![&checked, &disabled],
                0.5,
            ),
        ];
        for (name, states, opacity) in rows {
            let resolved = resolve_style(&instance, states);
            assert_eq!(resolved.opacity, Some(opacity), "{name}");
            // states_only_override_the_fields_they_set
            assert_eq!(resolved.border_widths, instance.border_widths, "{name}");
        }
    }
}
