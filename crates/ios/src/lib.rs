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
//!   `accessibilityHitTest:`) from your `UIView` subclass to the adapter.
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
//! fixes from AccessKit's main ported in. Off iOS the crate is empty. How it works: `docs/ios-a11y.md`.

#![cfg(target_os = "ios")]
#![deny(unsafe_op_in_unsafe_fn)]

mod container;
mod context;
mod custom_action;
mod filters;
mod node;
mod text_input;
mod util;

mod adapter;
pub use adapter::Adapter;

mod event;
pub use event::QueuedEvents;

mod subclass;
pub use subclass::SubclassingAdapter;

mod host;
pub use host::host_factory;

pub use objc2_core_foundation::CGPoint;
pub use objc2_foundation::{NSArray, NSInteger, NSObject};

/// Why an adapter could not be created. AccessKit panics in these cases; Parallax returns them (AGENTS.md, Errors).
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the view pointer is null")]
    NullView,
    #[error("adapters must be created on the main thread")]
    NotMainThread,
    #[error("subclassing adapter already instantiated on view {0:?}")]
    AlreadyInstantiated(*mut std::ffi::c_void),
    #[error(
        "view {view:?} is already observed with key-value observing (its class {class} reports itself as {reported}); create the subclassing adapter before anything observes the view"
    )]
    ObservedView {
        view: *mut std::ffi::c_void,
        class: String,
        reported: String,
    },
    #[error("the Objective-C runtime refused to create class {0}")]
    SubclassNotCreated(String),
    #[error("window has no root view controller")]
    NoRootViewController,
    #[error("root view controller has no view")]
    NoRootView,
}
