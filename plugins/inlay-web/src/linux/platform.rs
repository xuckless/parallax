//! The display, view, toplevel and input method this module gives WebKit (WPEPlatform's `WPEDisplay`, `WPEView`,
//! `WPEToplevel` and `WPEInputMethodContext`), as GObject types registered at run time. WebKit hands each frame to the
//! view's `render_buffer`: in a dmabuf of the formats the window's compositor takes, or, where it takes none, in shared
//! memory. The toplevel takes the size its inlay has. See
//! <https://webkitgtk.org/reference/wpe-platform-2.0/stable/> for the classes.
//!
//! Ported from expo/exact host/linux/web/src/platform.rs @ dab971559dfb6d46160f9fb068a512146c95b8cc. Copyright (c) 2026
//! 650 Industries, Inc. (Expo). MIT, see third_party/exact/LICENSE.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::OnceLock;

use parallax_inlay::linux::{DmabufFormat, Gpu};

use super::api::{self, Api, GType, GTypeInfo, GTypeQuery, Ptr, slots};
use super::engine::{self, api};

/// What the library's callbacks need, which carry no pointer of this module's. Set once, before any is called.
struct Platform {
    view: GType,
    toplevel: GType,
    input: GType,
    /// `WPEDRMDevice`, kept for good; null without a GPU.
    device: usize,
    formats: Vec<DmabufFormat>,
}

static PLATFORM: OnceLock<Platform> = OnceLock::new();

/// Registers the types once, after checking that the library's classes are the size this module's slots were taken
/// from, and makes the display.
pub fn display(api: &Api, gpu: Option<Gpu>) -> Result<Ptr, String> {
    // SAFETY: each `*_get_type` is the library's own, and each class_init writes only slots inside the class size
    // checked first; the device's path is copied.
    unsafe {
        let display = subclass(
            api,
            (api.wpe_display_get_type)(),
            slots::DISPLAY_CLASS,
            c"ParallaxWebDisplay",
            display_class_init,
        )?;
        let view = subclass(
            api,
            (api.wpe_view_get_type)(),
            slots::VIEW_CLASS,
            c"ParallaxWebView",
            view_class_init,
        )?;
        let toplevel = subclass(
            api,
            (api.wpe_toplevel_get_type)(),
            slots::TOPLEVEL_CLASS,
            c"ParallaxWebToplevel",
            toplevel_class_init,
        )?;
        let input = subclass(
            api,
            (api.wpe_input_method_context_get_type)(),
            slots::INPUT_CLASS,
            c"ParallaxWebInput",
            input_class_init,
        )?;
        let (device, formats) = match gpu {
            Some(gpu) => {
                let node = api::c(&gpu.device.to_string_lossy());
                let device = (api.wpe_drm_device_new)(node.as_ptr(), node.as_ptr());
                (device as usize, gpu.formats)
            }
            None => (0, Vec::new()),
        };
        PLATFORM.get_or_init(|| Platform {
            view,
            toplevel,
            input,
            device,
            formats,
        });
        let made = (api.g_object_new)(display, std::ptr::null::<c_char>());
        let mut error = std::ptr::null_mut();
        if made.is_null() || (api.wpe_display_connect)(made, &mut error) == 0 {
            return Err(format!("its display did not connect: {}", api.why(error)));
        }
        Ok(made)
    }
}

/// # Safety
/// `parent` is a registered class type.
unsafe fn subclass(
    api: &Api,
    parent: GType,
    expected: usize,
    name: &CStr,
    class_init: unsafe extern "C" fn(Ptr, Ptr),
) -> Result<GType, String> {
    let mut query = GTypeQuery {
        type_: 0,
        type_name: std::ptr::null(),
        class_size: 0,
        instance_size: 0,
    };
    // SAFETY: the caller's; `query` is written by GObject.
    let parent_name = unsafe {
        (api.g_type_query)(parent, &mut query);
        api::text(query.type_name)
    };
    if query.class_size as usize != expected {
        return Err(format!(
            "its {parent_name} class is {} bytes, not the {expected} of WPE WebKit 2.54",
            query.class_size
        ));
    }
    let info = GTypeInfo {
        class_size: query.class_size as u16,
        base_init: None,
        base_finalize: None,
        class_init: Some(class_init),
        class_finalize: None,
        class_data: std::ptr::null(),
        instance_size: query.instance_size as u16,
        n_preallocs: 0,
        instance_init: None,
        value_table: std::ptr::null(),
    };
    // SAFETY: a new type of the parent's sizes, whose class_init fills its slots.
    let made = unsafe { (api.g_type_register_static)(parent, name.as_ptr(), &info, 0) };
    if made == 0 {
        let name = name.to_string_lossy();
        return Err(format!("{name} could not be registered"));
    }
    Ok(made)
}

