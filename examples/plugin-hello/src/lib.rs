//! plugin-hello: a Parallax plugin. `greeting` is answered by Java on Android (android/java), Swift on iOS (ios/) and
//! Rust everywhere else. The native code reaches the app through `[package.metadata.parallax]` in Cargo.toml.

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "ios")]
mod ios;

use parallax::gpui::Window;

/// Why the native side gave no greeting.
#[derive(Debug)]
pub enum Error {
    /// The Java or Swift call failed; the text says how.
    Native(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Native(reason) => write!(f, "native greeting failed: {reason}"),
        }
    }
}

impl std::error::Error for Error {}

/// A greeting from the platform `window` runs on. Call it on the main thread, where GPUI runs.
pub fn greeting(window: &Window) -> Result<String, Error> {
    #[cfg(target_os = "android")]
    return android::greeting(window);
    #[cfg(target_os = "ios")]
    return {
        let _ = window;
        ios::greeting()
    };
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    return {
        let _ = window;
        Ok(rust_greeting(std::env::consts::OS))
    };
}

/// The greeting of a target with no native code.
#[cfg_attr(any(target_os = "android", target_os = "ios"), allow(dead_code))]
fn rust_greeting(os: &str) -> String {
    format!("Hello from Rust on {os}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_greeting_table() {
        // (OS, expected greeting)
        let cases = [
            ("linux", "Hello from Rust on linux"),
            ("windows", "Hello from Rust on windows"),
        ];
        for (os, want) in cases {
            assert_eq!(rust_greeting(os), want, "{os}");
        }
    }
}
