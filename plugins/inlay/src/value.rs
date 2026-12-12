//! The values that cross to the OS side: little-endian, in order, no padding and no names (both sides are generated
//! from one spec, docs/inlay-specs.md). The Swift and Kotlin readers mirror this file. To add a type: an impl here, its
//! reader and writer in the Apple and Android hosts, and its row in inlay-code-generator's type table.
//!
//! | Type | Bytes |
//! |---|---|
//! | `bool` | `u8` |
//! | `i32`, `f64` | 4, 8 |
//! | string | `u32` length, UTF-8 |
//! | colour | `u32`, 0xRRGGBBAA |
//! | enum | `u16`, the variant's index |
//! | option | `u8` 0 or 1, then the value |
//! | array | `u32` count, then the values |
//! | record | its fields in order |
//! | insets | `top`, `right`, `bottom`, `left` as `f64` |
//! | `InlayIcon` (icon.rs) | its symbol and its path, strings |
//! | object (a handle) | `u32` id |

use parallax::gpui::{Edges, Hsla, Rgba, SharedString};

/// A value with a wire form.
pub trait WireValue: Sized {
    fn write_to(&self, out: &mut Vec<u8>);
    /// `None` when the bytes end early or hold no such value.
    fn read_from(from: &mut WireReader) -> Option<Self>;
}

/// Reads values off bytes, in the order they were written.
pub struct WireReader<'a>(&'a [u8]);

impl<'a> WireReader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    // Only the Rust host reads a batch.
    #[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "android")))]
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn bytes(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.bytes(N)?.try_into().ok()
    }
}

/// Fixed-size numbers, little-endian.
macro_rules! numbers {
    ($($type:ty),*) => {$(
        impl WireValue for $type {
            fn write_to(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_le_bytes());
            }
            fn read_from(from: &mut WireReader) -> Option<Self> {
                from.array().map(Self::from_le_bytes)
            }
        }
    )*};
}
numbers!(u8, u16, u32, u64, i32, f64);

impl WireValue for bool {
    fn write_to(&self, out: &mut Vec<u8>) {
        u8::from(*self).write_to(out);
    }
    fn read_from(from: &mut WireReader) -> Option<Self> {
        u8::read_from(from).map(|byte| byte != 0)
    }
}

impl WireValue for SharedString {
    fn write_to(&self, out: &mut Vec<u8>) {
        (self.len() as u32).write_to(out);
        out.extend_from_slice(self.as_bytes());
    }
    fn read_from(from: &mut WireReader) -> Option<Self> {
        let length = u32::read_from(from)? as usize;
        let text = std::str::from_utf8(from.bytes(length)?).ok()?;
        Some(SharedString::from(text.to_owned()))
    }
}

impl WireValue for Hsla {
    fn write_to(&self, out: &mut Vec<u8>) {
        u32::from(Rgba::from(*self)).write_to(out);
    }
    fn read_from(from: &mut WireReader) -> Option<Self> {
        u32::read_from(from).map(|value| parallax::gpui::rgba(value).into())
    }
}

impl<T: WireValue> WireValue for Option<T> {
    fn write_to(&self, out: &mut Vec<u8>) {
        self.is_some().write_to(out);
        if let Some(value) = self {
            value.write_to(out);
        }
    }
    fn read_from(from: &mut WireReader) -> Option<Self> {
        match bool::read_from(from)? {
            true => T::read_from(from).map(Some),
            false => Some(None),
        }
    }
}

impl<T: WireValue> WireValue for Vec<T> {
    fn write_to(&self, out: &mut Vec<u8>) {
        (self.len() as u32).write_to(out);
        for value in self {
            value.write_to(out);
        }
    }
    fn read_from(from: &mut WireReader) -> Option<Self> {
        (0..u32::read_from(from)?)
            .map(|_| T::read_from(from))
            .collect()
    }
}

impl WireValue for Edges<f64> {
    fn write_to(&self, out: &mut Vec<u8>) {
        for side in [self.top, self.right, self.bottom, self.left] {
            side.write_to(out);
        }
    }
    fn read_from(from: &mut WireReader) -> Option<Self> {
        Some(Edges {
            top: f64::read_from(from)?,
            right: f64::read_from(from)?,
            bottom: f64::read_from(from)?,
            left: f64::read_from(from)?,
        })
    }
}

/// Whether both write the same bytes, which is all the OS side can tell apart: a NaN is itself, and a colour that went
/// there and back rounded has not changed.
pub fn same_on_the_wire<T: WireValue + PartialEq>(one: &T, other: &T) -> bool {
    let bytes = |value: &T| {
        let mut out = Vec::new();
        value.write_to(&mut out);
        out
    };
    one == other || bytes(one) == bytes(other)
}
