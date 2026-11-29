//! What the adapter's host tests share: GPUI's two callbacks as recorders, and a window without native views.

use accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use jni::sys::jint;

use super::{
    Adapter, PlatformAction, action::PlatformActionInner, event::QueuedEvent, node::IsNativeView,
};

/// GPUI's activation callback: the window's current tree.
pub(super) struct Activation(pub(super) TreeUpdate);

impl ActivationHandler for Activation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        Some(self.0.clone())
    }
}

/// GPUI's action callback, recording what it was asked.
#[derive(Default)]
pub(super) struct Actions(pub(super) Vec<ActionRequest>);

impl ActionHandler for Actions {
    fn do_action(&mut self, request: ActionRequest) {
        self.0.push(request);
    }
}

/// A window without native views: no node stands for one.
pub(super) const NO_NATIVE_VIEWS: IsNativeView = &|_| false;

/// Performs `action` on `java_id`: the events the adapter queues and the requests GPUI gets.
pub(super) fn perform(
    adapter: &mut Adapter,
    java_id: jint,
    action: PlatformActionInner,
) -> (Option<Vec<QueuedEvent>>, Vec<ActionRequest>) {
    let mut actions = Actions::default();
    let events = adapter
        .perform_action(&mut actions, java_id, &PlatformAction(action))
        .map(|events| events.0);
    (events, actions.0)
}
