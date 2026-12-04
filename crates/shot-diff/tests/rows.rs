//! shot-diff's rows: each port's own tests as tables (pixelmatch's test/test.js, scikit-image's
//! tests/skimage/color/test_delta_e.py data and values its 0.26.0 computes, Playwright's stable rule), plus the
//! crate's own crop, mask and metrics rows. Ported test values keep their source's names in the row names.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::type_complexity,
    reason = "a test: a broken row should stop it; rows are tuples, one per case"
)]

use std::time::Duration;

use shot_diff::{
    Image, Rect, centred, ciede2000, metrics, pixelmatch,
    pixelmatch::Options,
    ssim,
    stable::{Capture, Comparator, MAX_TRIES},
};

fn fixture(name: &str) -> Image {
    let path = format!("{}/tests/fixtures/{name}.png", env!("CARGO_MANIFEST_DIR"));
    Image::decode(&std::fs::read(&path).unwrap()).unwrap()
}

fn pixel(rgba: [u8; 4]) -> Vec<u8> {
    rgba.to_vec()
}

/// pixelmatch test/test.js `diffTest` rows: (name, img1, img2, threshold, diffColorAlt, mismatched pixels). Ported
/// from mapbox/pixelmatch @ bddb613 (ISC); the fixtures are its own. To extend: a row and its fixtures.
const FIXTURE_ROWS: [(&str, &str, &str, f64, Option<[u8; 3]>, usize); 5] = [
    (
        "comparing 1a to 1b, threshold 0.05",
        "1a",
        "1b",
        0.05,
        None,
        152,
    ),
    (
        "comparing 1a to 1b, default threshold",
        "1a",
        "1b",
        0.1,
        None,
        121,
    ),
    ("comparing 1a to 1a, threshold 0", "1a", "1a", 0.0, None, 0),
    (
        "comparing 3a to 3b, threshold 0.05",
        "3a",
        "3b",
        0.05,
        None,
        220,
    ),
    (
        "comparing 7a to 7b, diffColorAlt",
        "7a",
        "7b",
        0.1,
        Some([0, 255, 0]),
        2440,
    ),
];

#[test]
fn pixelmatch_fixture_rows() {
    for (name, a, b, threshold, diff_color_alt, want) in FIXTURE_ROWS {
        let (a, b) = (fixture(a), fixture(b));
        let options = Options {
            threshold,
            diff_color_alt,
            ..Default::default()
        };
        let mut output = vec![0; a.rgba.len()];
        let (w, h) = (a.width as usize, a.height as usize);
        let drawn =
            pixelmatch::pixelmatch(&a.rgba, &b.rgba, Some(&mut output), w, h, &options).unwrap();
        let counted = pixelmatch::pixelmatch(&a.rgba, &b.rgba, None, w, h, &options).unwrap();
        assert_eq!((drawn, counted), (want, want), "{name}");
    }
}

