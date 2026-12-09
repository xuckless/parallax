// Ported from AccessKit/accesskit adapters/ios/tests/integration/subclassing_adapter.rs @ 0977e030 (#839), moved to objc2 0.6.
// Copyright 2026 The AccessKit Authors. MIT OR Apache-2.0, see third_party/accesskit/ and third_party/accesskit/PORTED.md.

// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use std::{cell::Cell, ffi::c_void, rc::Rc};

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use objc2_core_foundation::CGPoint;
use objc2_foundation::{NSArray, NSObject, NSString};
use objc2_ui_kit::UIView;
use parallax_ios::{Error, SubclassingAdapter};

use crate::harness::{Test, tests};
use crate::util::*;

pub const TESTS: &[Test] = tests![
    the_view_is_subclassed,
    querying_the_view_requests_the_tree,
    dropping_restores_the_view_class,
    dropping_releases_the_handlers,
    a_view_can_get_a_new_adapter,
    observers_can_be_removed_after_dropping,
    a_view_left_subclassed_behaves_like_its_original_class,
    an_observed_view_can_get_a_new_adapter,
    a_view_observed_before_the_adapter_is_rejected,
];

fn try_adapter_for(view: &UIView) -> Result<(SubclassingAdapter, Rc<HandlerEvents>), Error> {
    let events = Rc::new(HandlerEvents::default());
    let adapter = unsafe {
        SubclassingAdapter::new(
            view as *const UIView as *mut c_void,
            NoTree(Rc::clone(&events)),
            NoActions,
            NoDeactivation,
        )
    }?;
    Ok((adapter, events))
}

fn adapter_for(view: &UIView) -> (SubclassingAdapter, Rc<HandlerEvents>) {
    try_adapter_for(view).expect("a view not yet observed takes an adapter")
}

fn query_accessibility(view: &UIView) {
    let _: Bool = unsafe { msg_send![view, isAccessibilityElement] };
    let _: *mut NSArray<NSObject> = unsafe { msg_send![view, accessibilityElements] };
    // UIKit doesn't implement this method on plain views.
    let responds: Bool =
        unsafe { msg_send![view, respondsToSelector: sel!(accessibilityHitTest:withEvent:)] };
    if responds.as_bool() {
        let _: *mut AnyObject = unsafe {
            msg_send![view, accessibilityHitTest: CGPoint::new(0., 0.), withEvent: std::ptr::null_mut::<AnyObject>()]
        };
    }
    let superclass: &AnyClass = unsafe { msg_send![view, superclass] };
    assert_eq!(superclass.name(), c"UIResponder");
}

fn query_accessibility_without_adapter(view: &UIView) {
    query_accessibility(view);
    let _: () = unsafe { msg_send![view, didMoveToWindow] };
}

struct Observation {
    observer: Retained<NSObject>,
    key_path: Retained<NSString>,
}

// Apps observe their views' geometry this way.
fn observe(view: &UIView) -> Observation {
    let observer = NSObject::new();
    let key_path = NSString::from_str("frame");
    let no_context: *mut c_void = std::ptr::null_mut();
    let _: () = unsafe {
        msg_send![view, addObserver: &*observer, forKeyPath: &*key_path, options: 0usize, context: no_context]
    };
    Observation { observer, key_path }
}

fn stop_observing(view: &UIView, observation: Observation) {
    let _: () = unsafe {
        msg_send![view, removeObserver: &*observation.observer, forKeyPath: &*observation.key_path]
    };
}

thread_local! {
    static MOVED_TO_WINDOW: Cell<bool> = const { Cell::new(false) };
}

extern "C" fn record_did_move_to_window(_this: &UIView, _cmd: Sel) {
    MOVED_TO_WINDOW.set(true);
}

fn new_recording_view() -> Retained<UIView> {
    let class = AnyClass::get(c"AccessKitTestRecordingView").unwrap_or_else(|| {
        let mut builder = ClassBuilder::new(c"AccessKitTestRecordingView", class!(UIView))
            .expect("the test class is registered once");
        unsafe {
            builder.add_method(
                sel!(didMoveToWindow),
                record_did_move_to_window as extern "C" fn(_, _),
            )
        };
        builder.register()
    });
    unsafe { msg_send![class, new] }
}

