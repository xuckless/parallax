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
    Oklab, 4, |v| [v.l, v.a, v.b, v.alpha], |c| Oklab { l: c[0], a: c[1], b: c[2], alpha: c[3] };
}

// The OKLab conversion is ported from Björn Ottosson, "A perceptual color space for image processing"
// (bottosson.github.io/posts/oklab, 2020: `linear_srgb_to_oklab`, `oklab_to_linear_srgb`). Public domain, or MIT
// where that can't apply, see third_party/oklab/LICENSE. Added: the sRGB transfer function (GPUI colours are
// sRGB-encoded; the post's code takes linear sRGB) and premultiplied alpha.

/// A colour in OKLab, alpha premultiplied: the space colours should animate in. Equal steps look equally far apart
/// (no muddy midpoint as RGB has between complementary colours), the hue doesn't sweep the wheel as an [`Hsla`]
/// spring does (`Motion<Hsla>` runs per component, so red to blue passes through green), and premultiplied alpha
/// keeps a fade to or from transparent on the visible colour instead of greying it. Convert with `From`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklab {
    /// Perceived lightness times alpha.
    pub l: f32,
    /// Green–red axis times alpha.
    pub a: f32,
    /// Blue–yellow axis times alpha.
    pub b: f32,
    /// Opacity, 0 to 1.
    pub alpha: f32,
}

impl Oklab {
    /// Fully transparent (premultiplied, every component is zero whatever the hue).
    pub const TRANSPARENT: Oklab = Oklab {
        l: 0.,
        a: 0.,
        b: 0.,
        alpha: 0.,
    };
}

/// Premultiplied components lerp one by one, as Ottosson's post and CSS Color 4's `color-mix` in `oklab` do.
impl Lerp for Oklab {
    fn lerp(a: Oklab, b: Oklab, t: f32) -> Oklab {
        Oklab {
            l: f32::lerp(a.l, b.l, t),
            a: f32::lerp(a.a, b.a, t),
            b: f32::lerp(a.b, b.b, t),
            alpha: f32::lerp(a.alpha, b.alpha, t),
        }
    }
}

/// Linear sRGB to cone responses (LMS), the post's first matrix.
const RGB_TO_LMS: [[f32; 3]; 3] = [
    [0.412_221_46, 0.536_332_55, 0.051_445_995],
    [0.211_903_5, 0.680_699_5, 0.107_396_96],
    [0.088_302_46, 0.281_718_85, 0.629_978_7],
];
/// Cube-rooted LMS to OKLab, the post's second matrix.
const LMS_TO_LAB: [[f32; 3]; 3] = [
    [0.210_454_26, 0.793_617_8, -0.004_072_047],
    [1.977_998_5, -2.428_592_2, 0.450_593_7],
    [0.025_904_037, 0.782_771_77, -0.808_675_77],
];
/// The inverse of [`LMS_TO_LAB`].
const LAB_TO_LMS: [[f32; 3]; 3] = [
    [1.0, 0.396_337_78, 0.215_803_76],
    [1.0, -0.105_561_346, -0.063_854_17],
    [1.0, -0.089_484_18, -1.291_485_5],
];
/// The inverse of [`RGB_TO_LMS`].
const LMS_TO_RGB: [[f32; 3]; 3] = [
    [4.076_741_7, -3.307_711_6, 0.230_969_94],
    [-1.268_438, 2.609_757_4, -0.341_319_38],
    [-0.004_196_086_3, -0.703_418_6, 1.707_614_7],
];

fn mul(m: &[[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    m.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

/// The sRGB transfer function, encoded to linear (IEC 61966-2-1).
fn to_linear(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// The sRGB transfer function, linear to encoded.
fn to_encoded(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

impl From<Rgba> for Oklab {
    fn from(c: Rgba) -> Oklab {
        let lms = mul(&RGB_TO_LMS, [c.r, c.g, c.b].map(to_linear));
        let [l, a, b] = mul(&LMS_TO_LAB, lms.map(f32::cbrt));
        Oklab {
            l: l * c.a,
            a: a * c.a,
            b: b * c.a,
            alpha: c.a,
        }
    }
}

/// Out-of-gamut values (a spring overshooting) clamp to sRGB; alpha 0 is transparent black, as it has no hue.
impl From<Oklab> for Rgba {
    fn from(c: Oklab) -> Rgba {
        let alpha = c.alpha.clamp(0., 1.);
        if alpha == 0. {
            return Rgba {
                r: 0.,
                g: 0.,
                b: 0.,
                a: 0.,
            };
        }
        let lms = mul(&LAB_TO_LMS, [c.l, c.a, c.b].map(|v| v / c.alpha));
        let [r, g, b] =
            mul(&LMS_TO_RGB, lms.map(|v| v * v * v)).map(|v| to_encoded(v).clamp(0., 1.));
        Rgba { r, g, b, a: alpha }
    }
}

impl From<Hsla> for Oklab {
    fn from(c: Hsla) -> Oklab {
        Rgba::from(c).into()
    }
}

impl From<Oklab> for Hsla {
    fn from(c: Oklab) -> Hsla {
        Rgba::from(c).into()
    }
}

/// The zero of `T` (every component zero), the velocity of a value at rest.
pub fn zero<T: MotionValue>() -> T {
    T::from_components([0.; MAX_COMPONENTS])
}