/// # Safety
/// `class` is a class of a size its slots were checked against, and each function has its slot's signature.
unsafe fn fill<const N: usize>(class: Ptr, functions: [(usize, *const c_void); N]) {
    for (offset, function) in functions {
        // SAFETY: the caller's.
        unsafe { *class.cast::<u8>().add(offset).cast::<*const c_void>() = function };
    }
}

unsafe extern "C" fn display_class_init(class: Ptr, _: Ptr) {
    // SAFETY: a `WPEDisplayClass`, whose size `subclass` checked.
    unsafe {
        fill(
            class,
            [
                (slots::DISPLAY_CONNECT, display_connect as *const c_void),
                (
                    slots::DISPLAY_CREATE_VIEW,
                    display_create_view as *const c_void,
                ),
                (
                    slots::DISPLAY_GET_PREFERRED_BUFFER_FORMATS,
                    display_get_preferred_buffer_formats as *const c_void,
                ),
                (
                    slots::DISPLAY_GET_DRM_DEVICE,
                    display_get_drm_device as *const c_void,
                ),
                (
                    slots::DISPLAY_CREATE_INPUT_METHOD_CONTEXT,
                    display_create_input_method_context as *const c_void,
                ),
                (
                    slots::DISPLAY_CREATE_TOPLEVEL,
                    display_create_toplevel as *const c_void,
                ),
            ],
        )
    }
}

/// The display connects to nothing: the window's connection is GPUI's.
unsafe extern "C" fn display_connect(_: Ptr, _: Ptr) -> c_int {
    1
}

/// A new object of one of this module's types, with the one property its class is made with.
fn make(of: impl FnOnce(&Platform) -> GType, property: &CStr, value: Ptr) -> Ptr {
    let Some(platform) = PLATFORM.get() else {
        return std::ptr::null_mut();
    };
    // SAFETY: a type registered here, and its parent's own construct property.
    unsafe {
        (api().g_object_new)(
            of(platform),
            property.as_ptr(),
            value,
            std::ptr::null::<c_char>(),
        )
    }
}

unsafe extern "C" fn display_create_view(display: Ptr) -> Ptr {
    make(|platform| platform.view, c"display", display)
}

unsafe extern "C" fn display_create_toplevel(display: Ptr, _max_views: u32) -> Ptr {
    make(|platform| platform.toplevel, c"display", display)
}

unsafe extern "C" fn display_create_input_method_context(_: Ptr, view: Ptr) -> Ptr {
    make(|platform| platform.input, c"view", view)
}

unsafe extern "C" fn display_get_drm_device(_: Ptr) -> Ptr {
    PLATFORM.get().map_or(0, |platform| platform.device) as Ptr
}

/// A new `WPEBufferFormats`, the caller's; null without a GPU.
unsafe extern "C" fn display_get_preferred_buffer_formats(_: Ptr) -> Ptr {
    let Some(platform) = PLATFORM.get().filter(|platform| platform.device != 0) else {
        return std::ptr::null_mut();
    };
    let (api, device) = (api(), platform.device as Ptr);
    // SAFETY: the builder made here, ended once, and a device that is never freed.
    unsafe {
        let builder = (api.wpe_buffer_formats_builder_new)(device);
        (api.wpe_buffer_formats_builder_append_group)(
            builder,
            device,
            api::WPE_BUFFER_FORMAT_USAGE_RENDERING,
        );
        for format in &platform.formats {
            (api.wpe_buffer_formats_builder_append_format)(builder, format.fourcc, format.modifier);
        }
        (api.wpe_buffer_formats_builder_end)(builder)
    }
}

