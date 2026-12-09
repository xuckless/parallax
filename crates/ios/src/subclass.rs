// Ported from AccessKit/accesskit platforms/ios/src/subclass.rs @ accesskit_ios-v0.1.2 (c88605b9), moved to objc2 0.6.
// Fixes from AccessKit main @ 0977e030: #839.
// Copyright 2026 The AccessKit Authors. MIT OR Apache-2.0, see third_party/accesskit/ and third_party/accesskit/PORTED.md.

// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use accesskit::{ActionHandler, ActivationHandler, DeactivationHandler, TreeUpdate};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class,
    ffi::{
        OBJC_ASSOCIATION_RETAIN_NONATOMIC, objc_getAssociatedObject, objc_setAssociatedObject,
        object_setClass,
    },
    msg_send,
    rc::Retained,
    runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel},
    sel,
};
use objc2_core_foundation::CGPoint;
use objc2_foundation::{NSArray, NSObject};
use objc2_ui_kit::{UIView, UIWindow};
use std::{
    ffi::{CString, c_void},
    ptr::null_mut,
    sync::{Mutex, PoisonError},
};

use crate::{Adapter, Error, event::QueuedEvents};

// (original class, our subclass of it) for every class subclassed so far. Global because Objective-C classes are
// process-wide: a class registered once must be reused by every later adapter (AGENTS.md: forced by the OS).
static SUBCLASSES: Mutex<Vec<(&'static AnyClass, &'static AnyClass)>> = Mutex::new(Vec::new());

static ASSOCIATED_OBJECT_KEY: u8 = 0;

fn associated_object_key() -> *const c_void {
    (&ASSOCIATED_OBJECT_KEY as *const u8).cast()
}

struct AssociatedObjectIvars {
    adapter: Adapter,
    prev_class: &'static AnyClass,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements; AssociatedObject has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    // Parallax prefix: the class can coexist with AccessKit's own in one app.
    #[name = "ParallaxAccessKitSubclassAssociatedObject"]
    #[ivars = AssociatedObjectIvars]
    struct AssociatedObject;
);

impl AssociatedObject {
    fn new(
        adapter: Adapter,
        prev_class: &'static AnyClass,
        mtm: MainThreadMarker,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(AssociatedObjectIvars {
            adapter,
            prev_class,
        });

        // SAFETY: NSObject's `init`, after the ivars are set.
        unsafe { msg_send![super(this), init] }
    }
}

fn associated_object(view: &UIView) -> Option<&AssociatedObject> {
    // SAFETY: only `new_internal` sets this key, always to an `AssociatedObject` the view retains.
    unsafe {
        (objc_getAssociatedObject(view as *const UIView as *const _, associated_object_key())
            as *const AssociatedObject)
            .as_ref()
    }
}

// Unlike `[view class]`, this sees the subclass that key-value observing
// hides by overriding `class`.
fn runtime_class(view: &UIView) -> &'static AnyClass {
    let object: &AnyObject = view;
    object.class()
}

// Key-value observing may have subclassed our subclass in turn.
fn installed_subclass(view: &UIView) -> Option<(&'static AnyClass, &'static AnyClass)> {
    let subclasses = SUBCLASSES.lock().unwrap_or_else(PoisonError::into_inner);
    let mut class: Option<&AnyClass> = Some(runtime_class(view));
    while let Some(current) = class {
        if let Some(entry) = subclasses
            .iter()
            .find(|entry| std::ptr::eq(entry.1, current))
        {
            return Some(*entry);
        }
        class = current.superclass();
    }
    None
}

#[allow(
    clippy::expect_used,
    reason = "only our subclass's methods call this, so the view's class is or descends from one in SUBCLASSES"
)]
fn prev_class(view: &UIView) -> &'static AnyClass {
    match associated_object(view) {
        Some(associated) => associated.ivars().prev_class,
        None => {
            installed_subclass(view)
                .expect("our subclass's methods run only on views of our subclass")
                .0
        }
    }
}

// Some view classes assume that they are the lowest subclass,
// and call [self superclass] to get their superclass.
// Give them the answer they need.
unsafe extern "C" fn superclass(this: &UIView, _cmd: Sel) -> Option<&AnyClass> {
    prev_class(this).superclass()
}

// UIAccessibilityContainer methods

unsafe extern "C" fn is_accessibility_element(this: &UIView, _cmd: Sel) -> Bool {
    let Some(associated) = associated_object(this) else {
        // SAFETY: `prev_class` is the view's original class, a `UIView` subclass.
        return unsafe { msg_send![super(this, prev_class(this)), isAccessibilityElement] };
    };
    Bool::new(associated.ivars().adapter.is_accessibility_element())
}

unsafe extern "C" fn accessibility_elements(this: &UIView, _cmd: Sel) -> *mut NSArray<NSObject> {
    let Some(associated) = associated_object(this) else {
        // SAFETY: as above.
        return unsafe { msg_send![super(this, prev_class(this)), accessibilityElements] };
    };
    associated.ivars().adapter.accessibility_elements()
}

