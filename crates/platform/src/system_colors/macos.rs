//! macOS's shell: react-native-macos's `NSColor` names (`apple_names.rs`), each colour converted to sRGB inside the
//! window view's effective appearance (`performAsCurrentDrawingAppearance`, so a dynamic colour resolves for that
//! window's light, dark and high-contrast appearance); contrast is `accessibilityDisplayShouldIncreaseContrast`.
//! Changes: `NSSystemColorsDidChangeNotification` (the accent) and the workspace's
//! `NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification` (contrast), both on the main queue.

use std::cell::Cell;
use std::ffi::CString;
use std::ptr::NonNull;

use block2::RcBlock;
use futures::channel::mpsc::UnboundedSender;
use gpui::{App, Hsla, Rgba, Window};
use objc2::rc::Retained;
use objc2::runtime::{
    AnyClass, AnyObject, MessageReceiver as _, NSObjectProtocol, ProtocolObject, Sel,
};
use objc2::{ClassType as _, msg_send};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization as _, NSColor, NSColorSpace,
    NSSystemColorsDidChangeNotification, NSView, NSWorkspace,
    NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
};
use objc2_foundation::{NSArray, NSNotification, NSNotificationCenter, NSOperationQueue};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::apple_names::{self, Read};
use super::{Contrast, Signal, roles};

#[derive(Debug, Clone, Copy)]
pub(super) struct State;

/// Nothing to keep: every read asks AppKit.
pub(super) const INITIAL: State = State;

/// The NSView GPUI draws `window` into.
fn view(window: &Window) -> Option<&NSView> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        // SAFETY: GPUI's macOS window hands out its live NSView, which outlives the `&Window` borrow.
        RawWindowHandle::AppKit(handle) => {
            Some(unsafe { handle.ns_view.cast::<NSView>().as_ref() })
        }
        _ => None,
    }
}

fn selector(name: &str) -> Option<Sel> {
    Some(Sel::register(&CString::new(name).ok()?))
}

/// `+[NSColor respondsToSelector:]`, as RCTConvert asks.
fn responds(class: &AnyClass, name: &str) -> bool {
    // SAFETY: `respondsToSelector:` takes a selector and returns a BOOL, on every class.
    selector(name).is_some_and(|sel| unsafe { msg_send![class, respondsToSelector: sel] })
}

pub(super) fn read(window: &Window, _: &State, name: &str) -> Option<Hsla> {
    read_in(&view(window)?.effectiveAppearance(), name)
}

/// `name` resolved under `appearance`: the window's, or a named one in the tests.
fn read_in(appearance: &NSAppearance, name: &str) -> Option<Hsla> {
    let class = NSColor::class();
    let color: Retained<NSColor> =
        match apple_names::read(apple_names::MACOS, name, |sel| responds(class, sel))? {
            Read::Argb(argb) => return Some(roles::argb(argb)),
            Read::Selector {
                selector: name,
                index,
            } => {
                let sel = selector(name)?;
                // SAFETY: `responds` checked the class has this selector; RN's map lists only colour getters, which
                // take no arguments and return an NSColor, or an NSArray of them for the indexed rows.
                let object = unsafe { class.send_message::<(), *mut AnyObject>(sel, ()) };
                // SAFETY: a getter's result is a valid (autoreleased) object or nil.
                let object = unsafe { Retained::retain(object) }?;
                match index {
                    Some(index) => {
                        let colors = object.downcast::<NSArray>().ok()?;
                        (index < colors.count())
                            .then(|| colors.objectAtIndex(index))?
                            .downcast::<NSColor>()
                            .ok()?
                    }
                    None => object.downcast::<NSColor>().ok()?,
                }
            }
        };
    let rgba = Cell::new(None);
    let resolve = RcBlock::new(|| {
        let srgb = color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace());
        rgba.set(srgb.map(|c| Rgba {
            r: c.redComponent() as f32,
            g: c.greenComponent() as f32,
            b: c.blueComponent() as f32,
            a: c.alphaComponent() as f32,
        }));
    });
    appearance.performAsCurrentDrawingAppearance(&resolve);
    rgba.get().map(Hsla::from)
}

