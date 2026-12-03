//! iOS: `{{crate}}_greeting`, a C function from ios/{{class}}.swift (`@_cdecl`), linked into the app by
//! cargo-parallax.

use std::ffi::{CStr, c_char, c_void};

use crate::Error;

unsafe extern "C" {
    /// A UTF-8 C string from `strdup`, which the caller frees; null when Swift had none.
    fn {{crate}}_greeting() -> *mut c_char;
    /// The C library's `free`, for the string above.
    fn free(ptr: *mut c_void);
}

pub fn greeting() -> Result<String, Error> {
    // SAFETY: the Swift function takes no arguments and returns a strdup'd string or null.
    let ptr = unsafe { {{crate}}_greeting() };
    if ptr.is_null() {
        return Err(Error::Native("the Swift greeting returned null".into()));
    }
    // SAFETY: non-null, and strdup's result is NUL-terminated and lives until freed below.
    let greeting = unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: allocated by strdup (malloc), freed once, not used after.
    unsafe { free(ptr.cast()) };
    Ok(greeting)
}