/// pixelmatch test/test.js one-pixel rows: (name, pixel 1, pixel 2, threshold, checkerboard, mismatched).
const PIXEL_ROWS: [(&str, [u8; 4], [u8; 4], f64, bool, usize); 14] = [
    (
        "OKLab metric uses Lr toe correction: 0 vs 13",
        [0, 0, 0, 255],
        [13, 13, 13, 255],
        0.1,
        true,
        0,
    ),
    (
        "OKLab metric uses Lr toe correction: 0 vs 23",
        [0, 0, 0, 255],
        [23, 23, 23, 255],
        0.1,
        true,
        1,
    ),
    (
        "near-black not over-weighted: green 1",
        [0, 0, 0, 255],
        [0, 1, 0, 255],
        0.05,
        true,
        0,
    ),
    (
        "near-black not over-weighted: red 1",
        [0, 0, 0, 255],
        [1, 0, 0, 255],
        0.05,
        true,
        0,
    ),
    (
        "near-black not over-weighted: blue 1",
        [0, 0, 0, 255],
        [0, 0, 1, 255],
        0.05,
        true,
        0,
    ),
    (
        "a genuinely visible step away from black",
        [0, 0, 0, 255],
        [32, 20, 20, 255],
        0.05,
        true,
        1,
    ),
    (
        "#127 pairs: very different",
        [41, 56, 157, 255],
        [41, 56, 0, 255],
        0.1,
        true,
        1,
    ),
    (
        "#127 pairs: clearly different",
        [39, 44, 92, 255],
        [39, 44, 14, 255],
        0.1,
        true,
        1,
    ),
    (
        "#127 pairs: nearly identical",
        [0, 254, 252, 255],
        [94, 254, 252, 255],
        0.1,
        true,
        0,
    ),
    (
        "#127 pairs: imperceptible",
        [0, 254, 252, 255],
        [47, 254, 252, 255],
        0.1,
        true,
        0,
    ),
    (
        "checkerboard: false blends against white",
        [0, 0, 0, 128],
        [127, 127, 127, 255],
        0.1,
        false,
        0,
    ),
    (
        "checkerboard: true tells them apart",
        [0, 0, 0, 128],
        [127, 127, 127, 255],
        0.1,
        true,
        1,
    ),
    (
        "threshold 0: a one-step change differs",
        [10, 20, 30, 255],
        [11, 20, 30, 255],
        0.0,
        true,
        1,
    ),
    (
        "threshold 0: transparent pixels composite equal",
        [0, 0, 0, 0],
        [255, 0, 0, 0],
        0.0,
        true,
        0,
    ),
];

