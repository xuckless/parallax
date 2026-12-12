//! Islands in a SwiftUI or UIKit app: the C functions its Swift calls
//! (crates/parallax/apple/ParallaxNativeIsland.swift, whose `parallax_native_islands.h` this mirrors). Main thread
//! only, as everything UIKit.

use std::{
    cell::OnceCell,
    ffi::{CStr, CString, c_char, c_void},
    ptr::null_mut,
    rc::Rc,
};

use gpui::{
    AnyWindowHandle, App, Application, ApplicationHandle, Bounds, Pixels, WindowVisibility, point,
    px, size,
};

use super::{Host, NativeIslandMessage, NativeIslandTableRow, State, Tell, close};
use crate::{
    platform::embedded::{self, Placed, set_window_visibility},
    visibility_lifecycle::ScreenProximity,
};

/// `ParallaxNativeIslands` in the header.
#[repr(C)]
pub struct Calls {
    open: unsafe extern "C" fn(*const c_char, *const c_char, *mut c_void, Hear) -> i32,
    moved: extern "C" fn(i32, Rect, Rect),
    send: unsafe extern "C" fn(i32, *const c_char, *const c_char),
    close: extern "C" fn(i32),
}

/// `ParallaxNativeIslandHear`: the island's context, a [`code`], and what the code says the rest is.
type Hear = unsafe extern "C" fn(*mut c_void, i32, *mut c_void, *const c_char, *const c_char);

/// `ParallaxNativeIslandRect`, in points, in the host window's coordinates.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl From<Rect> for Bounds<Pixels> {
    fn from(rect: Rect) -> Self {
        Bounds {
            origin: point(px(rect.x as f32), px(rect.y as f32)),
            size: size(px(rect.width as f32), px(rect.height as f32)),
        }
    }
}

/// The Swift view that holds an island.
pub(super) struct Place {
    context: *mut c_void,
    hear: Hear,
}

impl Place {
    pub(super) fn tell(&self, tell: Tell) {
        // `ParallaxNativeIslandTold` in the header, with what each carries.
        let (code, controller, name, json) = match tell {
            Tell::Waiting => (0, null_mut(), "", ""),
            Tell::Place(controller) => (1, controller.as_ptr(), "", ""),
            Tell::Live => (2, null_mut(), "", ""),
            Tell::Failed(why) => (3, null_mut(), "", why),
            Tell::Message { name, json } => (4, null_mut(), name, json),
        };
        let (Ok(name), Ok(json)) = (CString::new(name), CString::new(json)) else {
            return log::error!("parallax: a message with a zero byte in it is dropped");
        };
        // SAFETY: `open`'s contract: the context outlives the island, whose `close` drops this, and the Swift side
        // copies the strings and retains the controller before it returns.
        unsafe { (self.hear)(self.context, code, controller, name.as_ptr(), json.as_ptr()) };
    }
}

thread_local! {
    /// The running app, held for the life of the process (dropping it ends it). A thread-local for [`super::HOST`]'s
    /// reason.
    static APP: OnceCell<ApplicationHandle> = const { OnceCell::new() };
}

/// The app's islands, for the host's Swift: what `parallax_native_islands` in the app's library returns. GPUI starts at
/// the first island, not here.
pub fn calls(rows: &'static [NativeIslandTableRow], launch: fn(&mut App)) -> *const Calls {
    static CALLS: Calls = Calls {
        open,
        moved,
        send,
        close: closed,
    };
    Host::install(rows, launch);
    &CALLS
}

/// The host's C string; empty for null.
///
/// # Safety
/// `text` is null or a live C string.
unsafe fn read(text: *const c_char) -> String {
    if text.is_null() {
        return String::new();
    }
    // SAFETY: the caller's.
    unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned()
}

/// # Safety
/// `name` and `args` are C strings or null; `hear` may be called with `context` until `close`.
unsafe extern "C" fn open(
    name: *const c_char,
    args: *const c_char,
    context: *mut c_void,
    hear: Hear,
) -> i32 {
    let Some(host) = Host::current() else {
        return 0;
    };
    APP.with(|app| {
        app.get_or_init(|| {
            let host = host.clone();
            Application::with_platform(embedded::platform())
                .run_embedded(move |cx| host.launched(cx))
        });
    });
    // SAFETY: this function's contract.
    let (name, args) = unsafe { (read(name), read(args)) };
    host.add(&name, args, Place { context, hear }).unwrap_or(0)
}

extern "C" fn moved(island: i32, bounds: Rect, seen: Rect) {
    if let Some(host) = Host::current() {
        host.moved(island, bounds.into(), seen.into());
    }
}

/// # Safety
/// `name` and `json` are C strings or null.
unsafe extern "C" fn send(island: i32, name: *const c_char, json: *const c_char) {
    if let Some(host) = Host::current() {
        // SAFETY: this function's contract.
        let (name, payload_json) = unsafe { (read(name), read(json)) };
        host.message(island, NativeIslandMessage { name, payload_json });
    }
}

extern "C" fn closed(island: i32) {
    if let Some(host) = Host::current() {
        host.remove(island);
    }
}

pub(super) fn mount(host: &Host, island: &Rc<State>, mount: i32) {
    let island = island.clone();
    host.later(move |cx| {
        if let Some(host) = island.host.upgrade() {
            host.open(&island, mount, cx);
        }
    });
}

/// The window is open: the host places its view controller.
pub(super) fn opened(island: &Rc<State>, window: AnyWindowHandle, cx: &mut App) {
    match placed(window, cx) {
        Some(placed) => {
            island.tell(Tell::Place(placed.controller));
            // It may have left sight while its window opened.
            if let Some(host) = island.host.upgrade() {
                show(&host, island);
            }
        }
        None => island.broke("the window has no view controller"),
    }
}

fn placed(window: AnyWindowHandle, cx: &mut App) -> Option<Placed> {
    window
        .update(cx, |_, window, _| Placed::of(window))
        .ok()
        .flatten()
}

/// The window draws while its island is near or in sight.
pub(super) fn show(host: &Host, island: &Rc<State>) {
    let (Some(app), island) = (host.app.get(), island.clone()) else {
        return;
    };
    // Not `later`: the window hears of its sight in an update of its own.
    app.spawn(async move |cx| {
        let Some(window) = island.window.get() else {
            return;
        };
        let sight = match island.sight.get() {
            ScreenProximity::Far => WindowVisibility::Hidden,
            ScreenProximity::Near | ScreenProximity::Visible => WindowVisibility::Visible,
        };
        if let Some(placed) = cx.update(|cx| placed(window, cx)) {
            set_window_visibility(placed.view, sight);
        }
    })
    .detach();
}

pub(super) fn unmount(host: &Host, island: &Rc<State>) {
    if let Some(window) = island.window.take() {
        host.later(move |cx| close(window, cx));
    }
}
