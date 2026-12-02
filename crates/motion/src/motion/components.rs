//! Values a [`Motion`](super::Motion) can animate: a [`Lerp`] for timed transitions and up to four `f32` components
//! for springs and decay, which run per component (as Reanimated animates objects, arrays and colours, one scalar
//! animation per key).

use gpui::{Bounds, Corners, Edges, Hsla, Pixels, Point, Rgba, Size, point, px, size};

use crate::curves::Lerp;

/// The most components an [`MotionValue`] has (a colour or a rectangle).
pub const MAX_COMPONENTS: usize = 4;

/// An [`MotionValue`]'s components; entries past [`MotionValue::COMPONENTS`] are zero.
pub type Components = [f32; MAX_COMPONENTS];

/// A value that springs and decays run on, one scalar per component. Velocities are values of the same type, in
/// value units per second (a `Point<Pixels>` velocity is pixels per second on each axis).
///
/// To animate a new type: implement [`Lerp`] for it and add one row to the macro list below (or implement this trait
/// by hand for types with fields it can't name).
pub trait MotionValue: Lerp + Clone + PartialEq + 'static {
    /// How many entries of [`Components`] this type uses.
    const COMPONENTS: usize;
    /// The value as components.
    fn to_components(&self) -> Components;
    /// The value made from components.
    fn from_components(components: Components) -> Self;
}

/// One row per type: its component count, how it splits into components, how it is rebuilt.
macro_rules! animatable {
    ($($ty:ty, $n:expr, |$v:ident| $to:expr, |$c:ident| $from:expr;)*) => {$(
        impl MotionValue for $ty {
            const COMPONENTS: usize = $n;
            fn to_components(&self) -> Components {
                let $v = self;
                $to
            }
            fn from_components($c: Components) -> Self {
                $from
            }
        }
    )*};
}

animatable! {
    f32, 1, |v| [*v, 0., 0., 0.], |c| c[0];
    Pixels, 1, |v| [v.as_f32(), 0., 0., 0.], |c| px(c[0]);
    Point<Pixels>, 2, |v| [v.x.as_f32(), v.y.as_f32(), 0., 0.], |c| point(px(c[0]), px(c[1]));
    Size<Pixels>, 2, |v| [v.width.as_f32(), v.height.as_f32(), 0., 0.], |c| size(px(c[0]), px(c[1]));
    Bounds<Pixels>, 4,
        |v| [v.origin.x.as_f32(), v.origin.y.as_f32(), v.size.width.as_f32(), v.size.height.as_f32()],
        |c| Bounds::new(point(px(c[0]), px(c[1])), size(px(c[2]), px(c[3])));
    Hsla, 4, |v| [v.h, v.s, v.l, v.a], |c| Hsla { h: c[0], s: c[1], l: c[2], a: c[3] };
    Rgba, 4, |v| [v.r, v.g, v.b, v.a], |c| Rgba { r: c[0], g: c[1], b: c[2], a: c[3] };
    Edges<Pixels>, 4,
        |v| [v.top.as_f32(), v.right.as_f32(), v.bottom.as_f32(), v.left.as_f32()],
        |c| Edges { top: px(c[0]), right: px(c[1]), bottom: px(c[2]), left: px(c[3]) };
    Corners<Pixels>, 4,
        |v| [v.top_left.as_f32(), v.top_right.as_f32(), v.bottom_right.as_f32(), v.bottom_left.as_f32()],
        |c| Corners { top_left: px(c[0]), top_right: px(c[1]), bottom_right: px(c[2]), bottom_left: px(c[3]) };
}

/// The zero of `T` (every component zero), the velocity of a value at rest.
pub fn zero<T: MotionValue>() -> T {
    T::from_components([0.; MAX_COMPONENTS])
}
