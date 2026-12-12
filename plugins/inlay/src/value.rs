//! The values that cross to the OS side: little-endian, in order, no padding and no names (both sides are generated
//! from one spec, docs/inlay-specs.md). The Swift and Kotlin readers mirror this file. To add a type: an impl here, its
//! reader and writer in the Apple and Android hosts, and its row in inlay-gen's type table.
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
//! | point | `x`, `y` as `f64` |
//! | insets | `top`, `right`, `bottom`, `left` as `f64` |
//! | object (a handle) | `u32` id |

use parallax::gpui::{Edges, Hsla, Point, Rgba, SharedString, point};

/// A value with a wire form.
pub trait Value: Sized {
    fn put(&self, out: &mut Vec<u8>);
    /// `None` when the bytes end early or hold no such value.
    fn take(from: &mut Reader) -> Option<Self>;
}

/// Reads values off bytes, in the order they were put.
pub struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn bytes(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    pub fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.bytes(N)?.try_into().ok()
    }
}

/// Fixed-size numbers, little-endian.
macro_rules! numbers {
    ($($type:ty),*) => {$(
        impl Value for $type {
            fn put(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_le_bytes());
            }
            fn take(from: &mut Reader) -> Option<Self> {
                from.array().map(Self::from_le_bytes)
            }
        }
    )*};
}
numbers!(u8, u16, u32, u64, i32, f64);

impl Value for bool {
    fn put(&self, out: &mut Vec<u8>) {
        u8::from(*self).put(out);
    }
    fn take(from: &mut Reader) -> Option<Self> {
        u8::take(from).map(|byte| byte != 0)
    }
}

impl Value for SharedString {
    fn put(&self, out: &mut Vec<u8>) {
        (self.len() as u32).put(out);
        out.extend_from_slice(self.as_bytes());
    }
    fn take(from: &mut Reader) -> Option<Self> {
        let length = u32::take(from)? as usize;
        let text = std::str::from_utf8(from.bytes(length)?).ok()?;
        Some(SharedString::from(text.to_owned()))
    }
}

impl Value for Hsla {
    fn put(&self, out: &mut Vec<u8>) {
        u32::from(Rgba::from(*self)).put(out);
    }
    fn take(from: &mut Reader) -> Option<Self> {
        u32::take(from).map(|value| parallax::gpui::rgba(value).into())
    }
}

impl<T: Value> Value for Option<T> {
    fn put(&self, out: &mut Vec<u8>) {
        self.is_some().put(out);
        if let Some(value) = self {
            value.put(out);
        }
    }
    fn take(from: &mut Reader) -> Option<Self> {
        match bool::take(from)? {
            true => T::take(from).map(Some),
            false => Some(None),
        }
    }
}

impl<T: Value> Value for Vec<T> {
    fn put(&self, out: &mut Vec<u8>) {
        (self.len() as u32).put(out);
        for value in self {
            value.put(out);
        }
    }
    fn take(from: &mut Reader) -> Option<Self> {
        (0..u32::take(from)?).map(|_| T::take(from)).collect()
    }
}

impl Value for Point<f64> {
    fn put(&self, out: &mut Vec<u8>) {
        self.x.put(out);
        self.y.put(out);
    }
    fn take(from: &mut Reader) -> Option<Self> {
        Some(point(f64::take(from)?, f64::take(from)?))
    }
}

impl Value for Edges<f64> {
    fn put(&self, out: &mut Vec<u8>) {
        for side in [self.top, self.right, self.bottom, self.left] {
            side.put(out);
        }
    }
    fn take(from: &mut Reader) -> Option<Self> {
        Some(Edges {
            top: f64::take(from)?,
            right: f64::take(from)?,
            bottom: f64::take(from)?,
            left: f64::take(from)?,
        })
    }
}

/// Whether both put the same bytes, which is all the OS side can tell apart: a NaN is itself, and a colour that went
/// there and back rounded has not changed.
pub fn same<T: Value + PartialEq>(one: &T, other: &T) -> bool {
    let bytes = |value: &T| {
        let mut out = Vec::new();
        value.put(&mut out);
        out
    };
    one == other || bytes(one) == bytes(other)
}

/// What a [`RustInlay::apply`](crate::RustInlay::apply) reads: the fields of `$props` whose bits are set, named in the
/// spec's order. `None` when the bytes end early.
///
/// ```ignore
/// take_props!(from, mask, *self.props.borrow_mut(), [url, html, user_agent])
/// ```
#[macro_export]
macro_rules! take_props {
    ($from:expr, $mask:expr, $props:expr, [$($field:ident),+ $(,)?]) => {
        (|| -> Option<()> {
            let mut bits: u64 = $mask;
            $(
                if bits & 1 != 0 {
                    $props.$field = $crate::value::Value::take($from)?;
                }
                bits >>= 1;
            )+
            let _ = bits;
            Some(())
        })()
    };
}
