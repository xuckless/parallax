//! parallax-ios as gpui_ios's accessibility host (patch 0082): one low-level [`Adapter`] per window, on GPUI's view,
//! which forwards UIKit's container questions to it. GPUI's callbacks become AccessKit's three handlers, as
//! gpui_macos's do. How it fits: `docs/ios-a11y.md`.

use accesskit::{
    ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, NodeId, TreeUpdate,
};
use gpui_ios::{A11yHost, A11yHostFactory, A11yHostWindow};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_core_foundation::CGPoint;
use objc2_foundation::{NSArray, NSObject};
use objc2_ui_kit::UIView;
use std::rc::Rc;

use crate::Adapter;

/// What `gpui_ios::IosPlatform::set_a11y_host` takes: an AccessKit adapter for each window it opens.
pub fn host_factory() -> A11yHostFactory {
    Rc::new(|window: A11yHostWindow| {
        let A11yHostWindow {
            view,
            text_input_view,
            callbacks,
        } = window;
        // `cargo parallax inspect` reads the tree with no VoiceOver running (docs/cli-inspect.md): GPUI builds it from the
        // first frame. The answer, a bare root, is for an adapter that has asked; this one has not.
        #[cfg(feature = "inspect")]
        let _ = (callbacks.activation)();
        // SAFETY: `view` is GPUI's live view, which outlives its window's host (the window owns both).
        let adapter = unsafe {
            Adapter::new(
                Retained::as_ptr(&view).cast_mut().cast(),
                Activation(callbacks.activation),
                Actions(callbacks.action),
                Deactivation(callbacks.deactivation),
            )
        };
        match adapter {
            Ok(adapter) => {
                adapter.set_text_input_view(&text_input_view);
                Some(Box::new(WindowAdapter(adapter)) as Box<dyn A11yHost>)
            }
            Err(error) => {
                log::error!("no VoiceOver for this window: {error}");
                None
            }
        }
    })
}

struct WindowAdapter(Adapter);

impl A11yHost for WindowAdapter {
    fn tree_update(&self, update: TreeUpdate) {
        if let Some(events) = self.0.update_if_active(|| update) {
            events.raise();
        }
    }

    fn native_views(&self, views: Vec<(NodeId, Retained<UIView>)>) {
        self.0.set_native_views(views);
    }

    fn is_accessibility_element(&self) -> bool {
        self.0.is_accessibility_element()
    }

    fn accessibility_elements(&self) -> *mut NSArray<NSObject> {
        self.0.accessibility_elements()
    }

    fn hit_test(&self, point: CGPoint) -> *mut AnyObject {
        self.0.hit_test(point).cast()
    }

    fn view_did_appear(&self) {
        if let Some(events) = self.0.view_did_appear() {
            events.raise();
        }
    }
}

struct Activation(Box<dyn Fn() -> Option<TreeUpdate> + Send>);

impl ActivationHandler for Activation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        (self.0)()
    }
}

struct Actions(Box<dyn Fn(ActionRequest) + Send>);

impl ActionHandler for Actions {
    fn do_action(&mut self, request: ActionRequest) {
        (self.0)(request);
    }
}

struct Deactivation(Box<dyn Fn() + Send>);

impl DeactivationHandler for Deactivation {
    fn deactivate_accessibility(&mut self) {
        (self.0)();
    }
}
