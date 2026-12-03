// Ported from flutter/flutter packages/flutter/lib/src/material/refresh_indicator.dart
// (_RefreshIndicatorState._handleScrollNotification, _checkDragOffset, _dismiss, _show, show) and
// packages/flutter/lib/src/cupertino/refresh.dart (_CupertinoSliverRefreshControlState.transitionNextState) @ 3.50.1.
// Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Changed: Flutter's two state machines (`RefreshIndicatorStatus`, `RefreshIndicatorMode`) are one `RefreshState`
// with the style's rule as data (`RefreshRule`); `snap` is the indicator's motion into `Refreshing`, `canceled` its
// motion back into `Idle`. The pull is the drag's travel past the top (`_dragOffset`), fed by the scroll view's
// scroll events instead of scroll notifications. Dropped: the bottom (reversed) indicator, the trigger mode
// `anywhere`, the colour tween, and `_handleScrollNotification`'s `armed && dragDetails == null` branch (an armed pull
// on a bouncing scroll fires when the bounce carries on without the finger): the pull is fed by the scroll view's
// touch pan only, which ends with the finger (`Release`), so no overscroll arrives without a drag.

//! Pull to refresh as data: one [`RefreshState`], one transition function ([`RefreshState::next`]) over
//! [`RefreshInput`]s, and where the indicator sits in each state. The scroll view (scroll_view.rs) and the virtual list
//! feed it and run its [`RefreshEffect`]s.

use gpui::{Pixels, px};

use crate::theme_lists::{RefreshRule, Trigger};

/// Where a pull to refresh is.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum RefreshState {
    /// No pull: the indicator is hidden.
    Idle,
    /// A drag pulls past the top by `pull`, not yet far enough to refresh.
    Dragging {
        /// How far past the top.
        pull: Pixels,
    },
    /// A Material pull went far enough for the indicator to show fully; it refreshes if the finger lifts at or past
    /// the trigger distance (Flutter's `armed`).
    Armed {
        /// How far past the top.
        pull: Pixels,
    },
    /// The app's refresh runs; the indicator spins.
    Refreshing,
    /// The refresh finished; the indicator goes away, then the state is `Idle`.
    Done,
}

/// What happened to a pull.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RefreshInput {
    /// A touch or trackpad drag moved by `delta` (positive pulls down) while the content was at (or past) its top
    /// (`at_top`).
    Pull { delta: Pixels, at_top: bool },
    /// The drag ended.
    Release,
    /// The keyboard, a screen reader or the app asked for a refresh (Flutter's `RefreshIndicatorState.show`).
    Request,
    /// The app's refresh finished.
    Finished,
    /// The indicator finished going away after `Done`.
    Settled,
}

/// What the scroll view does after a transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RefreshEffect {
    None,
    /// Run the app's refresh; `haptic`: a pull fired it on a style with a haptic (Cupertino).
    Refresh {
        haptic: bool,
    },
}

impl RefreshState {
    /// The state after `input`, and what to do: state × input → next. `viewport` is the scroll view's height (a
    /// Material trigger is a fraction of it).
    pub(crate) fn next(
        self,
        input: RefreshInput,
        rule: &RefreshRule,
        viewport: Pixels,
    ) -> (Self, RefreshEffect) {
        use RefreshInput::*;
        use RefreshState::*;
        let refresh = |haptic| (Refreshing, RefreshEffect::Refresh { haptic });
        match (self, input) {
            // `_shouldStart`: a drag at the top that pulls down.
            (Idle, Pull { delta, at_top }) if at_top && delta > px(0.) => {
                Self::pulled(false, delta, rule, viewport)
            }
            (Idle, Pull { .. }) => (Idle, RefreshEffect::None),
            // `_handleScrollNotification`'s update and overscroll arms: the pull follows the drag both ways.
            (Dragging { pull }, Pull { delta, .. }) => {
                Self::pulled(false, pull + delta, rule, viewport)
            }
            (Armed { pull }, Pull { delta, .. }) => {
                Self::pulled(true, pull + delta, rule, viewport)
            }
            // The `ScrollEndNotification` arm: an armed pull at its full trigger distance refreshes.
            (Armed { pull }, Release) if progress(pull, rule, viewport) >= 1. => refresh(false),
            (Dragging { .. } | Armed { .. }, Release) => (Idle, RefreshEffect::None),
            (Idle, Release) => (Idle, RefreshEffect::None),
            // `show()`: quietly nothing while refreshing.
            (Idle | Dragging { .. } | Armed { .. }, Request) => refresh(false),
            (Refreshing, Finished) => (Done, RefreshEffect::None),
            (Done, Settled) => (Idle, RefreshEffect::None),
            (Refreshing, Pull { .. } | Release | Request | Settled) => {
                (Refreshing, RefreshEffect::None)
            }
            (Done, Pull { .. } | Release | Request | Finished) => (Done, RefreshEffect::None),
            (Idle | Dragging { .. } | Armed { .. }, Finished | Settled) => {
                (self, RefreshEffect::None)
            }
        }
    }

