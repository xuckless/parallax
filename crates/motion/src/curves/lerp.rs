// Ported from flutter/flutter engine/src/flutter/lib/ui/lerp.dart (`lerpDouble`) and lib/ui/painting.dart
// (`Color.lerp`, `Offset.lerp`, `Size.lerp`, `Rect.lerp`) @ 3.50.1 (ae9b586f34).
// Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Flutter's `lerp` statics become one trait implemented for GPUI's types. Unlike upstream GPUI's
// `Interpolate` (`from + (to - from) * t`), Flutter's `a * (1 - t) + b * t` lands exactly on `b` at `t = 1`, equal
// ends stay put, and colours lerp in RGB space (Flutter's `Color.lerp`), not around the hue circle.

use gpui::{
    AbsoluteLength, BackdropMaterial, Bounds, Corners, DefiniteLength, Edges, Hsla, Pixels, Point,
    Rems, Rgba, Size, px,
};
use std::fmt::Debug;

/// A value that interpolates linearly between two others (Flutter's `lerp` statics, what `Tween` reads).
///
/// `t` may leave `[0, 1]`: overshooting curves extrapolate past either end.
pub trait Lerp: Sized {
    /// The value `t` of the way from `a` to `b`.
    fn lerp(a: Self, b: Self, t: f32) -> Self;
}

/// Flutter's `lerpDouble`: equal ends (or both NaN) return `a`.
impl Lerp for f32 {
    fn lerp(a: f32, b: f32, t: f32) -> f32 {
        if a == b || (a.is_nan() && b.is_nan()) {
            return a;
        }
        debug_assert!(
            a.is_finite(),
            "Cannot interpolate between finite and non-finite values"
        );
        debug_assert!(
            b.is_finite(),
            "Cannot interpolate between finite and non-finite values"
        );
        debug_assert!(
            t.is_finite(),
            "t must be finite when interpolating between values"
        );
        a * (1.0 - t) + b * t
    }
}

/// Flutter's `IntTween`: rounds to the nearest integer.
impl Lerp for i32 {
    fn lerp(a: i32, b: i32, t: f32) -> i32 {
        (a as f32 + (b - a) as f32 * t).round() as i32
    }
}

impl Lerp for Pixels {
    fn lerp(a: Pixels, b: Pixels, t: f32) -> Pixels {
        px(f32::lerp(a.into(), b.into(), t))
    }
}

impl Lerp for Rems {
    fn lerp(a: Rems, b: Rems, t: f32) -> Rems {
        Rems(f32::lerp(a.0, b.0, t))
    }
}

/// Same units lerp; across units (pixels to rems) the value jumps at `t = 0.5`, as Flutter does for values with no
/// common space.
impl Lerp for AbsoluteLength {
    fn lerp(a: AbsoluteLength, b: AbsoluteLength, t: f32) -> AbsoluteLength {
        match (a, b) {
            (AbsoluteLength::Pixels(a), AbsoluteLength::Pixels(b)) => {
                AbsoluteLength::Pixels(Pixels::lerp(a, b, t))
            }
            (AbsoluteLength::Rems(a), AbsoluteLength::Rems(b)) => {
                AbsoluteLength::Rems(Rems::lerp(a, b, t))
            }
            (a, b) => discrete(a, b, t),
        }
    }
}

/// As `AbsoluteLength`: a fraction and an absolute length have no common space, so they jump at `t = 0.5`.
impl Lerp for DefiniteLength {
    fn lerp(a: DefiniteLength, b: DefiniteLength, t: f32) -> DefiniteLength {
        match (a, b) {
            (DefiniteLength::Absolute(a), DefiniteLength::Absolute(b)) => {
                DefiniteLength::Absolute(AbsoluteLength::lerp(a, b, t))
            }
            (DefiniteLength::Fraction(a), DefiniteLength::Fraction(b)) => {
                DefiniteLength::Fraction(f32::lerp(a, b, t))
            }
            (a, b) => discrete(a, b, t),
        }
    }
}

fn discrete<T>(a: T, b: T, t: f32) -> T {
    if t < 0.5 { a } else { b }
}

/// Flutter's `Offset.lerp`, per axis.
impl<T: Lerp + Clone + Debug + Default + PartialEq> Lerp for Point<T> {
    fn lerp(a: Self, b: Self, t: f32) -> Self {
        Point {
            x: T::lerp(a.x, b.x, t),
            y: T::lerp(a.y, b.y, t),
        }
    }
}

/// Flutter's `Size.lerp`, per axis.
impl<T: Lerp + Clone + Debug + Default + PartialEq> Lerp for Size<T> {
    fn lerp(a: Self, b: Self, t: f32) -> Self {
        Size {
            width: T::lerp(a.width, b.width, t),
            height: T::lerp(a.height, b.height, t),
        }
    }
}

/// Flutter's `Rect.lerp`: origin and size lerp, so every edge moves linearly.
impl<T: Lerp + Clone + Debug + Default + PartialEq> Lerp for Bounds<T> {
    fn lerp(a: Self, b: Self, t: f32) -> Self {
        Bounds {
            origin: Point::lerp(a.origin, b.origin, t),
            size: Size::lerp(a.size, b.size, t),
        }
    }
}

/// Flutter's `EdgeInsets.lerp`, per edge.
impl<T: Lerp + Clone + Debug + Default + PartialEq> Lerp for Edges<T> {
    fn lerp(a: Self, b: Self, t: f32) -> Self {
        Edges {
            top: T::lerp(a.top, b.top, t),
            right: T::lerp(a.right, b.right, t),
            bottom: T::lerp(a.bottom, b.bottom, t),
            left: T::lerp(a.left, b.left, t),
        }
    }
}