// UIAccessibilityHitTest methods

unsafe extern "C" fn accessibility_hit_test(
    this: &UIView,
    _cmd: Sel,
    point: CGPoint,
    event: *mut AnyObject,
) -> *mut AnyObject {
    let Some(associated) = associated_object(this) else {
        let prev_class = prev_class(this);
        if prev_class
            .instance_method(sel!(accessibilityHitTest:withEvent:))
            .is_none()
        {
            return null_mut();
        }
        // SAFETY: `prev_class` implements `accessibilityHitTest:withEvent:` (checked above); `event` is the
        // optional `UIEvent` UIKit passed in, handed on as is.
        return unsafe {
            msg_send![super(this, prev_class), accessibilityHitTest: point, withEvent: event]
        };
    };
    associated.ivars().adapter.hit_test(point) as *mut AnyObject
}

// UIView lifecycle

unsafe extern "C" fn did_move_to_window(this: &UIView, _cmd: Sel) {
    // SAFETY: `prev_class` is the view's original class, a `UIView` subclass.
    unsafe {
        let _: () = msg_send![super(this, prev_class(this)), didMoveToWindow];
    }

    if this.window().is_none() {
        return;
    }

    let Some(associated) = associated_object(this) else {
        return;
    };
    if let Some(events) = associated.ivars().adapter.view_did_appear() {
        events.raise();
    }
}