#[test]
fn pixelmatch_pixel_rows() {
    for (name, a, b, threshold, checkerboard, want) in PIXEL_ROWS {
        let options = Options {
            threshold,
            checkerboard,
            ..Default::default()
        };
        let got = pixelmatch::pixelmatch(&pixel(a), &pixel(b), None, 1, 1, &options).unwrap();
        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn pixelmatch_size_rows() {
    let rows: [(&str, usize, usize, usize, &str); 2] = [
        (
            "throws error if image sizes do not match",
            8,
            9,
            2,
            "Image sizes do not match",
        ),
        (
            "throws error if image sizes do not match width and height",
            9,
            9,
            2,
            "Image data size does not match",
        ),
    ];
    for (name, len1, len2, width, want) in rows {
        let error = pixelmatch::pixelmatch(
            &vec![0; len1],
            &vec![0; len2],
            None,
            width,
            1,
            &Options::default(),
        )
        .unwrap_err()
        .to_string();
        assert!(error.starts_with(want), "{name}: {error}");
    }
}

/// Sharma, Wu and Dalal's CIEDE2000 test data, as scikit-image's tests/skimage/color/ciede2000_test_data.txt carries
/// it: (pair, Lab 1, Lab 2, ΔE00). scikit-image checks them to rtol 1e-2; so do these.
const CIEDE2000_ROWS: [(u32, [f64; 3], [f64; 3], f64); 34] = [
    (
        1,
        [50.0000, 2.6772, -79.7751],
        [50.0000, 0.0000, -82.7485],
        2.0425,
    ),
    (
        2,
        [50.0000, 3.1571, -77.2803],
        [50.0000, 0.0000, -82.7485],
        2.8615,
    ),
    (
        3,
        [50.0000, 2.8361, -74.0200],
        [50.0000, 0.0000, -82.7485],
        3.4412,
    ),
    (
        4,
        [50.0000, -1.3802, -84.2814],
        [50.0000, 0.0000, -82.7485],
        1.0000,
    ),
    (
        5,
        [50.0000, -1.1848, -84.8006],
        [50.0000, 0.0000, -82.7485],
        1.0000,
    ),
    (
        6,
        [50.0000, -0.9009, -85.5211],
        [50.0000, 0.0000, -82.7485],
        1.0000,
    ),
    (
        7,
        [50.0000, 0.0000, 0.0000],
        [50.0000, -1.0000, 2.0000],
        2.3669,
    ),
    (
        8,
        [50.0000, -1.0000, 2.0000],
        [50.0000, 0.0000, 0.0000],
        2.3669,
    ),
    (
        9,
        [50.0000, 2.4900, -0.0010],
        [50.0000, -2.4900, 0.0009],
        7.1792,
    ),
    (
        10,
        [50.0000, 2.4900, -0.0010],
        [50.0000, -2.4900, 0.0010],
        7.1792,
    ),
    (
        11,
        [50.0000, 2.4900, -0.0010],
        [50.0000, -2.4900, 0.0011],
        7.2195,
    ),
    (
        12,
        [50.0000, 2.4900, -0.0010],
        [50.0000, -2.4900, 0.0012],
        7.2195,
    ),
    (
        13,
        [50.0000, -0.0010, 2.4900],
        [50.0000, 0.0009, -2.4900],
        4.8045,
    ),
    (
        14,
        [50.0000, -0.0010, 2.4900],
        [50.0000, 0.0010, -2.4900],
        4.8045,
    ),
    (
        15,
        [50.0000, -0.0010, 2.4900],
        [50.0000, 0.0011, -2.4900],
        4.7461,
    ),
    (
        16,
        [50.0000, 2.5000, 0.0000],
        [50.0000, 0.0000, -2.5000],
        4.3065,
    ),
    (
        17,
        [50.0000, 2.5000, 0.0000],
        [73.0000, 25.0000, -18.0000],
        27.1492,
    ),
    (
        18,
        [50.0000, 2.5000, 0.0000],
        [61.0000, -5.0000, 29.0000],
        22.8977,
    ),
    (
        19,
        [50.0000, 2.5000, 0.0000],
        [56.0000, -27.0000, -3.0000],
        31.9030,
    ),
    (
        20,
        [50.0000, 2.5000, 0.0000],
        [58.0000, 24.0000, 15.0000],
        19.4535,
    ),
    (
        21,
        [50.0000, 2.5000, 0.0000],
        [50.0000, 3.1736, 0.5854],
        1.0000,
    ),
    (
        22,
        [50.0000, 2.5000, 0.0000],
        [50.0000, 3.2972, 0.0000],
        1.0000,
    ),
    (
        23,
        [50.0000, 2.5000, 0.0000],
        [50.0000, 1.8634, 0.5757],
        1.0000,
    ),
    (
        24,
        [50.0000, 2.5000, 0.0000],
        [50.0000, 3.2592, 0.3350],
        1.0000,
    ),
    (
        25,
        [60.2574, -34.0099, 36.2677],
        [60.4626, -34.1751, 39.4387],
        1.2644,
    ),
    (
        26,
        [63.0109, -31.0961, -5.8663],
        [62.8187, -29.7946, -4.0864],
        1.2630,
    ),
    (
        27,
        [61.2901, 3.7196, -5.3901],
        [61.4292, 2.2480, -4.9620],
        1.8731,
    ),
    (
        28,
        [35.0831, -44.1164, 3.7933],
        [35.0232, -40.0716, 1.5901],
        1.8645,
    ),
    (
        29,
        [22.7233, 20.0904, -46.6940],
        [23.0331, 14.9730, -42.5619],
        2.0373,
    ),
    (
        30,
        [36.4612, 47.8580, 18.3852],
        [36.2715, 50.5065, 21.2231],
        1.4146,
    ),
    (
        31,
        [90.8027, -2.0831, 1.4410],
        [91.1528, -1.6435, 0.0447],
        1.4441,
    ),
    (
        32,
        [90.9257, -0.5406, -0.9208],
        [88.6381, -0.8985, -0.7239],
        1.5381,
    ),
    (
        33,
        [6.7747, -0.2908, -2.4247],
        [5.8714, -0.0985, -2.2286],
        0.6377,
    ),
    (
        34,
        [2.0776, 0.0795, -1.1350],
        [0.9033, -0.0636, -0.5514],
        0.9082,
    ),
];

#[test]
fn ciede2000_rows() {
    for (pair, lab1, lab2, want) in CIEDE2000_ROWS {
        let got = ciede2000::delta_e_ciede2000(lab1, lab2);
        assert!(
            (got - want).abs() <= want * 1e-2,
            "pair {pair}: {got} against {want}"
        );
    }
}

/// skimage 0.26.0 `rgb2lab` (D65, 2°) of sRGB bytes, to 1e-5.
const LAB_ROWS: [([u8; 3], [f64; 3]); 6] = [
    ([0, 0, 0], [0.0, 0.0, 0.0]),
    ([255, 255, 255], [100.0, -0.002455, 0.004653]),
    ([255, 0, 0], [53.240588, 80.092308, 67.202751]),
    ([0, 128, 255], [54.714539, 18.773464, -70.913764]),
    ([18, 52, 86], [21.04161, 1.052306, -24.099168]),
    ([200, 200, 10], [78.234718, -17.846677, 77.708205]),
];

#[test]
fn rgb2lab_rows() {
    for (rgb, want) in LAB_ROWS {
        let got = ciede2000::rgb2lab(rgb);
        assert!(
            got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-5),
            "{rgb:?}: {got:?} against {want:?}"
        );
    }
}

type Pattern = fn(u32, u32) -> [u8; 3];

/// 32×24 test patterns; skimage 0.26.0 computed the SSIM and mean ΔE00 rows from the same formulas.
fn pattern(f: Pattern) -> Image {
    let rgba = (0..24)
        .flat_map(|y| {
            (0..32).flat_map(move |x| {
                let [r, g, b] = f(x, y);
                [r, g, b, 255]
            })
        })
        .collect();
    Image {
        width: 32,
        height: 24,
        rgba,
    }
}

const A: Pattern = |x, y| {
    [
        ((x * 7 + y * 13) % 256) as u8,
        ((x * 3) % 256) as u8,
        ((y * 11) % 256) as u8,
    ]
};
const B: Pattern = |x, y| {
    [
        (((x * 7 + y * 13) % 256) + (x * y) % 17).min(255) as u8,
        ((x * 3) % 256) as u8,
        ((y * 11 + 5) % 256) as u8,
    ]
};
const C: Pattern = |x, y| {
    [
        (255 - (x * 7 + y * 13) % 256) as u8,
        ((y * 3) % 256) as u8,
        ((x * 11) % 256) as u8,
    ]
};

/// skimage 0.26.0 `structural_similarity(rgb2gray(a), rgb2gray(b), data_range=1.0)`: (name, a, b, SSIM).
const SSIM_ROWS: [(&str, Pattern, Pattern, f64); 3] = [
    ("an image with itself is 1", A, A, 1.0),
    ("a shifted channel and noise", A, B, 0.9881191425546653),
    ("an unrelated image", A, C, -0.27926926770139565),
];

#[test]
fn ssim_rows() {
    for (name, a, b, want) in SSIM_ROWS {
        let (a, b) = (pattern(a), pattern(b));
        let got = ssim::structural_similarity(
            &ssim::rgb2gray(&a.rgba),
            &ssim::rgb2gray(&b.rgba),
            32,
            24,
            1.0,
            None,
        )
        .unwrap()
        .unwrap();
        assert!((got - want).abs() < 1e-9, "{name}: {got} against {want}");
    }
}

#[test]
fn metrics_rows() {
    let (a, b) = (pattern(A), pattern(B));
    let got = metrics(&a, &b, None).unwrap();
    // skimage 0.26.0: deltaE_ciede2000(rgb2lab(a), rgb2lab(b)).mean()
    assert!(
        (got.mean_delta_e - 3.6581322097789646).abs() < 1e-9,
        "mean ΔE00 {}",
        got.mean_delta_e
    );
    assert_eq!(got.pixels, 32 * 24);
    // A whole mask leaves nothing to compare.
    let everything = a.mask(&[Rect {
        x: 0,
        y: 0,
        width: 32,
        height: 24,
    }]);
    let masked = metrics(&a, &b, Some(&everything)).unwrap();
    assert_eq!(
        (masked.pixels, masked.diff_pixels, masked.ssim),
        (0, 0, None)
    );
    // Content bounds: a 4×3 dark block on white.
    let mut block = Image {
        width: 10,
        height: 8,
        rgba: vec![255; 10 * 8 * 4],
    };
    for y in 2..5 {
        for x in 3..7 {
            block.rgba[(y * 10 + x) * 4..(y * 10 + x) * 4 + 3].copy_from_slice(&[20, 20, 20]);
        }
    }
    let content = metrics(&block, &block, None).unwrap().content;
    assert_eq!(
        content,
        [Some(Rect {
            x: 3,
            y: 2,
            width: 4,
            height: 3
        }); 2]
    );
}

/// `at_depth`: (name, bits, a pixel in, the pixel shown). The 565 rows are the emulator's GL surface as read back
/// from its screenshots (Compose's dark surface 141218 reads 101018 drawn by our GL renderer, D0BCFF reads D6BEFF).
#[test]
fn at_depth_rows() {
    let rows: [(&str, [u32; 3], [u8; 4], [u8; 4]); 5] = [
        (
            "8 bits keep the pixel",
            [8, 8, 8],
            [0x14, 0x12, 0x18, 0x80],
            [0x14, 0x12, 0x18, 0x80],
        ),
        (
            "565 dark surface",
            [5, 6, 5],
            [0x14, 0x12, 0x18, 0xff],
            [0x10, 0x10, 0x18, 0xff],
        ),
        (
            "565 primary",
            [5, 6, 5],
            [0xd0, 0xbc, 0xff, 0xff],
            [0xd6, 0xbe, 0xff, 0xff],
        ),
        ("white stays white", [5, 6, 5], [0xff; 4], [0xff; 4]),
        (
            "4 bits",
            [4, 4, 4],
            [0x9f, 0x00, 0x7f, 0xff],
            [0x99, 0x00, 0x77, 0xff],
        ),
    ];
    for (name, bits, pixel, shown) in rows {
        let image = Image {
            width: 1,
            height: 1,
            rgba: pixel.to_vec(),
        };
        assert_eq!(image.at_depth(bits).rgba, shown.to_vec(), "{name}");
    }
}

#[test]
fn crop_and_centre_rows() {
    let image = pattern(A);
    let crop = image
        .crop(Rect {
            x: 30,
            y: 20,
            width: 2,
            height: 4,
        })
        .unwrap();
    assert_eq!(
        &crop.rgba[..4],
        &image.rgba[(20 * 32 + 30) * 4..(20 * 32 + 30) * 4 + 4]
    );
    assert!(
        image
            .crop(Rect {
                x: 31,
                y: 0,
                width: 2,
                height: 1
            })
            .is_err(),
        "a crop past the edge is an error"
    );
    let rows: [(Rect, u32, u32, Rect); 2] = [
        (
            Rect {
                x: 10,
                y: 10,
                width: 40,
                height: 20,
            },
            36,
            20,
            Rect {
                x: 12,
                y: 10,
                width: 36,
                height: 20,
            },
        ),
        (
            Rect {
                x: 0,
                y: 5,
                width: 7,
                height: 9,
            },
            7,
            6,
            Rect {
                x: 0,
                y: 6,
                width: 7,
                height: 6,
            },
        ),
    ];
    for (rect, width, height, want) in rows {
        assert_eq!(
            centred(rect, width, height),
            want,
            "{rect:?} to {width}x{height}"
        );
    }
}

#[test]
fn decode_rows() {
    let image = pattern(A);
    assert_eq!(
        Image::decode(&image.encode_png().unwrap()).unwrap(),
        image,
        "a PNG round-trips"
    );
    let mut raw = [32u32.to_le_bytes(), 24u32.to_le_bytes(), [0; 4], [0; 4]].concat();
    raw.extend_from_slice(&image.rgba);
    assert_eq!(
        Image::decode(&raw).unwrap(),
        image,
        "touch-inject's raw screenshot"
    );
    assert!(
        Image::decode(&raw[..100]).is_err(),
        "a short raw screenshot"
    );
}

fn solid(value: u8) -> Image {
    Image {
        width: 8,
        height: 8,
        rgba: vec![value; 8 * 8 * 4],
    }
}

/// Playwright's stable rule, `state × shot → next`: (name, shots in order (a grey level × 80; None: a failed capture), the waits
/// before each try in ms, how it ends: Some(tries) stable, None gave up).
const STABLE_ROWS: [(&str, &[Option<u8>], &[u64], Option<usize>); 5] = [
    (
        "two equal screenshots in a row: stable",
        &[Some(1), Some(1)],
        &[0, 100],
        Some(2),
    ),
    (
        "a change, then two equal",
        &[Some(1), Some(2), Some(2)],
        &[0, 100, 250],
        Some(3),
    ),
    (
        "a failed capture is retried",
        &[None, Some(3), Some(3)],
        &[0, 100, 250],
        Some(3),
    ),
    (
        "never still: gives up after MAX_TRIES",
        &[Some(1), Some(2), Some(1), Some(2), Some(1)],
        &[0, 100, 250, 500, 1000],
        None,
    ),
    (
        "every capture fails: gives up",
        &[None, None, None, None, None],
        &[0, 100, 250, 500, 1000],
        None,
    ),
];

#[test]
fn stable_rows() {
    let comparator = Comparator {
        threshold: 0.1,
        max_diff_pixels: None,
        max_diff_pixel_ratio: None,
    };
    for (name, shots, waits, want) in STABLE_ROWS {
        let mut capture = Capture::new();
        let mut seen = Vec::new();
        let mut shots = shots.iter();
        while let Some(wait) = capture.wait() {
            seen.push(wait);
            let shot = shots.next().expect("a row has a shot per try");
            capture = capture
                .take(shot.map(|v| solid(v * 80)), &comparator)
                .unwrap();
        }
        let waits: Vec<Duration> = waits.iter().map(|ms| Duration::from_millis(*ms)).collect();
        assert_eq!(seen, waits, "{name}: waits");
        let ended = match capture {
            Capture::Stable { tries, .. } => Some(tries),
            Capture::GaveUp { .. } => None,
            other => panic!("{name}: ended in {other:?}"),
        };
        assert_eq!(ended, want, "{name}");
        assert!(
            want.is_some() || seen.len() == MAX_TRIES,
            "{name}: gave up after {} tries",
            seen.len()
        );
    }
}

/// Playwright `compareImages`' limits: (name, maxDiffPixels, maxDiffPixelRatio, changed pixels of 64, matches).
const COMPARATOR_ROWS: [(&str, Option<usize>, Option<f64>, usize, bool); 5] = [
    ("no limits allow no change", None, None, 1, false),
    ("within maxDiffPixels", Some(2), None, 2, true),
    ("past maxDiffPixels", Some(2), None, 3, false),
    ("within maxDiffPixelRatio", None, Some(0.05), 3, true),
    (
        "the smaller of both limits wins",
        Some(10),
        Some(0.05),
        4,
        false,
    ),
];

#[test]
fn comparator_rows() {
    for (name, max_diff_pixels, max_diff_pixel_ratio, changed, matches) in COMPARATOR_ROWS {
        let comparator = Comparator {
            threshold: 0.1,
            max_diff_pixels,
            max_diff_pixel_ratio,
        };
        let mut actual = solid(255);
        // Changed pixels spaced apart, so none reads as anti-aliasing.
        for i in 0..changed {
            let at = ((i * 2) / 8 * 2 * 8 + (i * 2) % 8) * 4;
            actual.rgba[at..at + 3].copy_from_slice(&[0, 0, 0]);
        }
        let mismatch = comparator.mismatch(&actual, &solid(255)).unwrap();
        assert_eq!(mismatch.is_none(), matches, "{name}: {mismatch:?}");
    }
    let size = Comparator {
        threshold: 0.1,
        max_diff_pixels: None,
        max_diff_pixel_ratio: None,
    }
    .mismatch(&pattern(A), &solid(0))
    .unwrap();
    assert!(
        size.is_some_and(|why| why.starts_with("Expected an image 8px by 8px")),
        "a size change mismatches"
    );
}