/// Flutter's `BorderRadius.lerp`, per corner.
impl<T: Lerp + Clone + Debug + Default + PartialEq> Lerp for Corners<T> {
    fn lerp(a: Self, b: Self, t: f32) -> Self {
        Corners {
            top_left: T::lerp(a.top_left, b.top_left, t),
            top_right: T::lerp(a.top_right, b.top_right, t),
            bottom_right: T::lerp(a.bottom_right, b.bottom_right, t),
            bottom_left: T::lerp(a.bottom_left, b.bottom_left, t),
        }
    }
}

/// Flutter's `Color.lerp`: each RGBA channel lerps, then clamps to `[0, 1]`.
impl Lerp for Rgba {
    fn lerp(a: Rgba, b: Rgba, t: f32) -> Rgba {
        let channel = |a: f32, b: f32| (a * (1.0 - t) + b * t).clamp(0.0, 1.0);
        Rgba {
            r: channel(a.r, b.r),
            g: channel(a.g, b.g),
            b: channel(a.b, b.b),
            a: channel(a.a, b.a),
        }
    }
}

/// Flutter's `Color.lerp` through RGB, so red to green passes brown as in Flutter (GPUI's `Interpolate` turns the hue).
impl Lerp for Hsla {
    fn lerp(a: Hsla, b: Hsla, t: f32) -> Hsla {
        Rgba::lerp(a.into(), b.into(), t).into()
    }
}

/// A backdrop material's number fields as (read, write) rows: `lerp` moves each one. Add a row per new field of
/// `BackdropMaterial` (fork patch 0150), or it keeps `a`'s value.
type MaterialField = (
    fn(&BackdropMaterial) -> f32,
    fn(BackdropMaterial, f32) -> BackdropMaterial,
);
const MATERIAL_FIELDS: [MaterialField; 43] = [
    (|m| m.bezel, BackdropMaterial::bezel),
    (|m| m.curve, BackdropMaterial::curve),
    (|m| m.depth, BackdropMaterial::depth),
    (|m| m.soft, BackdropMaterial::soft),
    (|m| m.ior, BackdropMaterial::ior),
    (|m| m.dispersion, BackdropMaterial::dispersion),
    (|m| m.gap, BackdropMaterial::gap),
    (|m| m.frost, BackdropMaterial::frost),
    (|m| m.milk, BackdropMaterial::milk),
    (|m| m.stain, BackdropMaterial::stain),
    (|m| m.saturation, BackdropMaterial::saturation),
    (|m| m.luminosity, BackdropMaterial::luminosity),
    (|m| m.grain, BackdropMaterial::grain),
    (|m| m.edge, BackdropMaterial::edge),
    (|m| m.shine, BackdropMaterial::shine),
    (|m| m.opacity, BackdropMaterial::opacity),
    (|m| m.glow_x, BackdropMaterial::glow_x),
    (|m| m.glow_y, BackdropMaterial::glow_y),
    (|m| m.glow_radius, BackdropMaterial::glow_radius),
    (|m| m.glow, BackdropMaterial::glow),
    (|m| m.morph_x, BackdropMaterial::morph_x),
    (|m| m.morph_y, BackdropMaterial::morph_y),
    (|m| m.morph_width, BackdropMaterial::morph_width),
    (|m| m.morph_height, BackdropMaterial::morph_height),
    (|m| m.morph_radius, BackdropMaterial::morph_radius),
    (|m| m.morph, BackdropMaterial::morph),
    (|m| m.mask_start, BackdropMaterial::mask_start),
    (|m| m.mask_end, BackdropMaterial::mask_end),
    (|m| m.mask_start_x, BackdropMaterial::mask_start_x),
    (|m| m.mask_start_y, BackdropMaterial::mask_start_y),
    (|m| m.mask_end_x, BackdropMaterial::mask_end_x),
    (|m| m.mask_end_y, BackdropMaterial::mask_end_y),
    // A spring past its target would turn the edge's bend inside out: it stops at 0 and 1.
    (|m| m.refract, |m, refract| m.refract(refract.clamp(0., 1.))),
    (|m| m.band, BackdropMaterial::band),
    (|m| m.steepness, BackdropMaterial::steepness),
    (|m| m.density, BackdropMaterial::density),
    (|m| m.body, BackdropMaterial::body),
    (|m| m.rim_path, BackdropMaterial::rim_path),
    (|m| m.cover, BackdropMaterial::cover),
    (|m| m.shade, BackdropMaterial::shade),
    (|m| m.line, BackdropMaterial::line),
    (|m| m.line_at, BackdropMaterial::line_at),
    (|m| m.hairline, BackdropMaterial::hairline),
];

/// Glass changing into other glass (the owner's glass shader's `arrive`: the bezel, depth and frost settle while the
/// shine comes up): every field lerps, the colours as `Hsla` does; the model, which has no between, changes halfway. So `Tween<BackdropMaterial>` is an
/// `Animatable<BackdropMaterial>`, driven by any `Motion<f32>` progress.
impl Lerp for BackdropMaterial {
    fn lerp(a: BackdropMaterial, b: BackdropMaterial, t: f32) -> BackdropMaterial {
        let model = match t < 0.5 {
            true => a.model,
            false => b.model,
        };
        MATERIAL_FIELDS
            .iter()
            .fold(a, |m, (read, write)| {
                write(m, f32::lerp(read(&a), read(&b), t))
            })
            .tint(Hsla::lerp(a.tint, b.tint, t))
            .fallback(Hsla::lerp(a.fallback, b.fallback, t))
            .model(model)
    }
}
