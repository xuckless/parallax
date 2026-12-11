//! Ported from woltapp/blurhash C/encode.c and C/common.h @ 712a47f946b98c30097eb1ada086ea00b18681ec.
//! Copyright (c) 2018 Wolt Enterprises. MIT, see third_party/blurhash/LICENSE.
//!
//! The encoder, near-verbatim: the same names, constants and order. The app decodes with the port of decode.c
//! (examples/demo/src/art/blurhash.rs).

use std::f32::consts::PI;

// common.h

fn linear_to_srgb(value: f32) -> i32 {
    let v = value.clamp(0., 1.);
    if v <= 0.003_130_8 {
        (v * 12.92 * 255. + 0.5) as i32
    } else {
        ((1.055 * v.powf(1. / 2.4) - 0.055) * 255. + 0.5) as i32
    }
}

fn srgb_to_linear(value: u8) -> f32 {
    let v = value as f32 / 255.;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn sign_pow(value: f32, exp: f32) -> f32 {
    value.abs().powf(exp).copysign(value)
}

// encode.c

/// `blurHashForPixels`: the hash of `width` × `height` sRGB pixels (`rgb`, 3 bytes each, `bytes_per_row` a row),
/// `x_components` × `y_components` (1..=9 each) cosine terms. `None` for components out of range.
pub fn blur_hash_for_pixels(
    x_components: usize,
    y_components: usize,
    width: usize,
    height: usize,
    rgb: &[u8],
    bytes_per_row: usize,
) -> Option<String> {
    if !(1..=9).contains(&x_components) || !(1..=9).contains(&y_components) {
        return None;
    }
    let mut factors = vec![[0f32; 3]; x_components * y_components];
    for y in 0..y_components {
        for x in 0..x_components {
            factors[y * x_components + x] =
                multiply_basis_function(x, y, width, height, rgb, bytes_per_row);
        }
    }
    let dc = factors[0];
    let ac = &factors[1..];
    let ac_count = x_components * y_components - 1;
    let mut buffer = String::new();

    let size_flag = (x_components - 1) + (y_components - 1) * 9;
    encode_int(size_flag as i32, 1, &mut buffer);

    let maximum_value;
    if ac_count > 0 {
        let actual_maximum_value = ac.iter().flatten().fold(0f32, |m, v| v.abs().max(m));
        let quantised_maximum_value =
            (actual_maximum_value * 166. - 0.5).floor().clamp(0., 82.) as i32;
        maximum_value = (quantised_maximum_value as f32 + 1.) / 166.;
        encode_int(quantised_maximum_value, 1, &mut buffer);
    } else {
        maximum_value = 1.;
        encode_int(0, 1, &mut buffer);
    }

    encode_int(encode_dc(dc[0], dc[1], dc[2]), 4, &mut buffer);

    for f in ac {
        encode_int(encode_ac(f[0], f[1], f[2], maximum_value), 2, &mut buffer);
    }
    Some(buffer)
}

fn multiply_basis_function(
    x_component: usize,
    y_component: usize,
    width: usize,
    height: usize,
    rgb: &[u8],
    bytes_per_row: usize,
) -> [f32; 3] {
    let (mut r, mut g, mut b) = (0f32, 0f32, 0f32);
    let normalisation = if x_component == 0 && y_component == 0 {
        1.
    } else {
        2.
    };

    for y in 0..height {
        for x in 0..width {
            let basis = (PI * x_component as f32 * x as f32 / width as f32).cos()
                * (PI * y_component as f32 * y as f32 / height as f32).cos();
            r += basis * srgb_to_linear(rgb[3 * x + y * bytes_per_row]);
            g += basis * srgb_to_linear(rgb[3 * x + 1 + y * bytes_per_row]);
            b += basis * srgb_to_linear(rgb[3 * x + 2 + y * bytes_per_row]);
        }
    }

    let scale = normalisation / (width * height) as f32;
    [r * scale, g * scale, b * scale]
}

fn encode_dc(r: f32, g: f32, b: f32) -> i32 {
    let rounded_r = linear_to_srgb(r);
    let rounded_g = linear_to_srgb(g);
    let rounded_b = linear_to_srgb(b);
    (rounded_r << 16) + (rounded_g << 8) + rounded_b
}

fn encode_ac(r: f32, g: f32, b: f32, maximum_value: f32) -> i32 {
    let quant = |v: f32| {
        (sign_pow(v / maximum_value, 0.5) * 9. + 9.5)
            .floor()
            .clamp(0., 18.) as i32
    };
    quant(r) * 19 * 19 + quant(g) * 19 + quant(b)
}

const CHARACTERS: &[u8; 83] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz#$%*+,-.:;=?@[]^_{|}~";

fn encode_int(value: i32, length: u32, destination: &mut String) {
    let mut divisor = 83i32.pow(length - 1);
    for _ in 0..length {
        let digit = (value / divisor) % 83;
        divisor /= 83;
        destination.push(CHARACTERS[digit as usize] as char);
    }
}
