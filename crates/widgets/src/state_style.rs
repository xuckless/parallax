// Ported from longbridge/gpui-kit crates/base/src/state_style.rs @ 57db94a. Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.

//! App overrides for a widget's semantic states (selected, disabled), layered in one fixed order.

use gpui::{Refineable as _, StyleRefinement, Styled, prelude::FluentBuilder};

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
