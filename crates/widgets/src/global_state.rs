// Ported from longbridge/gpui-kit crates/base/src/global_state.rs @ 57db94a. Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Dropped: app menus, text-selection suppression, the text view and table cell stacks, `confine_to_cell`, touch
// press timing (widgets not ported; GPUI reports a press's pointer device). Kept: the open-popup registry.

//! The open-popup registry: which popups are open, in the order they opened. A popup opened from inside another
//! (a select's menu in a popover) is how a press outside the outer one is told from a press in the inner one.

use std::sync::{Arc, Weak};

use gpui::{App, Global};

/// Holds the deferred interaction context open for as long as it is alive.
///
/// Handed out by [`GlobalState::register_deferred_popover`]; drop it to close
/// the context again. The registry only ever weighs the token's liveness and
/// its place among the others, so there is nothing inside to read. An `Arc`, so
/// public state that keeps one stays `Send`.
pub struct DeferredPopover(Arc<()>);

/// App-wide state widgets share: the open-popup registry. A GPUI global, created by [`crate::init`].
pub struct GlobalState {
    deferred_popovers: Vec<Weak<()>>,
}

impl Global for GlobalState {}

impl GlobalState {
    /// Ensures that the global exists.
    pub(crate) fn init(cx: &mut App) {
        if !cx.has_global::<Self>() {
            cx.set_global(Self {
                deferred_popovers: Vec::new(),
            });
        }
    }

    /// Returns whether any deferred popup currently owns an open interaction
    /// context.
    pub fn is_in_deferred_context(cx: &App) -> bool {
        cx.try_global::<Self>().is_some_and(|state| {
            state
                .deferred_popovers
                .iter()
                .any(|popover| popover.strong_count() > 0)
        })
    }

    /// Whether a deferred popup that opened after `popover` is still open,
    /// which is how a popup opened from inside another one appears here.
    pub fn has_deferred_popover_after(popover: &DeferredPopover, cx: &App) -> bool {
        let token = Arc::downgrade(&popover.0);
        cx.try_global::<Self>().is_some_and(|state| {
            state
                .deferred_popovers
                .iter()
                .skip_while(|other| !other.ptr_eq(&token))
                .skip(1)
                .any(|other| other.strong_count() > 0)
        })
    }

    /// Registers an open deferred popup, which stays registered for as long as
    /// the returned token is held.
    ///
    /// A token rather than an identifier, because popup state is routinely
    /// dropped without ever being closed: state that stops being rendered — a
    /// popover scrolled out of a virtual list, a panel closed while its menu is
    /// open — is collected at the end of the frame, with no chance to
    /// deregister. A registration that outlived its popup would leave the
    /// application believing a popup is open forever.
    pub fn register_deferred_popover(cx: &mut App) -> DeferredPopover {
        Self::init(cx);
        let token = Arc::new(());
        let state = cx.global_mut::<Self>();
        state
            .deferred_popovers
            .retain(|popover| popover.strong_count() > 0);
        state.deferred_popovers.push(Arc::downgrade(&token));
        DeferredPopover(token)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn initialization_is_idempotent(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            GlobalState::init(cx);
            GlobalState::init(cx);
            assert!(!GlobalState::is_in_deferred_context(cx));
            let popover = GlobalState::register_deferred_popover(cx);
            assert!(GlobalState::is_in_deferred_context(cx));
            drop(popover);
            assert!(!GlobalState::is_in_deferred_context(cx));
        });
    }

    /// Popup state is routinely dropped without being closed first, and a
    /// registration that survived it would disable everything that steps aside
    /// for an open popup, permanently.
    #[gpui::test]
    fn a_dropped_registration_closes_the_deferred_context(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            GlobalState::init(cx);

            let outer = GlobalState::register_deferred_popover(cx);
            {
                let inner = GlobalState::register_deferred_popover(cx);
                assert!(GlobalState::has_deferred_popover_after(&outer, cx));
                drop(inner);
                assert!(!GlobalState::has_deferred_popover_after(&outer, cx));
            }
            assert!(GlobalState::is_in_deferred_context(cx));

            drop(outer);
            assert!(!GlobalState::is_in_deferred_context(cx));

            // Registering again must not resurrect the collected ones.
            let popover = GlobalState::register_deferred_popover(cx);
            assert_eq!(cx.global::<GlobalState>().deferred_popovers.len(), 1);
            drop(popover);
            assert!(!GlobalState::is_in_deferred_context(cx));
        });
    }
}
