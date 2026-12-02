// Ported from longbridge/gpui-kit crates/base/src/value_mapping.rs and the mapping half of crates/base/src/slider.rs
// (`percentage_to_value`, `value_to_percentage`) @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE.
//
// Dropped: `is_linear`/`is_logarithmic` (no caller). Changed: the builder's asserts (`min` above zero, `max` above
// `min` for a logarithmic mapping) become a fallback to the linear mapping while the bounds do not fit, so no
// library code panics and builder order does not matter.

//! How a slider maps a value to a place along its track and back.

use std::rc::Rc;

/// How a slider maps its position to a value.
///
/// [`ValueMapping::Linear`] and [`ValueMapping::Logarithmic`] are the built-in mappings. [`ValueMapping::Custom`]
/// takes a pair of inverse functions when a parameter follows its own curve.
///
/// The functions must be monotonic and inverse to each other. Inputs are clamped to `0.0..=1.0` and `min..=max`,
/// and a non-finite result falls back to the low end.
#[derive(Clone, Default)]
pub enum ValueMapping {
    /// Values change uniformly across the slider range.
    #[default]
    Linear,
    /// The distance between values grows exponentially, for parameters with a large range where small changes
    /// matter more at low values: volume, frequency, zoom. Moving the slider 1/3 of the way over 1..1000 yields
    /// ~10, 2/3 yields ~100. Needs `0 < min < max`; other bounds map linearly.
    Logarithmic,
    /// A caller-supplied pair of inverse mappings between a value and its fraction of the range.
    Custom {
        /// Maps a value inside `min..=max` to `0.0..=1.0`.
        to_normalized: Rc<dyn Fn(f32) -> f32>,
        /// Maps `0.0..=1.0` back to a value inside `min..=max`.
        from_normalized: Rc<dyn Fn(f32) -> f32>,
    },
}

impl ValueMapping {
    /// A custom mapping from a pair of inverse functions: `to_normalized` maps a value to its fraction of the range,
    /// `from_normalized` maps that fraction back to a value.
    pub fn custom(
        to_normalized: impl Fn(f32) -> f32 + 'static,
        from_normalized: impl Fn(f32) -> f32 + 'static,
    ) -> Self {
        Self::Custom {
            to_normalized: Rc::new(to_normalized),
            from_normalized: Rc::new(from_normalized),
        }
    }

    /// Whether a logarithmic mapping fits `min..max` (both above zero, `max` above `min`).
    fn logarithmic_fits(min: f32, max: f32) -> bool {
        min > 0. && max > min
    }

    /// Where `value` sits from 0 at `min` to 1 at `max`.
    pub(crate) fn to_fraction(&self, value: f32, min: f32, max: f32) -> f32 {
        // Not `clamp`: while a builder is between its `min` and `max`, `min` can stand above `max`.
        let value = if value.is_finite() {
            value.min(max).max(min)
        } else {
            min
        };
        match self {
            Self::Logarithmic if Self::logarithmic_fits(min, max) => {
                (value / min).log(max / min).clamp(0., 1.)
            }
            Self::Linear | Self::Logarithmic => {
                let range = max - min;
                if range <= 0. {
                    0.
                } else {
                    (value - min) / range
                }
            }
            Self::Custom { to_normalized, .. } => {
                let fraction = to_normalized(value);
                if fraction.is_finite() {
                    fraction.clamp(0., 1.)
                } else {
                    0.
                }
            }
        }
    }

    /// The value at `fraction` (0 at `min`, 1 at `max`).
    pub(crate) fn to_value(&self, fraction: f32, min: f32, max: f32) -> f32 {
        let fraction = if fraction.is_finite() {
            fraction.clamp(0., 1.)
        } else {
            0.
        };
        let value = match self {
            Self::Logarithmic if Self::logarithmic_fits(min, max) => {
                (max / min).powf(fraction) * min
            }
            Self::Linear | Self::Logarithmic => min + (max - min) * fraction,
            Self::Custom {
                from_normalized, ..
            } => from_normalized(fraction),
        };
        if value.is_finite() {
            value.min(max).max(min)
        } else {
            min
        }
    }
}
