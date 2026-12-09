// Ported from AccessKit/accesskit platforms/ios/src/lib.rs @ accesskit_ios-v0.1.2 (c88605b9).
// Copyright 2026 The AccessKit Authors. MIT OR Apache-2.0, see third_party/accesskit/ and third_party/accesskit/PORTED.md.

// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

//! iOS adapter for AccessKit.
//!
//! This crate provides two adapters for exposing an AccessKit accessibility
//! tree to iOS via UIKit's accessibility API:
//!
//! - [`Adapter`] is the low-level adapter. It gives you full control over
//!   when the accessibility tree is initialized and updated, but requires you
//!   to manually forward UIKit accessibility methods
//!   (`isAccessibilityElement`, `accessibilityElements`,
//!   `accessibilityHitTest:withEvent:`) from your `UIView` subclass to the adapter.
//!   Use this when you own the `UIView` subclass and can override these
//!   methods directly.
//!
//! - [`SubclassingAdapter`] wraps [`Adapter`] and uses dynamic Objective-C
//!   subclassing to automatically override the accessibility methods on an
//!   existing `UIView`. Use this when you cannot subclass the view yourself,
//!   for example when integrating with a framework that creates views on your
//!   behalf.
//!
//! Parallax: this is `accesskit_ios` moved to objc2 0.6 (what `gpui_ios` uses), on AccessKit 0.24, with the iOS
//! fixes from AccessKit's main ported in. Off iOS the crate is empty. How it works: `docs/ios-a11y.md`. Its public face
//! is [`host_factory`], which `parallax-platform` installs on `gpui_ios`; the adapters are hidden, public only for the
//! ported tests in tests/integration (apps never name this crate).

#![cfg(target_os = "ios")]
#![deny(unsafe_op_in_unsafe_fn)]
#![warn(missing_docs)]

mod container;
mod context;
mod custom_action;
mod filters;
mod node;
mod text_input;
mod util;

mod adapter;
#[doc(hidden)]
pub use adapter::Adapter;

mod event;
#[doc(hidden)]
pub use event::QueuedEvents;

mod subclass;
#[doc(hidden)]
pub use subclass::SubclassingAdapter;

mod host;
pub use host::host_factory;

#[doc(hidden)]
pub use objc2_core_foundation::CGPoint;
#[doc(hidden)]
pub use objc2_foundation::{NSArray, NSInteger, NSObject};

/// Why an adapter could not be created. AccessKit panics in these cases; Parallax returns them (AGENTS.md, Errors).
/// More variants may come in any release.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The view pointer is null.
    #[error("the view pointer is null")]
    NullView,
    /// Called off the main thread.
    #[error("adapters must be created on the main thread")]
    NotMainThread,
    /// The view already has a subclassing adapter.
    #[error("subclassing adapter already instantiated on view {0:?}")]
    AlreadyInstantiated(*mut std::ffi::c_void),
    /// Something observes the view with key-value observing already.
    #[error(
        "view {view:?} is already observed with key-value observing (its class {class} reports itself as {reported}); create the subclassing adapter before anything observes the view"
    )]
    ObservedView {
        /// The view.
        view: *mut std::ffi::c_void,
        /// Its class.
        class: String,
        /// The class it reports itself as.
        reported: String,
    },
    /// The Objective-C runtime refused to create the subclass (named).
    #[error("the Objective-C runtime refused to create class {0}")]
    SubclassNotCreated(String),
    /// The window has no root view controller.
    #[error("window has no root view controller")]
    NoRootViewController,
    /// The root view controller has no view.
    #[error("root view controller has no view")]
    NoRootView,
}