    /// A drag's pull is now `pull`; `armed`: it already was armed (Flutter keeps an armed indicator armed, even
    /// pulled back past the top: `_checkDragOffset` holds it at the armed size and only the release cancels it).
    fn pulled(
        armed: bool,
        pull: Pixels,
        rule: &RefreshRule,
        viewport: Pixels,
    ) -> (Self, RefreshEffect) {
        if pull <= px(0.) && !armed {
            return (RefreshState::Idle, RefreshEffect::None);
        }
        match rule.trigger {
            Trigger::OnRelease { armed: arm_at, .. } => {
                let armed = armed || progress(pull, rule, viewport) >= arm_at;
                let state = match armed {
                    true => RefreshState::Armed { pull },
                    false => RefreshState::Dragging { pull },
                };
                (state, RefreshEffect::None)
            }
            // `transitionNextState`'s drag arm: reaching the trigger distance fires at once.
            Trigger::OnReach { distance } if pull >= distance => (
                RefreshState::Refreshing,
                RefreshEffect::Refresh {
                    haptic: rule.haptic.is_some(),
                },
            ),
            Trigger::OnReach { .. } => (RefreshState::Dragging { pull }, RefreshEffect::None),
        }
    }

    /// The pull's progress toward refreshing, 0 to 1: 1 while refreshing or done; an armed pull never shows less
    /// than the arming fraction (`_checkDragOffset`: `max(newValue, 1 / _kDragSizeFactorLimit)`).
    pub fn progress(self, rule: &RefreshRule, viewport: Pixels) -> f32 {
        let armed_floor = match rule.trigger {
            Trigger::OnRelease { armed, .. } => armed,
            Trigger::OnReach { .. } => 0.,
        };
        match self {
            RefreshState::Idle => 0.,
            RefreshState::Dragging { pull } => progress(pull, rule, viewport),
            RefreshState::Armed { pull } => progress(pull, rule, viewport).max(armed_floor),
            RefreshState::Refreshing | RefreshState::Done => 1.,
        }
    }

    /// Where the indicator's top edge rests in this state, from the viewport's top: it follows a pull (Material:
    /// up to one and a half times its resting place, `_kDragSizeFactorLimit`; Cupertino: in the gap the pull opened),
    /// rests at the rule's extent while refreshing and done, and is hidden above the top when idle. `size` is the
    /// indicator's own height.
    pub fn indicator_top(self, rule: &RefreshRule, viewport: Pixels, size: Pixels) -> Pixels {
        let rest = match rule.inset {
            // Centred in the inset the content moved down by.
            true => (rule.extent - size) / 2.,
            false => rule.extent - size / 2.,
        };
        match self {
            RefreshState::Idle => -size,
            RefreshState::Dragging { pull } | RefreshState::Armed { pull } => {
                let shown = match rule.inset {
                    true => (pull - size) / 2.,
                    false => (rest + size) * 1.5 * self.progress(rule, viewport) - size,
                };
                shown.max(-size)
            }
            RefreshState::Refreshing | RefreshState::Done => rest,
        }
    }

    /// How far the content moves down in this state: the rule's extent while refreshing on an inset style (iOS's
    /// `contentInset`), else nothing.
    pub fn inset(self, rule: &RefreshRule) -> Pixels {
        match (self, rule.inset) {
            (RefreshState::Refreshing | RefreshState::Done, true) => rule.extent,
            _ => px(0.),
        }
    }

