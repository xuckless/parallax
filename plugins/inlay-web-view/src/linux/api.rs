//! The few functions of GLib, WPE WebKit and its WPEPlatform API the web kinds call, declared by hand from their 2.54
//! headers and found at run time in the system's `libWPEWebKit-2.0.so.1` (whose own dependencies bring GLib, GObject,
//! GIO and JavaScriptCore).
//!
//! Ported from expo/exact host/linux/web/src/api.rs @ dab971559dfb6d46160f9fb068a512146c95b8cc. Copyright (c) 2026 650
//! Industries, Inc. (Expo). MIT, see third_party/exact/LICENSE.

use std::ffi::{CStr, CString, c_char, c_int, c_void};

pub type GType = usize;
pub type Ptr = *mut c_void;

/// The oldest WPE WebKit whose WPEPlatform API this module was written for.
pub const OLDEST: (u32, u32) = (2, 54);

/// `GError`.
#[repr(C)]
pub struct GError {
    pub domain: u32,
    pub code: i32,
    pub message: *mut c_char,
}

/// `GTypeInfo`.
#[repr(C)]
pub struct GTypeInfo {
    pub class_size: u16,
    pub base_init: Option<unsafe extern "C" fn(Ptr)>,
    pub base_finalize: Option<unsafe extern "C" fn(Ptr)>,
    pub class_init: Option<unsafe extern "C" fn(Ptr, Ptr)>,
    pub class_finalize: Option<unsafe extern "C" fn(Ptr, Ptr)>,
    pub class_data: *const c_void,
    pub instance_size: u16,
    pub n_preallocs: u16,
    pub instance_init: Option<unsafe extern "C" fn(Ptr, Ptr)>,
    pub value_table: *const c_void,
}

/// `GTypeQuery`.
#[repr(C)]
pub struct GTypeQuery {
    pub type_: GType,
    pub type_name: *const c_char,
    pub class_size: u32,
    pub instance_size: u32,
}