fn the_view_is_subclassed() {
    let view = new_view();
    let (_adapter, _) = adapter_for(&view);
    assert_eq!(class_name(&view), "ParallaxAccessKitSubclassOfUIView");
}

fn querying_the_view_requests_the_tree() {
    let view = new_view();
    let (_adapter, events) = adapter_for(&view);
    assert!(!events.tree_requested.get());
    query_accessibility(&view);
    assert!(events.tree_requested.get());
}

fn dropping_restores_the_view_class() {
    let view = new_view();
    let (adapter, _) = adapter_for(&view);
    drop(adapter);
    assert_eq!(class_name(&view), "UIView");
    query_accessibility_without_adapter(&view);
}

fn dropping_releases_the_handlers() {
    let view = new_view();
    let (adapter, events) = adapter_for(&view);
    drop(adapter);
    assert!(events.dropped.get());
}

fn a_view_can_get_a_new_adapter() {
    let view = new_view();
    drop(adapter_for(&view));
    let (adapter, events) = adapter_for(&view);
    assert_eq!(class_name(&view), "ParallaxAccessKitSubclassOfUIView");
    query_accessibility(&view);
    assert!(events.tree_requested.get());
    drop(adapter);
    assert_eq!(class_name(&view), "UIView");
}

fn observers_can_be_removed_after_dropping() {
    let view = new_view();
    let (adapter, events) = adapter_for(&view);
    let observation = observe(&view);
    assert_eq!(
        class_name(&view),
        "NSKVONotifying_ParallaxAccessKitSubclassOfUIView"
    );

    drop(adapter);
    assert!(events.dropped.get());
    assert_eq!(
        class_name(&view),
        "NSKVONotifying_ParallaxAccessKitSubclassOfUIView"
    );
    query_accessibility_without_adapter(&view);

    stop_observing(&view, observation);
    assert_eq!(class_name(&view), "ParallaxAccessKitSubclassOfUIView");
    query_accessibility_without_adapter(&view);
}

fn a_view_left_subclassed_behaves_like_its_original_class() {
    let view = new_recording_view();
    let (adapter, _) = adapter_for(&view);
    let observation = observe(&view);
    drop(adapter);
    assert_eq!(
        class_name(&view),
        "NSKVONotifying_ParallaxAccessKitSubclassOfAccessKitTestRecordingView"
    );

    let is_element: Bool = unsafe { msg_send![&view, isAccessibilityElement] };
    assert!(!is_element.as_bool());
    let elements: *mut NSArray<NSObject> = unsafe { msg_send![&view, accessibilityElements] };
    assert!(elements.is_null());
    MOVED_TO_WINDOW.set(false);
    let _: () = unsafe { msg_send![&view, didMoveToWindow] };
    assert!(MOVED_TO_WINDOW.get());

    stop_observing(&view, observation);
}

fn an_observed_view_can_get_a_new_adapter() {
    let view = new_view();
    let (adapter, _) = adapter_for(&view);
    let observation = observe(&view);
    drop(adapter);

    let (adapter, events) = adapter_for(&view);
    assert_eq!(
        class_name(&view),
        "NSKVONotifying_ParallaxAccessKitSubclassOfUIView"
    );
    query_accessibility(&view);
    assert!(events.tree_requested.get());
    drop(adapter);
    assert!(events.dropped.get());

    stop_observing(&view, observation);
    let (adapter, events) = adapter_for(&view);
    assert_eq!(class_name(&view), "ParallaxAccessKitSubclassOfUIView");
    query_accessibility(&view);
    assert!(events.tree_requested.get());
    drop(adapter);
    assert_eq!(class_name(&view), "UIView");
}

fn a_view_observed_before_the_adapter_is_rejected() {
    let view = new_view();
    let observation = observe(&view);
    // AccessKit panics here; Parallax returns the error.
    let result = try_adapter_for(&view);
    assert!(matches!(result, Err(Error::ObservedView { .. })));
    assert_eq!(class_name(&view), "NSKVONotifying_UIView");

    stop_observing(&view, observation);
    assert_eq!(class_name(&view), "UIView");
    query_accessibility_without_adapter(&view);
}