unsafe extern "C" fn view_class_init(class: Ptr, _: Ptr) {
    // SAFETY: a `WPEViewClass`, whose size `subclass` checked.
    unsafe {
        fill(
            class,
            [
                (
                    slots::VIEW_RENDER_BUFFER,
                    view_render_buffer as *const c_void,
                ),
                (
                    slots::VIEW_SET_CURSOR_FROM_NAME,
                    view_set_cursor_from_name as *const c_void,
                ),
            ],
        )
    }
}

unsafe extern "C" fn view_render_buffer(
    view: Ptr,
    buffer: Ptr,
    _damage: Ptr,
    _n_damage: u32,
    _: Ptr,
) -> c_int {
    engine::rendered(view, buffer);
    1
}

unsafe extern "C" fn view_set_cursor_from_name(view: Ptr, name: *const c_char) {
    // SAFETY: WebKit's NUL-terminated name.
    engine::cursor(view, &unsafe { api::text(name) });
}

unsafe extern "C" fn toplevel_class_init(class: Ptr, _: Ptr) {
    // SAFETY: a `WPEToplevelClass`, whose size `subclass` checked.
    unsafe {
        fill(
            class,
            [(slots::TOPLEVEL_RESIZE, toplevel_resize as *const c_void)],
        )
    }
}

/// The toplevel takes any size it is given, and so do its views.
unsafe extern "C" fn toplevel_resize(toplevel: Ptr, width: c_int, height: c_int) -> c_int {
    let api = api();
    let mut size = [width, height];
    // SAFETY: the toplevel WebKit asked to resize, and a size that outlives the walk.
    unsafe {
        (api.wpe_toplevel_resized)(toplevel, width, height);
        (api.wpe_toplevel_foreach_view)(toplevel, resize_view, size.as_mut_ptr().cast());
    }
    1
}

unsafe extern "C" fn resize_view(_: Ptr, view: Ptr, size: Ptr) -> c_int {
    // SAFETY: the size `toplevel_resize` passed, and the toplevel's own view.
    unsafe {
        let [width, height] = *size.cast::<[c_int; 2]>();
        (api().wpe_view_resized)(view, width, height);
    }
    0
}

unsafe extern "C" fn input_class_init(class: Ptr, _: Ptr) {
    // SAFETY: a `WPEInputMethodContextClass`, whose size `subclass` checked.
    unsafe {
        fill(
            class,
            [
                (
                    slots::INPUT_GET_PREEDIT_STRING,
                    input_get_preedit_string as *const c_void,
                ),
                (slots::INPUT_FOCUS_IN, input_focus_in as *const c_void),
                (slots::INPUT_FOCUS_OUT, input_focus_out as *const c_void),
                (
                    slots::INPUT_SET_CURSOR_AREA,
                    input_set_cursor_area as *const c_void,
                ),
            ],
        )
    }
}

/// The view an input method context is for.
fn view_of(input: Ptr) -> Ptr {
    // SAFETY: a context of this module's type.
    unsafe { (api().wpe_input_method_context_get_view)(input) }
}

unsafe extern "C" fn input_get_preedit_string(
    input: Ptr,
    text: *mut *mut c_char,
    underlines: *mut Ptr,
    cursor: *mut u32,
) {
    let (composed, at) = engine::composing(view_of(input));
    let composed = api::c(&composed);
    // SAFETY: each is null or a place to write; GLib's copy is the caller's, and no underlines is WebKit's default one.
    unsafe {
        if let Some(text) = text.as_mut() {
            *text = (api().g_strdup)(composed.as_ptr());
        }
        if let Some(underlines) = underlines.as_mut() {
            *underlines = std::ptr::null_mut();
        }
        if let Some(cursor) = cursor.as_mut() {
            *cursor = at;
        }
    }
}

/// A field of the page has the keyboard.
unsafe extern "C" fn input_focus_in(input: Ptr) {
    engine::typing(view_of(input), input);
}

unsafe extern "C" fn input_focus_out(input: Ptr) {
    engine::typing(view_of(input), std::ptr::null_mut());
}

/// Where the caret is, in the page's own pixels: the input method's window goes there.
unsafe extern "C" fn input_set_cursor_area(
    input: Ptr,
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
) {
    engine::caret(view_of(input), [x, y, width, height]);
}
