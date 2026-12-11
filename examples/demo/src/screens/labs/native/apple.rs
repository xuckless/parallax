//! macOS and iOS (docs/native-view-apple.md): an `NSView` / `UIView` recoloured by a 60 Hz `NSTimer` on the main
//! run loop, with no GPUI frame; its tick count is the card's view frame count. Ported from examples/native-view's
//! apple.rs, its hues kept to Paraphrase's violet, magenta and orange. iOS adds a `UITextField` as a second native
//! view (from examples/native-view's apple/typing.rs): GPUI takes every touch, so a tap on it focuses its handle and
//! makes it first responder, and focus leaving it resigns it.

use std::{ffi::CStr, ptr::NonNull, sync::OnceLock};

use objc2::{
    class, msg_send,
    rc::Retained,
    runtime::{AnyClass, AnyObject, ClassBuilder, Sel},
    sel,
};
use parallax::gpui::{App, NativeView, Window, rgb};

use super::{GROUND, Native};

/// The view's hue sweeps back and forth across these degrees: violet through magenta to the accent's orange (past
/// 360 wraps to red).
const HUES: std::ops::Range<f32> = 265.0..375.0;
/// The native view's own frame rate: one recolour per timer tick.
const NATIVE_FPS: f64 = 60.;
const TICKS: &CStr = c"ticks";

#[cfg(target_os = "macos")]
const SUPERCLASS: &CStr = c"NSView";
#[cfg(target_os = "ios")]
const SUPERCLASS: &CStr = c"UIView";

pub fn make(window: &mut Window, cx: &mut App) -> Result<Native, String> {
    let view = new_view()?;
    // SAFETY: `view` is a live, parentless NSView / UIView, on the main thread.
    let native_view = unsafe { NativeView::new(NonNull::from(&*view).cast(), window, cx) }
        .map_err(|error| format!("{error:#}"))?;
    native_view.set_background(rgb(GROUND), cx);
    native_view.set_accessibility_label("A native view changing colour by itself");
    #[cfg(target_os = "ios")]
    let extra = Some(field::make(window, cx)?);
    #[cfg(target_os = "macos")]
    let extra = None;
    let ticking = view.clone();
    Ok(Native {
        view: native_view,
        frames: Some(Box::new(move || ticks(&ticking))),
        extra,
        _keep: Box::new(view),
    })
}

/// Makes the native view and starts its 60 Hz recolour timer.
fn new_view() -> Result<Retained<AnyObject>, String> {
    let class = view_class().ok_or("cannot make the Labs view class")?;
    // SAFETY: `class` is an NSView / UIView subclass built below; `NSTimer` and `NSRunLoop` are Foundation's, on the
    // main thread.
    unsafe {
        let view: Retained<AnyObject> = msg_send![class, new];
        #[cfg(target_os = "macos")]
        let _: () = msg_send![&*view, setWantsLayer: true];
        let timer: Retained<AnyObject> = msg_send![
            class!(NSTimer),
            timerWithTimeInterval: 1. / NATIVE_FPS,
            target: &*view,
            selector: sel!(tick:),
            userInfo: std::ptr::null::<AnyObject>(),
            repeats: true
        ];
        // Common modes: the view keeps changing while a scroll or a macOS live resize tracks.
        let run_loop: Retained<AnyObject> = msg_send![class!(NSRunLoop), mainRunLoop];
        let common_modes: Retained<AnyObject> = msg_send![
            class!(NSString),
            stringWithUTF8String: c"kCFRunLoopCommonModes".as_ptr()
        ];
        let _: () = msg_send![&*run_loop, addTimer: &*timer, forMode: &*common_modes];
        Ok(view)
    }
}

/// Native view frames so far.
fn ticks(view: &AnyObject) -> u64 {
    let Some(ivar) = view.class().instance_variable(TICKS) else {
        return 0;
    };
    // SAFETY: The ivar is the `u64` added in `view_class`, on the main thread.
    unsafe { *ivar.load_ptr::<u64>(view) }
}

fn view_class() -> Option<&'static AnyClass> {
    static CLASS: OnceLock<Option<&'static AnyClass>> = OnceLock::new();
    *CLASS.get_or_init(|| {
        let superclass = AnyClass::get(SUPERCLASS)?;
        let mut builder = ClassBuilder::new(c"ParaphraseLabsView", superclass)?;
        builder.add_ivar::<u64>(TICKS);
        // SAFETY: The function matches the selector's signature.
        unsafe {
            builder.add_method(sel!(tick:), tick as extern "C" fn(_, _, _));
        }
        Some(builder.register())
    })
}

/// Core Graphics' `CGColor`, opaque: objc2 checks a message's types in debug builds, and `-[NSColor CGColor]`
/// returns `^{CGColor=}`, which a `c_void` pointer (`^v`) is not.
#[cfg(target_os = "macos")]
#[repr(C)]
struct CgColor([u8; 0]);

// SAFETY: A reference to a `CgColor` is a `CGColorRef`, whose encoding is a pointer to the opaque struct `CGColor`.
#[cfg(target_os = "macos")]
unsafe impl objc2::encode::RefEncode for CgColor {
    const ENCODING_REF: objc2::encode::Encoding =
        objc2::encode::Encoding::Pointer(&objc2::encode::Encoding::Struct("CGColor", &[]));
}

