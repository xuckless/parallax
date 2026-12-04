//! Ported from mapbox/pixelmatch index.js @ bddb61314b2db3ad7e6f1ec57b38bf2dbae81184 (v8.0.0).
//! Copyright (c) 2025, Mapbox. ISC License, see crates/shot-diff/LICENSE-PIXELMATCH.
//!
//! Compares two equally sized RGBA images pixel by pixel: a pixel differs when the OKLab HyAB distance between the
//! two exceeds `threshold` (1 is black against white) and it is not anti-aliasing in either image. Dropped
//! (third_party/pixelmatch/PORTED.md): the `windowSize` mode, the input type checks (Rust's types do them) and the
//! direct-mapped OKLab cache (a speed-up holding mutable global state); the lookup tables are built per call.

use crate::Error;

/// pixelmatch's options; `Default` is pixelmatch's defaults.
#[derive(Clone, Debug)]
pub struct Options<'a> {
    /// Matching threshold (0 to 1), the maximum OKLab HyAB distance for pixels to count as equal.
    pub threshold: f64,
    /// Count anti-aliased pixels as differences instead of detecting and ignoring them.
    pub include_aa: bool,
    /// Opacity of the original image in the diff output.
    pub alpha: f64,
    pub aa_color: [u8; 3],
    pub diff_color: [u8; 3],
    /// Colour of differing pixels that are darker in img2 than in img1 (`None`: `diff_color`).
    pub diff_color_alt: Option<[u8; 3]>,
    /// Draw the diff over a transparent background (a mask).
    pub diff_mask: bool,
    /// Blend semi-transparent pixels against a checkerboard (true) or plain white (false) when comparing.
    pub checkerboard: bool,
    /// One byte per pixel; a non-zero byte skips that pixel.
    pub ignore_mask: Option<&'a [u8]>,
}

impl Default for Options<'_> {
    fn default() -> Self {
        Self {
            threshold: 0.1,
            include_aa: false,
            alpha: 0.1,
            aa_color: [255, 255, 0],
            diff_color: [255, 0, 0],
            diff_color_alt: None,
            diff_mask: false,
            checkerboard: true,
            ignore_mask: None,
        }
    }
}

/// The number of mismatched pixels; draws the diff into `output` when given.
pub fn pixelmatch(
    img1: &[u8],
    img2: &[u8],
    mut output: Option<&mut [u8]>,
    width: usize,
    height: usize,
    options: &Options,
) -> Result<usize, Error> {
    if img1.len() != img2.len() || output.as_ref().is_some_and(|o| o.len() != img1.len()) {
        return Err(Error::SizeMismatch(format!(
            "Image sizes do not match. Image 1 size: {}, image 2 size: {}",
            img1.len(),
            img2.len()
        )));
    }
    let len = width * height;
    if img1.len() != len * 4 {
        return Err(Error::SizeMismatch(format!(
            "Image data size does not match width/height. Expecting {}. Got {}",
            len * 4,
            img1.len()
        )));
    }
    if let Some(mask) = options.ignore_mask
        && mask.len() != len
    {
        return Err(Error::SizeMismatch(format!(
            "Ignore mask size does not match image width/height. Expecting {len}. Got {}",
            mask.len()
        )));
    }
    let ignored = |i: usize| options.ignore_mask.is_some_and(|mask| mask[i] != 0);
    let a32: Vec<u32> = words(img1);
    let b32: Vec<u32> = words(img2);

    // check if images are identical
    let identical = (0..len).all(|i| a32[i] == b32[i] || ignored(i));
    if identical {
        // fast path if identical
        if let Some(output) = output.as_deref_mut()
            && !options.diff_mask
        {
            for pos in (0..len).map(|i| i * 4) {
                draw_gray_pixel(output, pos, img1, options.alpha);
            }
        }
        return Ok(0);
    }

    let tables = Tables::new();
    let [aa_r, aa_g, aa_b] = options.aa_color;
    let [diff_r, diff_g, diff_b] = options.diff_color;
    let [alt_r, alt_g, alt_b] = options.diff_color_alt.unwrap_or(options.diff_color);
    let mut diff = 0;

    // compare each pixel of one image against the other one
    for i in 0..len {
        let pos = i * 4;
        // whether the HyAB OKLab distance exceeds the threshold: 0 if not, ±1 if yes (negative if img2 pixel is darker)
        let delta = if a32[i] == b32[i] || ignored(i) {
            0
        } else {
            tables.color_delta(img1, img2, pos, options.checkerboard, options.threshold)
        };

        // the color difference is above the threshold
        if delta != 0 {
            let x = i % width;
            let y = i / width;
            // check it's a real rendering difference or just anti-aliasing
            let is_excluded_aa = !options.include_aa
                && (antialiased(img1, x, y, width, height, &a32, &b32)
                    || antialiased(img2, x, y, width, height, &b32, &a32));
            if is_excluded_aa {
                // one of the pixels is anti-aliasing; draw as yellow and do not count as difference
                if let Some(output) = output.as_deref_mut()
                    && !options.diff_mask
                {
                    draw_pixel(output, pos, aa_r, aa_g, aa_b);
                }
            } else {
                // found substantial difference not caused by anti-aliasing; draw it as such
                if let Some(output) = output.as_deref_mut() {
                    if delta < 0 {
                        draw_pixel(output, pos, alt_r, alt_g, alt_b);
                    } else {
                        draw_pixel(output, pos, diff_r, diff_g, diff_b);
                    }
                }
                diff += 1;
            }
        } else if let Some(output) = output.as_deref_mut()
            && !options.diff_mask
        {
            // pixels are similar; draw background as grayscale image blended with white
            draw_gray_pixel(output, pos, img1, options.alpha);
        }
    }
    Ok(diff)
}