    /// Whether the indicator spins (a refresh runs) rather than showing the pull's progress.
    pub fn is_refreshing(self) -> bool {
        matches!(self, RefreshState::Refreshing)
    }
}

/// `_checkDragOffset`: the pull over the trigger distance, clamped to 0..1.
fn progress(pull: Pixels, rule: &RefreshRule, viewport: Pixels) -> f32 {
    let distance = match rule.trigger {
        Trigger::OnRelease {
            viewport_fraction, ..
        } => viewport * viewport_fraction,
        Trigger::OnReach { distance } => distance,
    };
    match distance > px(0.) {
        true => (pull / distance).clamp(0., 1.),
        false => 1.,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme_lists::RefreshStyle;

    use RefreshInput::*;
    use RefreshState::*;

    const VIEWPORT: Pixels = px(400.); // Material: arms at 66.7 px, fires on release from 100 px

    fn pull(delta: f32) -> RefreshInput {
        Pull {
            delta: px(delta),
            at_top: true,
        }
    }

    const NONE: RefreshEffect = RefreshEffect::None;
    const FIRE: RefreshEffect = RefreshEffect::Refresh { haptic: false };
    const FIRE_WITH_HAPTIC: RefreshEffect = RefreshEffect::Refresh { haptic: true };

    /// One row per (state, input) → (next, effect), rejected inputs included. Rows name the Flutter behaviour (and
    /// its test in refresh_indicator_test.dart / refresh_test.dart) they encode.
    #[test]
    fn transitions_follow_flutter() {
        let rows: [(
            &str,
            RefreshStyle,
            RefreshState,
            RefreshInput,
            RefreshState,
            RefreshEffect,
        ); 24] = [
            (
                "material: a pull at the top starts a drag",
                RefreshStyle::Material,
                Idle,
                pull(10.),
                Dragging { pull: px(10.) },
                NONE,
            ),
            (
                "material: a pull up at the top does not start",
                RefreshStyle::Material,
                Idle,
                pull(-10.),
                Idle,
                NONE,
            ),
            (
                "material: a pull away from the top does not start (_shouldStart)",
                RefreshStyle::Material,
                Idle,
                Pull {
                    delta: px(10.),
                    at_top: false,
                },
                Idle,
                NONE,
            ),
            (
                "material: two thirds of the trigger arms (alpha full)",
                RefreshStyle::Material,
                Dragging { pull: px(60.) },
                pull(10.),
                Armed { pull: px(70.) },
                NONE,
            ),
            (
                "material: armed stays armed when the pull eases back",
                RefreshStyle::Material,
                Armed { pull: px(70.) },
                pull(-20.),
                Armed { pull: px(50.) },
                NONE,
            ),
            (
                "material: an armed pull eased back past the top stays armed (_checkDragOffset)",
                RefreshStyle::Material,
                Armed { pull: px(70.) },
                pull(-80.),
                Armed { pull: px(-10.) },
                NONE,
            ),
            (
                "material: an armed pull back past the top cancels on release",
                RefreshStyle::Material,
                Armed { pull: px(-10.) },
                Release,
                Idle,
                NONE,
            ),
            (
                "material: pulling back to the top cancels",
                RefreshStyle::Material,
                Dragging { pull: px(10.) },
                pull(-10.),
                Idle,
                NONE,
            ),
            (
                "material: release before arming cancels (RefreshIndicator - not enough)",
                RefreshStyle::Material,
                Dragging { pull: px(50.) },
                Release,
                Idle,
                NONE,
            ),
            (
                "material: release armed short of the trigger cancels (positionController < 1)",
                RefreshStyle::Material,
                Armed { pull: px(80.) },
                Release,
                Idle,
                NONE,
            ),
            (
                "material: release armed at the trigger refreshes (RefreshIndicator)",
                RefreshStyle::Material,
                Armed { pull: px(100.) },
                Release,
                Refreshing,
                FIRE,
            ),
            (
                "material: a pull never fires before release",
                RefreshStyle::Material,
                Armed { pull: px(90.) },
                pull(200.),
                Armed { pull: px(290.) },
                NONE,
            ),
            (
                "cupertino: reaching the trigger fires with a haptic before release",
                RefreshStyle::Cupertino,
                Dragging { pull: px(90.) },
                pull(10.),
                Refreshing,
                FIRE_WITH_HAPTIC,
            ),
            (
                "cupertino: short of the trigger keeps dragging",
                RefreshStyle::Cupertino,
                Idle,
                pull(99.),
                Dragging { pull: px(99.) },
                NONE,
            ),
            (
                "cupertino: release short of the trigger goes back",
                RefreshStyle::Cupertino,
                Dragging { pull: px(99.) },
                Release,
                Idle,
                NONE,
            ),
            (
                "show() refreshes from idle (RefreshIndicator.show)",
                RefreshStyle::Material,
                Idle,
                Request,
                Refreshing,
                FIRE,
            ),
            (
                "show() during a drag refreshes",
                RefreshStyle::Cupertino,
                Dragging { pull: px(5.) },
                Request,
                Refreshing,
                FIRE,
            ),
            (
                "show() while refreshing does nothing",
                RefreshStyle::Material,
                Refreshing,
                Request,
                Refreshing,
                NONE,
            ),
            (
                "a pull while refreshing changes nothing",
                RefreshStyle::Cupertino,
                Refreshing,
                pull(200.),
                Refreshing,
                NONE,
            ),
            (
                "the refresh finishing goes to done",
                RefreshStyle::Material,
                Refreshing,
                Finished,
                Done,
                NONE,
            ),
            (
                "a pull while done is ignored",
                RefreshStyle::Material,
                Done,
                pull(50.),
                Done,
                NONE,
            ),
            (
                "done settles to idle",
                RefreshStyle::Material,
                Done,
                Settled,
                Idle,
                NONE,
            ),
            (
                "a stray finish while idle is ignored",
                RefreshStyle::Material,
                Idle,
                Finished,
                Idle,
                NONE,
            ),
            (
                "a release with no pull is ignored",
                RefreshStyle::Cupertino,
                Idle,
                Release,
                Idle,
                NONE,
            ),
        ];
        for (name, style, state, input, next, effect) in rows {
            assert_eq!(
                state.next(input, &style.rule(), VIEWPORT),
                (next, effect),
                "{name}"
            );
        }
        // `_checkDragOffset`: an armed indicator pulled back past the top still shows at the arming size.
        let material = RefreshStyle::Material.rule();
        let armed = match material.trigger {
            Trigger::OnRelease { armed, .. } => Some(armed),
            Trigger::OnReach { .. } => None,
        };
        assert_eq!(
            Some(Armed { pull: px(-10.) }.progress(&material, VIEWPORT)),
            armed
        );
    }

    /// Where the indicator sits: hidden when idle, following the pull, resting at the extent while refreshing; the
    /// content moves down only on the inset style.
    #[test]
    fn indicator_and_inset_follow_the_state() {
        let size = px(28.);
        let material = RefreshStyle::Material.rule();
        let cupertino = RefreshStyle::Cupertino.rule();
        // (name, rule, state, indicator top, inset)
        let rows = [
            ("idle is above the top", material, Idle, px(-28.), px(0.)),
            (
                "material: half way",
                material,
                Dragging { pull: px(50.) },
                px(12.5),
                px(0.),
            ),
            (
                "material: refreshing rests at the displacement",
                material,
                Refreshing,
                px(26.),
                px(0.),
            ),
            (
                "cupertino: centred in the pulled gap",
                cupertino,
                Dragging { pull: px(68.) },
                px(20.),
                px(0.),
            ),
            (
                "cupertino: refreshing moves the content down",
                cupertino,
                Refreshing,
                px(16.),
                px(60.),
            ),
            (
                "cupertino: done keeps the inset until it settles",
                cupertino,
                Done,
                px(16.),
                px(60.),
            ),
        ];
        for (name, rule, state, top, inset) in rows {
            let got = state.indicator_top(&rule, VIEWPORT, size);
            assert!(
                (got - top).abs() < px(0.01),
                "{name}: top {got:?}, want {top:?}"
            );
            assert_eq!(state.inset(&rule), inset, "{name}: inset");
        }
    }
}
