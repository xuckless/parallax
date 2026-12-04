//! The Objective-C calls both Apple shells make on their colour class (`NSColor`, `UIColor`), as react-native's
//! RCTConvert does: ask whether the class has a getter, then call it.

use std::ffi::CString;

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, MessageReceiver as _, Sel};

fn selector(name: &str) -> Option<Sel> {
    Some(Sel::register(&CString::new(name).ok()?))
}

/// `+[class respondsToSelector:]`.
pub(super) fn responds(class: &AnyClass, name: &str) -> bool {
    // SAFETY: `respondsToSelector:` takes a selector and returns a BOOL, on every class.
    selector(name).is_some_and(|sel| unsafe { msg_send![class, respondsToSelector: sel] })
}

/// `[class name]`, retained, for a getter `responds` accepted: RN's maps list only colour getters, which take no
/// arguments and return one object (an NSColor or UIColor, or an NSArray of them for the indexed rows).
pub(super) fn class_getter(class: &AnyClass, name: &str) -> Option<Retained<AnyObject>> {
    let sel = selector(name)?;
    // SAFETY: the caller checked with `responds` that the class has this no-argument getter.
    let object = unsafe { class.send_message::<(), *mut AnyObject>(sel, ()) };
    // SAFETY: a getter's result is a valid (autoreleased) object or nil.
    unsafe { Retained::retain(object) }
}
