//! Ported from scikit-image src/skimage/color/delta_e.py (`deltaE_ciede2000`) and src/skimage/color/colorconv.py
//! (`rgb2xyz`, `xyz2lab`, `_cart2polar_2pi`) @ ee0a7a3ebd9ac8c2602f40e55bc015a3c8a81ae8 (v0.26.0).
//! Copyright 2009-2022 the scikit-image team. BSD-3-Clause, see crates/shot-diff/LICENSE-SCIKIT-IMAGE.
//!
//! Per pixel instead of per array; D65, 2° observer only (skimage's defaults). Dropped
//! (third_party/scikit-image/PORTED.md): the array plumbing (`channel_axis`, dtype promotion), the other illuminants
//! and observers.

use std::f64::consts::PI;

/// From sRGB specification
const XYZ_FROM_RGB: [[f64; 3]; 3] = [
    [0.412453, 0.357580, 0.180423],
    [0.212671, 0.715160, 0.072169],
    [0.019334, 0.119193, 0.950227],
];

/// The D65 illuminant, 2° observer: skimage's `_illuminants["D65"]["2"]` (its `lab_ref_white`).
const D65: [f64; 3] = [0.95047, 1.0, 1.08883];

/// CIE L*a*b* of an sRGB byte colour: skimage's `rgb2lab(rgb)`, i.e. `xyz2lab(rgb2xyz(rgb))`.
pub fn rgb2lab(rgb: [u8; 3]) -> [f64; 3] {
    // rgb2xyz: follow the algorithm from http://www.easyrgb.com/index.php
    // except we don't multiply/divide by 100 in the conversion
    let linear = rgb.map(|c| {
        let c = f64::from(c) / 255.0;
        if c > 0.04045 {
            ((c + 0.055) / 1.055).powf(2.4)
        } else {
            c / 12.92
        }
    });
    let xyz = XYZ_FROM_RGB.map(|row| row[0] * linear[0] + row[1] * linear[1] + row[2] * linear[2]);
    // xyz2lab: scale by CIE XYZ tristimulus values of the reference white point
    let [x, y, z] = [0, 1, 2].map(|i| {
        let v = xyz[i] / D65[i];
        // Nonlinear distortion and linear transformation
        if v > 0.008856 {
            v.cbrt()
        } else {
            7.787 * v + 16.0 / 116.0
        }
    });
    // Vector scaling
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

/// convert cartesian coordinates to polar (uses non-standard theta range!)
/// NON-STANDARD RANGE! Maps to ``(0, 2*pi)`` rather than usual ``(-pi, +pi)``
fn cart2polar_2pi(x: f64, y: f64) -> (f64, f64) {
    let (r, t) = (x.hypot(y), y.atan2(x));
    (r, if t < 0.0 { t + 2.0 * PI } else { t })
}

/// Color difference as given by the CIE 2000 standard, with kL = kC = kH = 1 ("acceptably close").
pub fn delta_e_ciede2000(lab1: [f64; 3], lab2: [f64; 3]) -> f64 {
    let ([l1, a1, b1], [l2, a2, b2]) = (lab1, lab2);
    let (k_l, k_c, k_h) = (1.0, 1.0, 1.0);

    // distort `a` based on average chroma
    // then convert to lch coordinates from distorted `a`
    // all subsequence calculations are in the new coordinates
    // (often denoted "prime" in the literature)
    let cbar = 0.5 * (a1.hypot(b1) + a2.hypot(b2));
    let c7 = cbar.powi(7);
    let g = 0.5 * (1.0 - (c7 / (c7 + 25f64.powi(7))).sqrt());
    let scale = 1.0 + g;
    let (c1, h1) = cart2polar_2pi(a1 * scale, b1);
    let (c2, h2) = cart2polar_2pi(a2 * scale, b2);
    // recall that c, h are polar coordinates.  c==r, h==theta

    // cide2000 has four terms to delta_e:
    // 1) Luminance term
    // 2) Hue term
    // 3) Chroma term
    // 4) hue Rotation term

    // lightness term
    let lbar = 0.5 * (l1 + l2);
    let tmp = (lbar - 50.0).powi(2);
    let sl = 1.0 + 0.015 * tmp / (20.0 + tmp).sqrt();
    let l_term = (l2 - l1) / (k_l * sl);

    // chroma term
    let cbar = 0.5 * (c1 + c2); // new coordinates
    let sc = 1.0 + 0.045 * cbar;
    let c_term = (c2 - c1) / (k_c * sc);

    // hue term
    let h_diff = h2 - h1;
    let h_sum = h1 + h2;
    let cc = c1 * c2;

    let mut dh = h_diff;
    if h_diff > PI {
        dh -= 2.0 * PI;
    }
    if h_diff < -PI {
        dh += 2.0 * PI;
    }
    if cc == 0.0 {
        dh = 0.0; // if r == 0, dtheta == 0
    }
    let dh_term = 2.0 * cc.sqrt() * (dh / 2.0).sin();

    let mut hbar = h_sum;
    if cc != 0.0 && h_diff.abs() > PI {
        hbar += if h_sum < 2.0 * PI {
            2.0 * PI
        } else {
            -2.0 * PI
        };
    }
    if cc == 0.0 {
        hbar *= 2.0;
    }
    hbar *= 0.5;

    let t = 1.0 - 0.17 * (hbar - 30f64.to_radians()).cos()
        + 0.24 * (2.0 * hbar).cos()
        + 0.32 * (3.0 * hbar + 6f64.to_radians()).cos()
        - 0.20 * (4.0 * hbar - 63f64.to_radians()).cos();
    let sh = 1.0 + 0.015 * cbar * t;

    let h_term = dh_term / (k_h * sh);

    // hue rotation
    let c7 = cbar.powi(7);
    let rc = 2.0 * (c7 / (c7 + 25f64.powi(7))).sqrt();
    let dtheta = 30f64.to_radians() * (-((hbar.to_degrees() - 275.0) / 25.0).powi(2)).exp();
    let r_term = -(2.0 * dtheta).sin() * rc * c_term * h_term;

    // put it all together
    let de2 = l_term.powi(2) + c_term.powi(2) + h_term.powi(2) + r_term;
    de2.max(0.0).sqrt()
}