/// The image as one native-endian word per pixel, for whole-pixel equality (pixelmatch's `Uint32Array` views).
fn words(img: &[u8]) -> Vec<u32> {
    img.as_chunks::<4>()
        .0
        .iter()
        .map(|p| u32::from_ne_bytes(*p))
        .collect()
}

/// Check if a pixel is likely a part of anti-aliasing;
/// based on "Anti-aliased Pixel and Intensity Slope Detector" paper by V. Vysniauskas, 2009
fn antialiased(
    img: &[u8],
    x1: usize,
    y1: usize,
    width: usize,
    height: usize,
    a32: &[u32],
    b32: &[u32],
) -> bool {
    let x0 = x1.saturating_sub(1);
    let y0 = y1.saturating_sub(1);
    let x2 = if x1 < width - 1 { x1 + 1 } else { width - 1 };
    let y2 = if y1 < height - 1 { y1 + 1 } else { height - 1 };
    let pos4 = (y1 * width + x1) * 4;
    // cache the center pixel's RGBA once instead of re-reading it on every neighbor comparison
    let centre = [img[pos4], img[pos4 + 1], img[pos4 + 2], img[pos4 + 3]];
    let mut zeroes = usize::from(x1 == x0 || x1 == x2 || y1 == y0 || y1 == y2);
    let (mut min, mut max) = (0.0, 0.0);
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (0, 0, 0, 0);

    // go through 8 adjacent pixels
    for x in x0..=x2 {
        for y in y0..=y2 {
            if x == x1 && y == y1 {
                continue;
            }
            // brightness delta between the center pixel and adjacent one
            let delta = brightness_delta(img, (y * width + x) * 4, centre);

            // count the number of equal, darker and brighter adjacent pixels
            if delta == 0.0 {
                zeroes += 1;
                // if found more than 2 equal siblings, it's definitely not anti-aliasing
                if zeroes > 2 {
                    return false;
                }
            // remember the darkest pixel
            } else if delta < min {
                min = delta;
                (min_x, min_y) = (x, y);
            // remember the brightest pixel
            } else if delta > max {
                max = delta;
                (max_x, max_y) = (x, y);
            }
        }
    }

    // if there are no both darker and brighter pixels among siblings, it's not anti-aliasing
    if min == 0.0 || max == 0.0 {
        return false;
    }

    // if either the darkest or the brightest pixel has 3+ equal siblings in both images
    // (definitely not anti-aliased), this pixel is anti-aliased
    (has_many_siblings(a32, min_x, min_y, width, height)
        && has_many_siblings(b32, min_x, min_y, width, height))
        || (has_many_siblings(a32, max_x, max_y, width, height)
            && has_many_siblings(b32, max_x, max_y, width, height))
}