pub(super) fn contrast(_: &Window, _: &State) -> Contrast {
    match NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast() {
        true => Contrast::More,
        false => Contrast::Standard,
    }
}

/// A notification center and the observer token it returned.
type Observer = (
    Retained<NSNotificationCenter>,
    Retained<ProtocolObject<dyn NSObjectProtocol>>,
);

/// The two notification observers; dropping them removes both.
pub(super) struct Watch {
    observers: [Observer; 2],
}

impl Drop for Watch {
    fn drop(&mut self) {
        for (center, observer) in &self.observers {
            // SAFETY: `observer` is the token this center returned from `addObserverForName:…`.
            unsafe { center.removeObserver(observer.as_ref()) };
        }
    }
}

pub(super) fn watch(_: &Window, _: &App, send: UnboundedSender<Signal>) -> Watch {
    let changed = RcBlock::new(move |_: NonNull<NSNotification>| {
        let _ = send.unbounded_send(Signal::Os(State));
    });
    let queue = NSOperationQueue::mainQueue();
    let observe = |center: Retained<NSNotificationCenter>, name| {
        // SAFETY: the block only sends on a channel; the main queue runs it on the main thread, where GPUI runs.
        let observer = unsafe {
            center.addObserverForName_object_queue_usingBlock(
                Some(name),
                None,
                Some(&queue),
                &changed,
            )
        };
        (center, observer)
    };
    // SAFETY: AppKit's notification names are immutable NSString constants.
    let (colors, display) = unsafe {
        (
            NSSystemColorsDidChangeNotification,
            NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
        )
    };
    Watch {
        observers: [
            observe(NSNotificationCenter::defaultCenter(), colors),
            observe(NSWorkspace::sharedWorkspace().notificationCenter(), display),
        ],
    }
}

#[cfg(test)]
mod tests {
    use objc2_app_kit::{NSAppearanceNameAqua, NSAppearanceNameDarkAqua};

    use super::*;

    /// AppKit's own appearances, no window server needed: what a window in light or dark mode resolves to.
    fn appearance(dark: bool) -> Retained<NSAppearance> {
        // SAFETY: AppKit's appearance names are immutable NSString constants.
        let name = unsafe {
            match dark {
                false => NSAppearanceNameAqua,
                true => NSAppearanceNameDarkAqua,
            }
        };
        NSAppearance::appearanceNamed(name).expect("AppKit has its Aqua and DarkAqua appearances")
    }

    #[test]
    fn names_resolve_per_appearance() {
        let lightness = |name: &str, dark| read_in(&appearance(dark), name).map(|color| color.l);
        // (row name, NSColor name, whether the light appearance's colour is the lighter one)
        let rows = [
            (
                "label: dark text on light, light on dark",
                "labelColor",
                false,
            ),
            ("swift alias", "label", false),
            (
                "window background: light on light",
                "windowBackgroundColor",
                true,
            ),
        ];
        for (row, name, light_is_lighter) in rows {
            let (light, dark) = (lightness(name, false), lightness(name, true));
            assert!(
                light.is_some() && dark.is_some(),
                "{row}: {light:?} {dark:?}"
            );
            assert_eq!(
                light > dark,
                light_is_lighter,
                "{row}: light {light:?}, dark {dark:?}"
            );
        }
    }

    #[test]
    fn accent_resolves_and_unknown_names_do_not() {
        assert!(
            read_in(&appearance(false), "controlAccentColor").is_some(),
            "controlAccentColor"
        );
        assert!(
            read_in(&appearance(true), "alternatingOddContentBackgroundColor").is_some(),
            "an indexed name"
        );
        assert_eq!(
            read_in(&appearance(false), "notAColor"),
            None,
            "unknown name"
        );
        assert_eq!(
            read_in(&appearance(false), "systemBackgroundColor"),
            None,
            "an iOS name"
        );
    }
}
