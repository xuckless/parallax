//! System libraries found at run time, so an app starts on a machine without them. LGPL ones are only ever used so
//! (owner decision, 2026-12-11).

pub use libloading;

/// A struct of C functions found in the named system libraries, in the order to look, and `open()`, whose error says
/// what is missing. To add a function: its row, with its header's type.
///
/// Ported from expo/exact host/linux/web/src/api.rs @ dab971559dfb6d46160f9fb068a512146c95b8cc (its `api!` macro).
/// Copyright (c) 2026 650 Industries, Inc. (Expo). MIT, see third_party/exact/LICENSE.
#[macro_export]
macro_rules! system_library {
    ($(#[$doc:meta])* $api:ident from [$($library:expr),+ $(,)?]; $($name:ident: $ty:ty;)*) => {
        $(#[$doc])*
        pub(crate) struct $api {
            $(pub(crate) $name: $ty,)*
            _libraries: Vec<$crate::linux::library::libloading::Library>,
        }

        impl $api {
            /// Opens the libraries and finds every function; `Err` names what is missing.
            pub fn open() -> Result<Self, String> {
                let names = [$($library),+];
                let mut libraries = Vec::with_capacity(names.len());
                for name in names {
                    // SAFETY: the system's own library, whose initialisers are its own.
                    let opened = unsafe { $crate::linux::library::libloading::Library::new(name) };
                    libraries.push(opened.map_err(|error| error.to_string())?);
                }
                $(
                    let name = concat!(stringify!($name), "\0").as_bytes();
                    let $name = *libraries
                        .iter()
                        // SAFETY: read as the type its header declares.
                        .find_map(|library| unsafe { library.get::<$ty>(name) }.ok())
                        .ok_or_else(|| format!("{names:?} have no {}", stringify!($name)))?;
                )*
                Ok(Self { $($name,)* _libraries: libraries })
            }
        }
    };
}
