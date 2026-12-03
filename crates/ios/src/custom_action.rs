// Ported from flutter/flutter engine/src/flutter/shell/platform/darwin/ios/framework/Source/SemanticsObject.h,
// SemanticsObject.mm (`FlutterCustomAccessibilityAction`, `onCustomAccessibilityAction:`) and accessibility_bridge.mm
// (`UpdateSemantics`'s custom actions) @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The
// Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
// Dropped: actions with an `overrideId` (AccessKit has no overrides of standard actions); the actions are built
// when UIKit asks (`accessibilityCustomActions`), as every other property here, not stored at each update.

//! VoiceOver's actions rotor: one `UIAccessibilityCustomAction` per AccessKit custom action of a node (GPUI's
//! `aria_custom_action`). Each action targets its node's element, whose `onCustomAccessibilityAction:` sends GPUI
//! AccessKit's `CustomAction` with the action's id (node.rs).

use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained, sel,
};
use objc2_foundation::{NSObject, NSObjectProtocol, NSString};
use objc2_ui_kit::UIAccessibilityCustomAction;

use crate::node::PlatformNode;

define_class!(
    // SAFETY: UIAccessibilityCustomAction has no subclassing requirements; the class has no `Drop`.
    #[unsafe(super(UIAccessibilityCustomAction, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ParallaxCustomAccessibilityAction"]
    // Flutter's `uid`: the id of the action defined by the application.
    #[ivars = i32]
    pub(crate) struct CustomAccessibilityAction;

    unsafe impl NSObjectProtocol for CustomAccessibilityAction {}
);

impl CustomAccessibilityAction {
    /// An action named `name` whose activation calls `target`'s `onCustomAccessibilityAction:` with it. UIKit holds
    /// the target weakly.
    pub(crate) fn new(
        uid: i32,
        name: &str,
        target: &PlatformNode,
        mtm: MainThreadMarker,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(uid);
        let name = NSString::from_str(name);
        // SAFETY: UIAccessibilityCustomAction's designated initializer, after the ivars are set; `target` answers
        // `onCustomAccessibilityAction:` (node.rs), which takes the action and returns a BOOL.
        unsafe {
            msg_send![
                super(this),
                initWithName: &*name,
                target: target,
                selector: sel!(onCustomAccessibilityAction:)
            ]
        }
    }

    pub(crate) fn uid(&self) -> i32 {
        *self.ivars()
    }
}
