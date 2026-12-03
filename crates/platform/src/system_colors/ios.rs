//! iOS's shell: RCTConvert's order, an asset catalog colour (`UIColor colorNamed:`) first, then React Native's
//! `UIColor` semantic names (`apple_names.rs`), each resolved with the window view's trait collection (light, dark,
//! elevated, high contrast). Contrast is the trait collection's `accessibilityContrast` ("Increase Contrast", the
//! same switch as `UIAccessibilityDarkerSystemColorsEnabled`). No watcher: gpui_ios reports every colour-appearance
//! trait change (style and contrast) as an appearance change, which `observe_system_colors` already observes.

use std::ffi::CString;

use futures::channel::mpsc::UnboundedSender;
use gpui::{App, Hsla, Rgba, Window};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, MessageReceiver as _, Sel};
use objc2::{ClassType as _, msg_send};
use objc2_foundation::NSString;
use objc2_ui_kit::{
    UIAccessibilityContrast, UIColor, UITraitCollection, UITraitEnvironment as _, UIView,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::apple_names::{self, Read};
use super::{Contrast, Signal, roles};

#[derive(Debug, Clone, Copy)]
pub(super) struct State;

/// Nothing to keep: every read asks UIKit.
pub(super) const INITIAL: State = State;

/// The trait collection of the UIView GPUI draws `window` into.
fn traits(window: &Window) -> Option<Retained<UITraitCollection>> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::UiKit(handle) => {
            // SAFETY: GPUI's iOS window hands out its live UIView, which outlives the `&Window` borrow; GPUI runs on
            // the main thread, where UIView may be used.
            let view = unsafe { handle.ui_view.cast::<UIView>().as_ref() };
            Some(view.traitCollection())
        }
        _ => None,
    }
}

fn selector(name: &str) -> Option<Sel> {
    Some(Sel::register(&CString::new(name).ok()?))
}

/// `+[UIColor respondsToSelector:]`, as RCTConvert asks.
fn responds(class: &AnyClass, name: &str) -> bool {
    // SAFETY: `respondsToSelector:` takes a selector and returns a BOOL, on every class.
    selector(name).is_some_and(|sel| unsafe { msg_send![class, respondsToSelector: sel] })
}

/// RCTColorFromSemanticColorName: the class selector's colour (or its array's `index`), or the fallback ARGB.
fn semantic(name: &str) -> Option<Result<Retained<UIColor>, u32>> {
    let class = UIColor::class();
    match apple_names::read(apple_names::IOS, name, |sel| responds(class, sel))? {
        Read::Argb(argb) => Some(Err(argb)),
        Read::Selector {
            selector: name,
            index,
        } => {
            let sel = selector(name)?;
            // SAFETY: `responds` checked the class has this selector; RN's iOS map lists only colour getters, which
            // take no arguments and return a UIColor (its map has no indexed iOS rows).
            let object = unsafe { class.send_message::<(), *mut AnyObject>(sel, ()) };
            // SAFETY: a getter's result is a valid (autoreleased) object or nil.
            let object = unsafe { Retained::retain(object) }?;
            match index {
                Some(_) => None,
                None => object.downcast::<UIColor>().ok().map(Ok),
            }
        }
    }
}

pub(super) fn read(window: &Window, _: &State, name: &str) -> Option<Hsla> {
    let color = match UIColor::colorNamed(&NSString::from_str(name)) {
        Some(color) => color,
        None => match semantic(name)? {
            Ok(color) => color,
            Err(argb) => return Some(roles::argb(argb)),
        },
    };
    let traits = traits(window)?;
    let color = color.resolvedColorWithTraitCollection(&traits);
    let (mut r, mut g, mut b, mut a) = (0., 0., 0., 0.);
    // SAFETY: four valid out-pointers; UIKit writes the colour's sRGB components (extended range is clamped by GPUI).
    let converted = unsafe { color.getRed_green_blue_alpha(&mut r, &mut g, &mut b, &mut a) };
    converted.then(|| {
        Hsla::from(Rgba {
            r: r as f32,
            g: g as f32,
            b: b as f32,
            a: a as f32,
        })
    })
}

pub(super) fn contrast(window: &Window, _: &State) -> Contrast {
    // SAFETY: read on the main thread (GPUI's), from the window view's own trait collection.
    let high = traits(window).is_some_and(
        |traits| unsafe { traits.accessibilityContrast() } == UIAccessibilityContrast::High,
    );
    match high {
        true => Contrast::More,
        false => Contrast::Standard,
    }
}

/// Nothing to remove: trait changes reach GPUI's appearance observer.
pub(super) struct Watch;

pub(super) fn watch(_: &Window, _: &App, _: UnboundedSender<Signal>) -> Watch {
    Watch
}