/// Check if a pixel has 3+ adjacent pixels of the same color.
fn has_many_siblings(img: &[u32], x1: usize, y1: usize, width: usize, height: usize) -> bool {
    let x0 = x1.saturating_sub(1);
    let y0 = y1.saturating_sub(1);
    let x2 = if x1 < width - 1 { x1 + 1 } else { width - 1 };
    let y2 = if y1 < height - 1 { y1 + 1 } else { height - 1 };
    let val = img[y1 * width + x1];
    let mut zeroes = usize::from(x1 == x0 || x1 == x2 || y1 == y0 || y1 == y2);

    // go through 8 adjacent pixels
    for x in x0..=x2 {
        for y in y0..=y2 {
            if x == x1 && y == y1 {
                continue;
            }
            zeroes += usize::from(val == img[y * width + x]);
            if zeroes > 2 {
                return true;
            }
        }
    }
    false
}

const TOE_K1: f64 = 0.206;
const TOE_K2: f64 = 0.03;
const TOE_K3: f64 = (1.0 + TOE_K1) / (1.0 + TOE_K2);
const CBRT_N: usize = 4096;
const CBRT_EXACT: usize = 8;
/// The linear sRGB → LMS matrix rows (Ottosson's OKLab, M1), applied per channel.
const LMS: [[f64; 3]; 3] = [
    [0.4122214708, 0.5363325363, 0.0514459929],
    [0.2119034982, 0.6806995451, 0.1073969566],
    [0.0883024619, 0.2817188376, 0.6299787005],
];

/// pixelmatch's lookup tables: sRGB [0..255] -> linear [0..1] (padded with a 257th entry for interpolation) and the
/// cube root over [0..1].
struct Tables {
    lin: [f64; 257],
    cbrt: Vec<f64>,
}

impl Tables {
    fn new() -> Self {
        let mut lin = [0.0; 257];
        for (i, value) in lin.iter_mut().enumerate().take(256) {
            let c = i as f64 / 255.0;
            *value = if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            };
        }
        lin[256] = lin[255];
        let cbrt = (0..=CBRT_N + 1)
            .map(|i| (i as f64 / CBRT_N as f64).cbrt())
            .collect();
        Self { lin, cbrt }
    }

    /// sRGB->linear for a fractional [0..255] channel value via linear interpolation of LIN
    fn lin_lut(&self, x: f64) -> f64 {
        let i = x as usize;
        self.lin[i] + (self.lin[i + 1] - self.lin[i]) * (x - i as f64)
    }

    /// cube root over [0..1] via lookup table with linear interpolation
    fn cbrt_lut(&self, x: f64) -> f64 {
        let t = x * CBRT_N as f64;
        let i = t as usize;
        // cbrt curves hardest right above zero, where linear interpolation between samples is off by
        // up to 50%; that lands on near-black pixels, whose differences it then wildly over-weights
        if i < CBRT_EXACT {
            return x.cbrt();
        }
        self.cbrt[i] + (self.cbrt[i + 1] - self.cbrt[i]) * (t - i as f64)
    }

    /// Cube-rooted LMS of a linear RGB colour.
    fn lms(&self, rgb: [f64; 3]) -> [f64; 3] {
        LMS.map(|row| self.cbrt_lut(row[0] * rgb[0] + row[1] * rgb[1] + row[2] * rgb[2]))
    }

    /// Calculate the perceptual color difference between two pixels using the OKLab color space
    /// (Björn Ottosson, 2020, https://bottosson.github.io/posts/oklab/) with the HyAB metric
    /// (|ΔLr| + √(Δa² + Δb²); Abasi et al. 2019), which tracks large color differences well.
    /// The Lr lightness is Ottosson's toe-corrected OKLab lightness, which avoids over-expanding
    /// near-black image/display differences while preserving the black-white 0..1 scale.
    /// Returns 0 if below the threshold, otherwise ±1 (negative if the img2 pixel is darker).
    fn color_delta(
        &self,
        img1: &[u8],
        img2: &[u8],
        k: usize,
        checkerboard: bool,
        max_delta: f64,
    ) -> i8 {
        let (a1, a2) = (f64::from(img1[k + 3]), f64::from(img2[k + 3]));
        let (lms1, lms2) = if img1[k + 3] == 255 && img2[k + 3] == 255 {
            // fast path for opaque colors: whole channel values index the table directly
            let opaque =
                |img: &[u8]| self.lms([0, 1, 2].map(|c| self.lin[usize::from(img[k + c])]));
            (opaque(img1), opaque(img2))
        } else {
            // blend pixels with background
            let mut background = [255.0; 3];
            if checkerboard {
                // pick one of 8 dark/light background colors per pixel from the top 3 bits of a Fibonacci
                // hash of its index (uniform and independent per channel), so that no pair of colors that
                // only differ in alpha can look alike over more than 1/8 of the pixels
                let h = ((k >> 2) as u32).wrapping_mul(0x9e37_79b1);
                background = [h >> 31, (h >> 30) & 1, (h >> 29) & 1]
                    .map(|bit| 48.0 + 159.0 * f64::from(bit));
            }
            // blended channel values are fractional, so interpolate the sRGB->linear LUT
            let blend = |img: &[u8], a: f64| {
                self.lms([0, 1, 2].map(|c| {
                    self.lin_lut((f64::from(img[k + c]) * a + background[c] * (255.0 - a)) / 255.0)
                }))
            };
            (blend(img1, a1), blend(img2, a2))
        };
        oklab_hyab_delta(
            lightness(lms1) - lightness(lms2),
            lms1[0] - lms2[0],
            lms1[1] - lms2[1],
            lms1[2] - lms2[2],
            max_delta,
        )
    }
}

