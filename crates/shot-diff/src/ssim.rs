//! Ported from scikit-image src/skimage/metrics/_structural_similarity.py (`structural_similarity`) and
//! src/skimage/color/colorconv.py (`rgb2gray`) @ ee0a7a3ebd9ac8c2602f40e55bc015a3c8a81ae8 (v0.26.0).
//! Copyright 2009-2022 the scikit-image team. BSD-3-Clause, see crates/shot-diff/LICENSE-SCIKIT-IMAGE.
//!
//! skimage's defaults on a grayscale image: a 7×7 uniform window, K1 0.01, K2 0.03, sample covariance, and the mean
//! taken after cropping the window radius from every edge, so only windows wholly inside the image count. Those are
//! summed here with summed-area tables instead of `uniform_filter`. Added: an ignore mask (a window whose centre is
//! masked is left out of the mean). Dropped (third_party/scikit-image/PORTED.md): Gaussian weights, the gradient,
//! the full SSIM image, other window sizes and channel loops.

use crate::Error;

const WIN_SIZE: usize = 7; // backwards compatibility
const K1: f64 = 0.01;
const K2: f64 = 0.03;

/// skimage's `rgb2gray` of an RGBA image (alpha ignored), in [0, 1].
pub fn rgb2gray(rgba: &[u8]) -> Vec<f64> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            (0.2125 * f64::from(p[0]) + 0.7154 * f64::from(p[1]) + 0.0721 * f64::from(p[2])) / 255.0
        })
        .collect()
}

/// The mean structural similarity index between two grayscale images in [0, `data_range`]; `ignore` has one byte
/// per pixel, non-zero to leave out the window centred there. `None` when no window is left.
pub fn structural_similarity(
    im1: &[f64],
    im2: &[f64],
    width: usize,
    height: usize,
    data_range: f64,
    ignore: Option<&[u8]>,
) -> Result<Option<f64>, Error> {
    if im1.len() != width * height || im2.len() != im1.len() {
        return Err(Error::SizeMismatch(format!(
            "structural_similarity: {}x{} images, got {} and {} pixels",
            width,
            height,
            im1.len(),
            im2.len()
        )));
    }
    if width < WIN_SIZE || height < WIN_SIZE {
        return Err(Error::SizeMismatch(format!(
            "win_size exceeds image extent: {width}x{height} is smaller than {WIN_SIZE}x{WIN_SIZE}"
        )));
    }
    let np = (WIN_SIZE * WIN_SIZE) as f64;
    // filter has already normalized by NP
    let cov_norm = np / (np - 1.0); // sample covariance
    let sums = [
        Summed::new(width, height, |i| im1[i]),
        Summed::new(width, height, |i| im2[i]),
        Summed::new(width, height, |i| im1[i] * im1[i]),
        Summed::new(width, height, |i| im2[i] * im2[i]),
        Summed::new(width, height, |i| im1[i] * im2[i]),
    ];
    let c1 = (K1 * data_range).powi(2);
    let c2 = (K2 * data_range).powi(2);
    // to avoid edge effects will ignore filter radius strip around edges
    let pad = (WIN_SIZE - 1) / 2;
    let (mut total, mut count) = (0.0, 0usize);
    for y in pad..height - pad {
        for x in pad..width - pad {
            if ignore.is_some_and(|mask| mask[y * width + x] != 0) {
                continue;
            }
            // compute (weighted) means, variances and covariances
            let [ux, uy, uxx, uyy, uxy] = sums.each_ref().map(|s| s.window(x - pad, y - pad) / np);
            let vx = cov_norm * (uxx - ux * ux);
            let vy = cov_norm * (uyy - uy * uy);
            let vxy = cov_norm * (uxy - ux * uy);
            let (a1, a2, b1, b2) = (
                2.0 * ux * uy + c1,
                2.0 * vxy + c2,
                ux * ux + uy * uy + c1,
                vx + vy + c2,
            );
            total += (a1 * a2) / (b1 * b2);
            count += 1;
        }
    }
    Ok((count > 0).then(|| total / count as f64))
}

/// A summed-area table: the sum of any WIN_SIZE × WIN_SIZE window in four reads.
struct Summed {
    width: usize,
    table: Vec<f64>,
}

impl Summed {
    fn new(width: usize, height: usize, value: impl Fn(usize) -> f64) -> Self {
        let stride = width + 1;
        let mut table = vec![0.0; stride * (height + 1)];
        for y in 0..height {
            let mut row = 0.0;
            for x in 0..width {
                row += value(y * width + x);
                table[(y + 1) * stride + x + 1] = table[y * stride + x + 1] + row;
            }
        }
        Self { width, table }
    }

    fn window(&self, x: usize, y: usize) -> f64 {
        let stride = self.width + 1;
        let at = |x: usize, y: usize| self.table[y * stride + x];
        at(x + WIN_SIZE, y + WIN_SIZE) - at(x, y + WIN_SIZE) - at(x + WIN_SIZE, y) + at(x, y)
    }
}