/// One native frame: the next colour.
extern "C" fn tick(this: &AnyObject, _: Sel, _: *mut AnyObject) {
    let Some(ivar) = this.class().instance_variable(TICKS) else {
        return;
    };
    // SAFETY: The ivar is the view's `u64` tick count; colours are made and set on the main thread.
    unsafe {
        let ticks = &mut *ivar.load_ptr::<u64>(this);
        *ticks += 1;
        // Four seconds there and back.
        let phase = (*ticks as f32 / (NATIVE_FPS as f32 * 4.)).fract();
        let triangle = 1. - (2. * phase - 1.).abs();
        let [r, g, b] = hsv_to_rgb(HUES.start + (HUES.end - HUES.start) * triangle);
        #[cfg(target_os = "macos")]
        {
            let color: *mut AnyObject =
                msg_send![class!(NSColor), colorWithSRGBRed: r, green: g, blue: b, alpha: 1.0f64];
            let cg_color: *mut CgColor = msg_send![color, CGColor];
            let layer: *mut AnyObject = msg_send![this, layer];
            let _: () = msg_send![layer, setBackgroundColor: cg_color];
        }
        #[cfg(target_os = "ios")]
        {
            let color: *mut AnyObject =
                msg_send![class!(UIColor), colorWithRed: r, green: g, blue: b, alpha: 1.0f64];
            let _: () = msg_send![this, setBackgroundColor: color];
        }
    }
}

/// Saturation 0.85, value 0.9: bright, but not neon next to GPUI's flat colours.
fn hsv_to_rgb(hue: f32) -> [f64; 3] {
    let (s, v) = (0.85, 0.9);
    let h = hue.rem_euclid(360.) / 60.;
    let x = 1. - (h % 2. - 1.).abs();
    let [r, g, b] = match h as u32 {
        0 => [1., x, 0.],
        1 => [x, 1., 0.],
        2 => [0., 1., x],
        3 => [0., x, 1.],
        4 => [x, 0., 1.],
        _ => [1., 0., x],
    };
    [r, g, b].map(|c: f32| f64::from(v * (1. - s + s * c)))
}

/// iOS: a `UITextField` shown as a second native view.
#[cfg(target_os = "ios")]
mod field {
    use std::ptr::NonNull;

    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject, runtime::Bool};
    use parallax::gpui::{
        AnyElement, App, Focusable as _, InteractiveElement as _, IntoElement as _, MouseButton,
        NativeView, ParentElement as _, Styled as _, Window, div, px, rgb,
    };

    /// The field's fill, a raised grey on the near-black ground; also the underlay, so its square edges never show.
    const FILL: u32 = 0x16181c;
    const PLACEHOLDER: &std::ffi::CStr = c"A UIKit text field";

    /// The field's element maker: a 44 px row whose tap focuses the view's handle, then makes it first responder.
    pub fn make(
        window: &mut Window,
        cx: &mut App,
    ) -> Result<Box<dyn Fn(&mut Window, &mut App) -> AnyElement>, String> {
        let text_field = new_text_field();
        // SAFETY: `text_field` is a live, parentless UITextField, on the main thread.
        let view = unsafe { NativeView::new(NonNull::from(&*text_field).cast(), window, cx) }
            .map_err(|error| format!("{error:#}"))?;
        view.set_background(rgb(FILL), cx);
        view.set_accessibility_label("A UIKit text field");
        // Focus leaving the field for something that is not a GPUI text field leaves the UITextField first responder
        // (GPUI takes it back only for a field of its own), so it is resigned here.
        let resign = text_field.clone();
        let blur = window.on_focus_out(&view.focus_handle(cx), cx, move |_, _, _| {
            // SAFETY: A live UITextField, on the main thread.
            let _: Bool = unsafe { msg_send![&*resign, resignFirstResponder] };
        });
        Ok(Box::new(move |_, cx| {
            // The closure owns the subscription: it lives as long as the card's `Native`.
            let _ = &blur;
            let focus = view.focus_handle(cx);
            let text_field = text_field.clone();
            div()
                .id("labs-native-field")
                .h(px(44.))
                .w_full()
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    // The contract: focus the view's handle, then make the view first responder.
                    window.focus(&focus, cx);
                    // SAFETY: A live UITextField, on the main thread.
                    let _: Bool = unsafe { msg_send![&*text_field, becomeFirstResponder] };
                })
                .child(view.clone())
                .into_any_element()
        }))
    }

    /// A borderless, filled `UITextField` in Paraphrase's dark colours.
    fn new_text_field() -> Retained<AnyObject> {
        // SAFETY: UIKit's own class and setters, on the main thread; the strings live through each call.
        unsafe {
            let field: Retained<AnyObject> = msg_send![class!(UITextField), new];
            let fill: *mut AnyObject = msg_send![
                class!(UIColor),
                colorWithRed: 0x16 as f64 / 255.,
                green: 0x18 as f64 / 255.,
                blue: 0x1c as f64 / 255.,
                alpha: 1.0f64
            ];
            let _: () = msg_send![&*field, setBackgroundColor: fill];
            let white: *mut AnyObject = msg_send![class!(UIColor), whiteColor];
            let _: () = msg_send![&*field, setTextColor: white];
            let placeholder: Retained<AnyObject> =
                msg_send![class!(NSString), stringWithUTF8String: PLACEHOLDER.as_ptr()];
            let _: () = msg_send![&*field, setPlaceholder: &*placeholder];
            let _: () = msg_send![&*field, setAccessibilityLabel: &*placeholder];
            // NSTextAlignmentCenter.
            let _: () = msg_send![&*field, setTextAlignment: 1isize];
            field
        }
    }
}