/// HyAB distance = |dLr| + sqrt(da^2 + db^2); compare against maxDelta without the sqrt:
/// it stays below the threshold iff |dLr| <= maxDelta and da^2 + db^2 <= (maxDelta - |dLr|)^2
fn oklab_hyab_delta(d_lr: f64, dl: f64, dm: f64, ds: f64, max_delta: f64) -> i8 {
    let rest = max_delta - d_lr.abs();
    if rest >= 0.0 {
        let da = 1.9779984951 * dl - 2.4285922050 * dm + 0.4505937099 * ds;
        let db = 0.0259040371 * dl + 0.7827717662 * dm - 0.8086757660 * ds;
        if da * da + db * db <= rest * rest {
            return 0;
        }
    }
    // encode whether the pixel lightens or darkens in the sign
    if d_lr > 0.0 { -1 } else { 1 }
}

/// Toe-corrected OKLab lightness (Lr) from cube-rooted LMS values.
fn lightness([l, m, s]: [f64; 3]) -> f64 {
    let lightness = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s;
    let x = TOE_K3 * lightness - TOE_K1;
    0.5 * (x + (x * x + 4.0 * TOE_K2 * TOE_K3 * lightness).sqrt())
}

/// Brightness-only color delta for the anti-aliasing detector: gamma-space Rec.601 luma, semi-transparent pixels
/// composited over white; when the composited luma delta cancels out but alpha differs, the alpha delta gives the
/// ramp direction.
fn brightness_delta(img: &[u8], m: usize, [r1, g1, b1, a1]: [u8; 4]) -> f64 {
    let [r2, g2, b2, a2] = [img[m], img[m + 1], img[m + 2], img[m + 3]].map(f64::from);
    let [r1, g1, b1, a1] = [r1, g1, b1, a1].map(f64::from);
    let (mut dr, mut dg, mut db) = (r1 - r2, g1 - g2, b1 - b2);
    let da = a1 - a2;
    if dr == 0.0 && dg == 0.0 && db == 0.0 && da == 0.0 {
        return 0.0;
    }
    if a1 < 255.0 || a2 < 255.0 {
        dr = (r1 * a1 - r2 * a2 - 255.0 * da) / 255.0;
        dg = (g1 * a1 - g2 * a2 - 255.0 * da) / 255.0;
        db = (b1 * a1 - b2 * a2 - 255.0 * da) / 255.0;
        let d = dr * 0.29889531 + dg * 0.58662247 + db * 0.11448223;
        return if d == 0.0 && da != 0.0 { da / 2.0 } else { d };
    }
    dr * 0.29889531 + dg * 0.58662247 + db * 0.11448223
}

fn draw_pixel(output: &mut [u8], pos: usize, r: u8, g: u8, b: u8) {
    output[pos..pos + 4].copy_from_slice(&[r, g, b, 255]);
}

fn draw_gray_pixel(output: &mut [u8], i: usize, img: &[u8], alpha: f64) {
    let luma = f64::from(img[i]) * 0.29889531
        + f64::from(img[i + 1]) * 0.58662247
        + f64::from(img[i + 2]) * 0.11448223;
    let val = 255.0 + (luma - 255.0) * alpha * f64::from(img[i + 3]) / 255.0;
    // JavaScript stores into a Uint8Array by truncating the value modulo 256; the value lies in [0, 255].
    let val = val as u8;
    draw_pixel(output, i, val, val, val);
}