/// `WebKitColor`.
#[repr(C)]
pub struct WebKitColor {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

/// `sizeof (GObjectClass)`: seventeen words (its `GType`, ten pointers, three `gsize`s and three padding pointers).
const OBJECT_CLASS: usize = 17 * WORD;
const WORD: usize = std::mem::size_of::<usize>();

/// A class this module derives from: its size and the offsets of the slots filled, past the parent class, from the 2.54
/// headers. A library whose classes are of another size is refused.
pub mod slots {
    const fn slot(index: usize) -> usize {
        super::OBJECT_CLASS + index * super::WORD
    }
    pub const DISPLAY_CONNECT: usize = slot(0);
    pub const DISPLAY_CREATE_VIEW: usize = slot(1);
    pub const DISPLAY_GET_PREFERRED_BUFFER_FORMATS: usize = slot(5);
    pub const DISPLAY_GET_DRM_DEVICE: usize = slot(8);
    pub const DISPLAY_CREATE_INPUT_METHOD_CONTEXT: usize = slot(10);
    pub const DISPLAY_CREATE_TOPLEVEL: usize = slot(11);
    pub const DISPLAY_CLASS: usize = slot(13 + 32);
    pub const VIEW_RENDER_BUFFER: usize = slot(1);
    pub const VIEW_SET_CURSOR_FROM_NAME: usize = slot(4);
    pub const VIEW_CLASS: usize = slot(9 + 32);
    pub const TOPLEVEL_RESIZE: usize = slot(2);
    pub const TOPLEVEL_CLASS: usize = slot(7 + 32);
    pub const INPUT_GET_PREEDIT_STRING: usize = slot(0);
    pub const INPUT_FOCUS_IN: usize = slot(2);
    pub const INPUT_FOCUS_OUT: usize = slot(3);
    pub const INPUT_SET_CURSOR_AREA: usize = slot(4);
    pub const INPUT_CLASS: usize = slot(7 + 8);
}

pub const WEBKIT_LOAD_COMMITTED: u32 = 2;
pub const WEBKIT_LOAD_FINISHED: u32 = 3;
pub const G_PRIORITY_DEFAULT: c_int = 0;
pub const WEBKIT_POLICY_DECISION_TYPE_NAVIGATION_ACTION: u32 = 0;
pub const WEBKIT_POLICY_DECISION_TYPE_NEW_WINDOW_ACTION: u32 = 1;
pub const WEBKIT_POLICY_DECISION_TYPE_RESPONSE: u32 = 2;
pub const WEBKIT_NETWORK_ERROR_CANCELLED: i32 = 302;
pub const WEBKIT_POLICY_ERROR_FRAME_LOAD_INTERRUPTED_BY_POLICY_CHANGE: i32 = 102;
pub const WEBKIT_USER_CONTENT_INJECT_TOP_FRAME: u32 = 1;
pub const WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START: u32 = 0;
pub const WPE_BUFFER_FORMAT_USAGE_RENDERING: u32 = 0;
pub const WPE_TOPLEVEL_STATE_ACTIVE: u32 = 1 << 2;
pub const WPE_EVENT_POINTER_DOWN: u32 = 1;
pub const WPE_EVENT_POINTER_UP: u32 = 2;
pub const WPE_EVENT_POINTER_MOVE: u32 = 3;
pub const WPE_EVENT_POINTER_LEAVE: u32 = 5;
pub const WPE_EVENT_KEYBOARD_KEY_DOWN: u32 = 7;
pub const WPE_EVENT_KEYBOARD_KEY_UP: u32 = 8;
pub const WPE_INPUT_SOURCE_MOUSE: u32 = 0;
pub const WPE_INPUT_SOURCE_KEYBOARD: u32 = 2;

parallax_inlay::system_library! {
    /// WebKit's C functions.
    Api from ["libWPEWebKit-2.0.so.1"];
    g_free: unsafe extern "C" fn(Ptr);
    g_strdup: unsafe extern "C" fn(*const c_char) -> *mut c_char;
    g_main_context_new: unsafe extern "C" fn() -> Ptr;
    g_main_context_push_thread_default: unsafe extern "C" fn(Ptr);
    g_idle_source_new: unsafe extern "C" fn() -> Ptr;
    g_source_set_priority: unsafe extern "C" fn(Ptr, c_int);
    g_source_set_callback: unsafe extern "C" fn(Ptr, unsafe extern "C" fn(Ptr) -> c_int, Ptr, Option<unsafe extern "C" fn(Ptr)>);
    g_source_attach: unsafe extern "C" fn(Ptr, Ptr) -> u32;
    g_source_unref: unsafe extern "C" fn(Ptr);
    g_main_loop_new: unsafe extern "C" fn(Ptr, c_int) -> Ptr;
    g_main_loop_run: unsafe extern "C" fn(Ptr);
    g_main_loop_quit: unsafe extern "C" fn(Ptr);
    g_bytes_get_data: unsafe extern "C" fn(Ptr, *mut usize) -> *const u8;
    g_error_free: unsafe extern "C" fn(*mut GError);
    g_object_new: unsafe extern "C" fn(GType, *const c_char, ...) -> Ptr;
    g_object_ref: unsafe extern "C" fn(Ptr) -> Ptr;
    g_object_unref: unsafe extern "C" fn(Ptr);
    g_object_set_data: unsafe extern "C" fn(Ptr, *const c_char, Ptr);
    g_object_get_data: unsafe extern "C" fn(Ptr, *const c_char) -> Ptr;
    g_signal_connect_data: unsafe extern "C" fn(Ptr, *const c_char, *const c_void, Ptr, Ptr, u32) -> u64;
    g_signal_emit_by_name: unsafe extern "C" fn(Ptr, *const c_char, ...);
    g_type_register_static: unsafe extern "C" fn(GType, *const c_char, *const GTypeInfo, u32) -> GType;
    g_type_query: unsafe extern "C" fn(GType, *mut GTypeQuery);
    g_type_check_instance_is_a: unsafe extern "C" fn(Ptr, GType) -> c_int;
    jsc_value_to_string: unsafe extern "C" fn(Ptr) -> *mut c_char;
    jsc_value_to_json: unsafe extern "C" fn(Ptr, u32) -> *mut c_char;
    webkit_get_major_version: unsafe extern "C" fn() -> u32;
    webkit_get_minor_version: unsafe extern "C" fn() -> u32;
    wpe_display_get_type: unsafe extern "C" fn() -> GType;
    wpe_view_get_type: unsafe extern "C" fn() -> GType;
    wpe_toplevel_get_type: unsafe extern "C" fn() -> GType;
    wpe_input_method_context_get_type: unsafe extern "C" fn() -> GType;
    wpe_input_method_context_get_view: unsafe extern "C" fn(Ptr) -> Ptr;
    wpe_display_connect: unsafe extern "C" fn(Ptr, *mut *mut GError) -> c_int;
    wpe_display_get_clipboard: unsafe extern "C" fn(Ptr) -> Ptr;
    wpe_clipboard_get_content: unsafe extern "C" fn(Ptr) -> Ptr;
    wpe_clipboard_set_content: unsafe extern "C" fn(Ptr, Ptr);
    wpe_clipboard_content_new: unsafe extern "C" fn() -> Ptr;
    wpe_clipboard_content_unref: unsafe extern "C" fn(Ptr);
    wpe_clipboard_content_get_text: unsafe extern "C" fn(Ptr) -> *const c_char;
    wpe_clipboard_content_set_text: unsafe extern "C" fn(Ptr, *const c_char);
    wpe_drm_device_new: unsafe extern "C" fn(*const c_char, *const c_char) -> Ptr;
    wpe_buffer_formats_builder_new: unsafe extern "C" fn(Ptr) -> Ptr;
    wpe_buffer_formats_builder_append_group: unsafe extern "C" fn(Ptr, Ptr, u32);
    wpe_buffer_formats_builder_append_format: unsafe extern "C" fn(Ptr, u32, u64);
    wpe_buffer_formats_builder_end: unsafe extern "C" fn(Ptr) -> Ptr;
    wpe_view_get_toplevel: unsafe extern "C" fn(Ptr) -> Ptr;
    wpe_view_resized: unsafe extern "C" fn(Ptr, c_int, c_int);
    wpe_view_map: unsafe extern "C" fn(Ptr);
    wpe_view_set_visible: unsafe extern "C" fn(Ptr, c_int);
    wpe_view_focus_in: unsafe extern "C" fn(Ptr);
    wpe_view_focus_out: unsafe extern "C" fn(Ptr);
    wpe_view_buffer_rendered: unsafe extern "C" fn(Ptr, Ptr);
    wpe_view_buffer_released: unsafe extern "C" fn(Ptr, Ptr);
    wpe_view_event: unsafe extern "C" fn(Ptr, Ptr);
    wpe_toplevel_resize: unsafe extern "C" fn(Ptr, c_int, c_int) -> c_int;
    wpe_toplevel_resized: unsafe extern "C" fn(Ptr, c_int, c_int);
    wpe_toplevel_foreach_view: unsafe extern "C" fn(Ptr, unsafe extern "C" fn(Ptr, Ptr, Ptr) -> c_int, Ptr);
    wpe_toplevel_state_changed: unsafe extern "C" fn(Ptr, u32);
    wpe_toplevel_scale_changed: unsafe extern "C" fn(Ptr, f64);
    wpe_buffer_get_width: unsafe extern "C" fn(Ptr) -> c_int;
    wpe_buffer_get_height: unsafe extern "C" fn(Ptr) -> c_int;
    wpe_buffer_import_to_pixels: unsafe extern "C" fn(Ptr, *mut *mut GError) -> Ptr;
    wpe_buffer_dma_buf_get_type: unsafe extern "C" fn() -> GType;
    wpe_buffer_dma_buf_get_format: unsafe extern "C" fn(Ptr) -> u32;
    wpe_buffer_dma_buf_get_n_planes: unsafe extern "C" fn(Ptr) -> u32;
    wpe_buffer_dma_buf_get_fd: unsafe extern "C" fn(Ptr, u32) -> c_int;
    wpe_buffer_dma_buf_get_offset: unsafe extern "C" fn(Ptr, u32) -> u32;
    wpe_buffer_dma_buf_get_stride: unsafe extern "C" fn(Ptr, u32) -> u32;
    wpe_buffer_dma_buf_get_modifier: unsafe extern "C" fn(Ptr) -> u64;
    wpe_event_pointer_button_new: unsafe extern "C" fn(u32, Ptr, u32, u32, u32, u32, f64, f64, u32) -> Ptr;
    wpe_event_pointer_move_new: unsafe extern "C" fn(u32, Ptr, u32, u32, u32, f64, f64, f64, f64) -> Ptr;
    wpe_event_scroll_new: unsafe extern "C" fn(Ptr, u32, u32, u32, f64, f64, c_int, c_int, f64, f64) -> Ptr;
    wpe_event_keyboard_new: unsafe extern "C" fn(u32, Ptr, u32, u32, u32, u32, u32) -> Ptr;
    wpe_event_unref: unsafe extern "C" fn(Ptr);
    webkit_web_view_get_type: unsafe extern "C" fn() -> GType;
    webkit_web_view_get_wpe_view: unsafe extern "C" fn(Ptr) -> Ptr;
    webkit_web_view_get_user_content_manager: unsafe extern "C" fn(Ptr) -> Ptr;
    webkit_web_view_get_settings: unsafe extern "C" fn(Ptr) -> Ptr;
    webkit_web_view_get_back_forward_list: unsafe extern "C" fn(Ptr) -> Ptr;
    webkit_web_view_get_uri: unsafe extern "C" fn(Ptr) -> *const c_char;
    webkit_web_view_get_title: unsafe extern "C" fn(Ptr) -> *const c_char;
    webkit_web_view_get_estimated_load_progress: unsafe extern "C" fn(Ptr) -> f64;
    webkit_web_view_can_go_back: unsafe extern "C" fn(Ptr) -> c_int;
    webkit_web_view_can_go_forward: unsafe extern "C" fn(Ptr) -> c_int;
    webkit_web_view_go_back: unsafe extern "C" fn(Ptr);
    webkit_web_view_go_forward: unsafe extern "C" fn(Ptr);
    webkit_web_view_reload: unsafe extern "C" fn(Ptr);
    webkit_web_view_stop_loading: unsafe extern "C" fn(Ptr);
    webkit_web_view_load_uri: unsafe extern "C" fn(Ptr, *const c_char);
    webkit_web_view_load_html: unsafe extern "C" fn(Ptr, *const c_char, *const c_char);
    webkit_web_view_evaluate_javascript: unsafe extern "C" fn(Ptr, *const c_char, isize, *const c_char, *const c_char, Ptr, Option<unsafe extern "C" fn(Ptr, Ptr, Ptr)>, Ptr);
    webkit_web_view_evaluate_javascript_finish: unsafe extern "C" fn(Ptr, Ptr, *mut *mut GError) -> Ptr;
    webkit_web_view_set_background_color: unsafe extern "C" fn(Ptr, *const WebKitColor);
    webkit_web_view_get_magnification: unsafe extern "C" fn(Ptr) -> f64;
    webkit_web_view_set_magnification: unsafe extern "C" fn(Ptr, f64);
    webkit_web_context_new: unsafe extern "C" fn() -> Ptr;
    webkit_network_session_new: unsafe extern "C" fn(*const c_char, *const c_char) -> Ptr;
    webkit_network_session_new_ephemeral: unsafe extern "C" fn() -> Ptr;
    webkit_network_error_quark: unsafe extern "C" fn() -> u32;
    webkit_policy_error_quark: unsafe extern "C" fn() -> u32;
    webkit_settings_set_user_agent: unsafe extern "C" fn(Ptr, *const c_char);
    webkit_settings_set_enable_javascript: unsafe extern "C" fn(Ptr, c_int);
    webkit_settings_set_enable_developer_extras: unsafe extern "C" fn(Ptr, c_int);
    webkit_user_content_manager_register_script_message_handler: unsafe extern "C" fn(Ptr, *const c_char, *const c_char) -> c_int;
    webkit_user_content_manager_add_script: unsafe extern "C" fn(Ptr, Ptr);
    webkit_user_content_manager_remove_all_scripts: unsafe extern "C" fn(Ptr);
    webkit_user_script_new: unsafe extern "C" fn(*const c_char, u32, u32, *const *const c_char, *const *const c_char) -> Ptr;
    webkit_user_script_new_for_world: unsafe extern "C" fn(*const c_char, u32, u32, *const c_char, *const *const c_char, *const *const c_char) -> Ptr;
    webkit_user_script_unref: unsafe extern "C" fn(Ptr);
    webkit_policy_decision_ignore: unsafe extern "C" fn(Ptr);
    webkit_navigation_policy_decision_get_navigation_action: unsafe extern "C" fn(Ptr) -> Ptr;
    webkit_navigation_action_get_request: unsafe extern "C" fn(Ptr) -> Ptr;
    webkit_uri_request_get_uri: unsafe extern "C" fn(Ptr) -> *const c_char;
    webkit_response_policy_decision_is_mime_type_supported: unsafe extern "C" fn(Ptr) -> c_int;
    webkit_permission_request_deny: unsafe extern "C" fn(Ptr);
}

/// A NUL-terminated copy of `text`, cut at its first NUL.
pub fn c(text: &str) -> CString {
    let end = text.find('\0').unwrap_or(text.len());
    CString::new(&text[..end]).unwrap_or_default()
}

/// The text at `p`, or empty for null.
///
/// # Safety
/// `p` is null or a NUL-terminated string.
pub unsafe fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: the caller's.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

impl Api {
    /// [`text`] of a string GLib gives away.
    ///
    /// # Safety
    /// `p` is null or a NUL-terminated string this call now owns.
    pub unsafe fn taken(&self, p: *mut c_char) -> String {
        // SAFETY: the caller's; `g_free` takes null.
        unsafe {
            let text = text(p);
            (self.g_free)(p.cast());
            text
        }
    }

    /// A `GError`'s message, freeing it.
    ///
    /// # Safety
    /// `error` is null or an error this call now owns.
    pub unsafe fn why(&self, error: *mut GError) -> String {
        if error.is_null() {
            return "no reason given".into();
        }
        // SAFETY: the caller's.
        unsafe {
            let why = text((*error).message);
            (self.g_error_free)(error);
            why
        }
    }
}
