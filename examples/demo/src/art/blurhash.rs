//! Ported from woltapp/blurhash C/decode.c and C/common.h @ 712a47f946b98c30097eb1ada086ea00b18681ec.
//! Copyright (c) 2018 Wolt Enterprises. MIT, see third_party/blurhash/LICENSE.
//!
//! The decoder, near-verbatim: the same names, constants and order. Changed: errors are `None` instead of -1 and a
//! NULL array; the pixels come back as a `Vec` (RGB, 3 channels: the only caller's need). The encoder's port is in
//! examples/demo/tools/src/blurhash.rs.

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

fn srgb_to_linear(value: i32) -> f32 {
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

// decode.c

const CHARS: &[u8; 83] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz#$%*+,-.:;=?@[]^_{|}~";

fn clamp_to_ubyte(src: i32) -> u8 {
    src.clamp(0, 255) as u8
}

fn decode_to_int(string: &[u8], start: usize, end: usize) -> Option<i32> {
    let mut value = 0;
    for ch in string.get(start..end)? {
        let index = CHARS.iter().position(|c| c == ch)? as i32;
        value = value * 83 + index;
    }
    Some(value)
}

fn is_valid_blurhash(blurhash: &[u8]) -> bool {
    if blurhash.len() < 6 {
        return false;
    }
    let Some(size_flag) = decode_to_int(blurhash, 0, 1) else {
        return false;
    };
    let num_y = size_flag / 9 + 1;
    let num_x = size_flag % 9 + 1;
    blurhash.len() == (4 + 2 * num_x * num_y) as usize
}

fn decode_dc(value: i32) -> [f32; 3] {
    [
        srgb_to_linear(value >> 16),        // R-component
        srgb_to_linear((value >> 8) & 255), // G-Component
        srgb_to_linear(value & 255),        // B-Component
    ]
}

fn decode_ac(value: i32, maximum_value: f32) -> [f32; 3] {
    let quant_r = value / (19 * 19);
    let quant_g = (value / 19) % 19;
    let quant_b = value % 19;
    [quant_r, quant_g, quant_b].map(|q| sign_pow((q as f32 - 9.) / 9., 2.0) * maximum_value)
}

/// `decodeToArray`: `width` × `height` sRGB pixels (RGB) of `blurhash`, its contrast multiplied by `punch`.
pub fn decode(blurhash: &str, width: usize, height: usize, punch: i32) -> Option<Vec<u8>> {
    let blurhash = blurhash.as_bytes();
    if !is_valid_blurhash(blurhash) {
        return None;
    }
    let punch = punch.max(1);

    let size_flag = decode_to_int(blurhash, 0, 1)?;
    let num_y = (size_flag / 9 + 1) as usize;
    let num_x = (size_flag % 9 + 1) as usize;

    let quantized_max_value = decode_to_int(blurhash, 1, 2)?;
    let max_value = (quantized_max_value + 1) as f32 / 166.;

    let colors_size = num_x * num_y;
    let mut colors = Vec::with_capacity(colors_size);
    for iter in 0..colors_size {
        if iter == 0 {
            colors.push(decode_dc(decode_to_int(blurhash, 2, 6)?));
        } else {
            let value = decode_to_int(blurhash, 4 + iter * 2, 6 + iter * 2)?;
            colors.push(decode_ac(value, max_value * punch as f32));
        }
    }

    let mut pixel_array = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        for x in 0..width {
            let (mut r, mut g, mut b) = (0., 0., 0.);
            for j in 0..num_y {
                for i in 0..num_x {
                    let basics = (PI * x as f32 * i as f32 / width as f32).cos()
                        * (PI * y as f32 * j as f32 / height as f32).cos();
                    let idx = i + j * num_x;
                    r += colors[idx][0] * basics;
                    g += colors[idx][1] * basics;
                    b += colors[idx][2] * basics;
                }
            }
            pixel_array.push(clamp_to_ubyte(linear_to_srgb(r)));
            pixel_array.push(clamp_to_ubyte(linear_to_srgb(g)));
            pixel_array.push(clamp_to_ubyte(linear_to_srgb(b)));
        }
    }
    Some(pixel_array)
}