fn subclass_of(prev_class: &'static AnyClass) -> Result<&'static AnyClass, Error> {
    let mut subclasses = SUBCLASSES.lock().unwrap_or_else(PoisonError::into_inner);
    match subclasses
        .iter()
        .find(|entry| std::ptr::eq(entry.0, prev_class))
    {
        Some(entry) => Ok(entry.1),
        None => {
            // Parallax prefix: our subclass can coexist with AccessKit's own `AccessKitSubclassOf…` in one app.
            let name = format!(
                "ParallaxAccessKitSubclassOf{}",
                prev_class.name().to_string_lossy()
            );
            let builder = CString::new(name.clone())
                .ok()
                .and_then(|c_name| ClassBuilder::new(&c_name, prev_class));
            let Some(mut builder) = builder else {
                return Err(Error::SubclassNotCreated(name));
            };
            // SAFETY: each function matches its selector's signature on `UIView`.
            unsafe {
                builder.add_method(
                    sel!(superclass),
                    superclass as unsafe extern "C" fn(_, _) -> _,
                );
                builder.add_method(
                    sel!(isAccessibilityElement),
                    is_accessibility_element as unsafe extern "C" fn(_, _) -> _,
                );
                builder.add_method(
                    sel!(accessibilityElements),
                    accessibility_elements as unsafe extern "C" fn(_, _) -> _,
                );
                builder.add_method(
                    sel!(accessibilityHitTest:withEvent:),
                    accessibility_hit_test as unsafe extern "C" fn(_, _, _, _) -> _,
                );
                builder.add_method(
                    sel!(didMoveToWindow),
                    did_move_to_window as unsafe extern "C" fn(_, _),
                );
            }
            let class = builder.register();
            subclasses.push((prev_class, class));
            Ok(class)
        }
    }
}

/// Uses dynamic Objective-C subclassing to implement the `UIView`
/// accessibility methods when normal subclassing isn't an option.
pub struct SubclassingAdapter {
    view: Retained<UIView>,
    associated: Retained<AssociatedObject>,
}

impl SubclassingAdapter {
    /// Create an adapter that dynamically subclasses the specified view.
    /// This must be done before the view is shown or focused for
    /// the first time, and before anything observes the view with
    /// key-value observing.
    ///
    /// All handlers will always be called on the main thread.
    ///
    /// # Safety
    ///
    /// `view` must be a valid, unreleased pointer to a `UIView`.
    ///
    /// # Errors
    ///
    /// Where AccessKit panics: see [`Error`].
    pub unsafe fn new(
        view: *mut c_void,
        activation_handler: impl 'static + ActivationHandler,
        action_handler: impl 'static + ActionHandler,
        deactivation_handler: impl 'static + DeactivationHandler,
    ) -> Result<Self, Error> {
        let view = view as *mut UIView;
        // SAFETY: the caller passes a valid `UIView` pointer (or null, refused here).
        let retained_view = unsafe { Retained::retain(view) }.ok_or(Error::NullView)?;
        Self::new_internal(
            retained_view,
            activation_handler,
            action_handler,
            deactivation_handler,
        )
    }

    fn new_internal(
        retained_view: Retained<UIView>,
        activation_handler: impl 'static + ActivationHandler,
        action_handler: impl 'static + ActionHandler,
        deactivation_handler: impl 'static + DeactivationHandler,
    ) -> Result<Self, Error> {
        let mtm = MainThreadMarker::new().ok_or(Error::NotMainThread)?;
        let view = Retained::as_ptr(&retained_view) as *mut UIView;
        if associated_object(&retained_view).is_some() {
            return Err(Error::AlreadyInstantiated(view.cast()));
        }
        // A previous adapter may have left its subclass on the view,
        // if key-value observing had subclassed it in turn.
        let installed = installed_subclass(&retained_view);
        if installed.is_none() {
            // Key-value observing crashes when it adds or removes an observer
            // while our subclass sits on top of its own.
            // SAFETY: `class` takes no arguments and returns the class the view reports.
            let reported_class: &AnyClass = unsafe { msg_send![view, class] };
            let actual_class = runtime_class(&retained_view);
            if !std::ptr::eq(reported_class, actual_class) {
                return Err(Error::ObservedView {
                    view: view.cast(),
                    class: actual_class.name().to_string_lossy().into_owned(),
                    reported: reported_class.name().to_string_lossy().into_owned(),
                });
            }
        }
        // SAFETY: `retained_view` keeps the view alive for the adapter's whole life.
        let adapter = unsafe {
            Adapter::new(
                view as *mut c_void,
                activation_handler,
                action_handler,
                deactivation_handler,
            )
        }?;
        let (prev_class, subclass) = match installed {
            Some(installed) => installed,
            None => {
                let prev_class = runtime_class(&retained_view);
                (prev_class, subclass_of(prev_class)?)
            }
        };
        let associated = AssociatedObject::new(adapter, prev_class, mtm);
        // SAFETY: the view retains the associated object until `drop` clears the key.
        unsafe {
            objc_setAssociatedObject(
                view as *mut _,
                associated_object_key(),
                Retained::as_ptr(&associated) as *mut _,
                OBJC_ASSOCIATION_RETAIN_NONATOMIC,
            )
        };
        // SAFETY: Changing the view's class is only safe because
        // the subclass doesn't add any instance variables;
        // it uses an associated object instead.
        if installed.is_none() {
            unsafe { object_setClass(view as *mut _, (subclass as *const AnyClass).cast()) };
        }
        let result = Self {
            view: retained_view,
            associated,
        };
        // UIKit won't replay `didMoveToWindow` for a view that is already
        // attached to its window; catch up manually.
        if result.view.window().is_some()
            && let Some(events) = result.associated.ivars().adapter.view_did_appear()
        {
            events.raise();
        }
        Ok(result)
    }

    /// Create an adapter that dynamically subclasses the root view
    /// of the specified window.
    ///
    /// All handlers will always be called on the main thread.
    ///
    /// # Safety
    ///
    /// `window` must be a valid, unreleased pointer to a `UIWindow`.
    ///
    /// # Errors
    ///
    /// [`Error::NoRootViewController`] or [`Error::NoRootView`] if the specified window doesn't currently have
    /// a root view controller with a view (AccessKit panics), and the errors of [`SubclassingAdapter::new`].
    pub unsafe fn for_window(
        window: *mut c_void,
        activation_handler: impl 'static + ActivationHandler,
        action_handler: impl 'static + ActionHandler,
        deactivation_handler: impl 'static + DeactivationHandler,
    ) -> Result<Self, Error> {
        // SAFETY: the caller passes a valid `UIWindow` pointer (or null, refused here).
        let window = unsafe { (window as *const UIWindow).as_ref() }.ok_or(Error::NullView)?;
        let root_view_controller = window
            .rootViewController()
            .ok_or(Error::NoRootViewController)?;
        let retained_view = root_view_controller.view().ok_or(Error::NoRootView)?;
        Self::new_internal(
            retained_view,
            activation_handler,
            action_handler,
            deactivation_handler,
        )
    }

    /// If and only if the tree has been initialized, call the provided function
    /// and apply the resulting update. Note: If the caller's implementation of
    /// [`ActivationHandler::request_initial_tree`] initially returned `None`,
    /// the [`TreeUpdate`] returned by the provided function must contain
    /// a full tree.
    ///
    /// If a [`QueuedEvents`] instance is returned, the caller must call
    /// [`QueuedEvents::raise`] on it.
    pub fn update_if_active(
        &self,
        update_factory: impl FnOnce() -> TreeUpdate,
    ) -> Option<QueuedEvents> {
        self.associated
            .ivars()
            .adapter
            .update_if_active(update_factory)
    }
}

impl Drop for SubclassingAdapter {
    fn drop(&mut self) {
        let prev_class = self.associated.ivars().prev_class;
        let view = Retained::as_ptr(&self.view) as *mut UIView;
        // SAFETY: clearing our own key releases the associated object.
        unsafe {
            objc_setAssociatedObject(
                view as *mut _,
                associated_object_key(),
                std::ptr::null_mut(),
                OBJC_ASSOCIATION_RETAIN_NONATOMIC,
            )
        };
        // Key-value observing may have subclassed our subclass in turn,
        // and resetting the class would then break those observers.
        // Our subclass is harmless without the associated object.
        let is_our_subclass = SUBCLASSES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|entry| std::ptr::eq(entry.1, runtime_class(&self.view)));
        if is_our_subclass {
            // SAFETY: `prev_class` is the view's original class; our subclass added no instance variables.
            unsafe { object_setClass(view as *mut _, (prev_class as *const AnyClass).cast()) };
        }
    }
}
