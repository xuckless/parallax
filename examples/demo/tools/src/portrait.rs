//! Avatars: geometric illustrated portraits (never photos of real people), organisations' logos and one cat. A
//! square 0..1; the app clips it round.

use crate::paint::{
    Rgb, Shader, circle, ellipse, fill, glow, grain, hex, mix, over, rbox, scale, segment, triangle,
};

/// Hair styles. To add one: a variant and its arm in `hair`.
#[derive(Clone, Copy, Debug)]
pub enum Hair {
    Short,
    Long,
    Bun,
    Curly,
    Bob,
    Buzz,
    Ponytail,
    Bald,
}

/// What's extra on a face.
#[derive(Clone, Copy, Debug)]
pub enum Extra {
    None,
    Glasses,
    Beard,
    Earrings,
    Headphones,
}

/// An avatar's subject.
#[derive(Clone, Copy, Debug)]
pub enum Avatar {
    Face {
        skin: u32,
        hair: Hair,
        hair_colour: u32,
        shirt: u32,
        ground: u32,
        extra: Extra,
    },
    /// An organisation's logo: (kind, foreground, ground).
    Logo {
        kind: Logo,
        fg: u32,
        ground: u32,
    },
    Cat,
}

#[derive(Clone, Copy, Debug)]
pub enum Logo {
    /// A kettle's silhouette.
    Kettle,
    /// Stacked lines of a newsletter.
    Weekly,
    /// An owl's two eyes.
    Owl,
    /// A pixel grid.
    Pixels,
    /// A croissant-ish crescent.
    Bakery,
    /// A pebble.
    Pebble,
    /// A wave over a sun.
    Tide,
}

pub fn shader(avatar: Avatar) -> Shader {
    Box::new(move |x, y, px| {
        let c = match avatar {
            Avatar::Face {
                skin,
                hair: style,
                hair_colour,
                shirt,
                ground,
                extra,
            } => face(
                x,
                y,
                px,
                hex(skin),
                style,
                hex(hair_colour),
                hex(shirt),
                hex(ground),
                extra,
            ),
            Avatar::Logo { kind, fg, ground } => logo(x, y, px, kind, hex(fg), hex(ground)),
            Avatar::Cat => cat(x, y, px),
        };
        grain(c, x, y, px, 0.02)
    })
}

#[allow(clippy::too_many_arguments)]
fn face(
    x: f32,
    y: f32,
    px: f32,
    skin: Rgb,
    style: Hair,
    hair_c: Rgb,
    shirt: Rgb,
    ground: Rgb,
    extra: Extra,
) -> Rgb {
    let mut c = mix(ground, scale(ground, 0.8), y);
    c = mix(c, [1., 1., 1.], 0.15 * glow((x - 0.3).hypot(y - 0.2), 0.4));
    let (hx, hy, hr) = (0.5, 0.45, 0.2);
    // Hair behind the head.
    let back = match style {
        Hair::Long => rbox(x, y, 0.5, 0.58, 0.25, 0.3, 0.2),
        Hair::Bob => rbox(x, y, 0.5, 0.5, 0.25, 0.2, 0.16),
        Hair::Curly => {
            let mut d = circle(x, y, 0.5, 0.38, 0.27);
            for i in 0..10 {
                let a = i as f32 * 0.628;
                d = d.min(circle(
                    x,
                    y,
                    0.5 + 0.25 * a.cos(),
                    0.4 + 0.22 * a.sin(),
                    0.08,
                ));
            }
            d
        }
        Hair::Ponytail => ellipse(x, y, 0.72, 0.55, 0.07, 0.16, 0.5),
        Hair::Bun => circle(x, y, 0.5, 0.2, 0.1),
        Hair::Short | Hair::Buzz | Hair::Bald => 1.,
    };
    c = over(c, hair_c, fill(back, px));
    // Shoulders and neck.
    let shoulders = rbox(x, y, 0.5, 1.02, 0.36, 0.25, 0.2);
    c = over(c, shirt, fill(shoulders, px));
    c = over(
        c,
        scale(shirt, 0.7),
        fill(ellipse(x, y, 0.5, 0.78, 0.09, 0.04, 0.), px),
    );
    let neck = rbox(x, y, 0.5, 0.66, 0.06, 0.1, 0.03);
    c = over(c, scale(skin, 0.82), fill(neck, px));
    // Head, ears.
    let ears = circle(x, y, hx - hr, hy + 0.02, 0.04).min(circle(x, y, hx + hr, hy + 0.02, 0.04));
    c = over(c, scale(skin, 0.92), fill(ears, px));
    let head = ellipse(x, y, hx, hy, hr * 0.92, hr * 1.08, 0.);
    c = over(c, skin, fill(head, px));
    c = over(
        c,
        scale(skin, 0.9),
        fill(head, px) * 0.6 * glow((x - 0.62).hypot(y - 0.52), 0.1),
    );
    if let Extra::Beard = extra {
        let beard = ellipse(x, y, hx, hy + 0.1, hr * 0.85, hr * 0.62, 0.).max(-(y - hy - 0.03));
        c = over(c, hair_c, fill(beard, px));
    }
    // Hair on top.
    let top = match style {
        Hair::Short => ellipse(x, y, hx, hy - 0.11, hr * 1.0, hr * 0.62, 0.).max(y - hy + 0.06),
        Hair::Buzz => ellipse(x, y, hx, hy - 0.08, hr * 0.95, hr * 0.8, 0.).max(y - hy + 0.08),
        Hair::Long | Hair::Bob | Hair::Ponytail | Hair::Bun => {
            ellipse(x, y, hx, hy - 0.1, hr * 1.02, hr * 0.7, 0.).max(y - hy + 0.04)
        }
        Hair::Curly => ellipse(x, y, hx, hy - 0.12, hr * 1.1, hr * 0.7, 0.).max(y - hy + 0.05),
        Hair::Bald => 1.,
    };
    c = over(c, hair_c, fill(top, px));
    // Eyes, brows, mouth, cheeks.
    for side in [-1f32, 1.] {
        let ex = hx + side * 0.075;
        c = over(
            c,
            hex(0x1B1B1F),
            fill(ellipse(x, y, ex, hy + 0.01, 0.016, 0.02, 0.), px),
        );
        c = over(
            c,
            [1., 1., 1.],
            fill(circle(x, y, ex + 0.005, hy + 0.003, 0.005), px),
        );
        c = over(
            c,
            scale(hair_c, 0.8),
            fill(
                segment(
                    x,
                    y,
                    ex - 0.025,
                    hy - 0.045 - side * 0.0,
                    ex + 0.025,
                    hy - 0.05,
                ) - 0.006,
                px,
            ),
        );
        c = over(
            c,
            hex(0xF28B82),
            fill(circle(x, y, ex + side * 0.02, hy + 0.06, 0.025), px) * 0.25,
        );
    }
    let mouth = (circle(x, y, hx, hy + 0.04, 0.07).abs() - 0.008).max(-(y - hy - 0.09));
    c = over(c, hex(0x8A3B3B), fill(mouth, px));
    match extra {
        Extra::Glasses => {
            let frame = circle(x, y, hx - 0.075, hy + 0.01, 0.045)
                .abs()
                .min(circle(x, y, hx + 0.075, hy + 0.01, 0.045).abs())
                - 0.006;
            c = over(
                c,
                hex(0x18181C),
                fill(
                    frame.min(segment(x, y, hx - 0.03, hy, hx + 0.03, hy) - 0.005),
                    px,
                ),
            );
        }
        Extra::Earrings => {
            c = over(
                c,
                hex(0xF2C14E),
                fill(
                    circle(x, y, hx - hr, hy + 0.08, 0.014).min(circle(
                        x,
                        y,
                        hx + hr,
                        hy + 0.08,
                        0.014,
                    )),
                    px,
                ),
            );
        }
        Extra::Headphones => {
            let band =
                (ellipse(x, y, hx, hy - 0.02, hr * 1.15, hr * 1.2, 0.).abs() - 0.014).max(y - hy);
            let cups = rbox(x, y, hx - hr - 0.01, hy + 0.02, 0.03, 0.06, 0.03).min(rbox(
                x,
                y,
                hx + hr + 0.01,
                hy + 0.02,
                0.03,
                0.06,
                0.03,
            ));
            c = over(c, hex(0x26262B), fill(band.min(cups), px));
        }
        Extra::None | Extra::Beard => {}
    }
    c
}

fn logo(x: f32, y: f32, px: f32, kind: Logo, fg: Rgb, ground: Rgb) -> Rgb {
    let mut c = mix(ground, scale(ground, 0.85), y);
    let d = match kind {
        Logo::Kettle => {
            let body = ellipse(x, y, 0.5, 0.58, 0.22, 0.18, 0.).max(y - 0.7);
            let base = rbox(x, y, 0.5, 0.71, 0.24, 0.025, 0.02);
            let lid = rbox(x, y, 0.5, 0.39, 0.06, 0.03, 0.02);
            let spout = segment(x, y, 0.68, 0.58, 0.8, 0.44) - 0.03;
            let handle = rbox(x, y, 0.5, 0.42, 0.17, 0.12, 0.1).abs() - 0.02;
            body.min(base).min(lid).min(spout).min(handle.max(y - 0.45))
        }
        Logo::Weekly => {
            let mut d = rbox(x, y, 0.5, 0.3, 0.25, 0.05, 0.02);
            for i in 0..3 {
                d = d.min(rbox(
                    x,
                    y,
                    0.45 - 0.03 * i as f32,
                    0.48 + 0.11 * i as f32,
                    0.2 - 0.03 * i as f32,
                    0.025,
                    0.02,
                ));
            }
            d
        }
        Logo::Owl => {
            let eyes = (circle(x, y, 0.37, 0.48, 0.12).abs() - 0.03)
                .min(circle(x, y, 0.63, 0.48, 0.12).abs() - 0.03);
            let pupils = circle(x, y, 0.37, 0.48, 0.04).min(circle(x, y, 0.63, 0.48, 0.04));
            let beak = triangle(x, y, [(0.46, 0.6), (0.54, 0.6), (0.5, 0.7)]);
            eyes.min(pupils).min(beak)
        }
        Logo::Pixels => {
            // A 4 × 4 pixel glyph, row by row (bit 3 is the left column).
            const GLYPH: [u8; 4] = [0b1011, 0b0110, 0b1101, 0b1011];
            let (gx, gy) = (((x - 0.2) / 0.15).floor(), ((y - 0.2) / 0.15).floor());
            let inside = (0. ..4.).contains(&gx) && (0. ..4.).contains(&gy);
            let on = inside && GLYPH[gy as usize] >> (3 - gx as usize) & 1 == 1;
            let cell = rbox(
                x,
                y,
                0.2 + 0.15 * gx + 0.075,
                0.2 + 0.15 * gy + 0.075,
                0.062,
                0.062,
                0.012,
            );
            if on { cell } else { 1. }
        }
        Logo::Bakery => {
            let outer = circle(x, y, 0.5, 0.52, 0.26);
            let inner = circle(x, y, 0.5, 0.36, 0.2);
            outer.max(-inner)
        }
        // A cairn: three stones, smallest on top.
        Logo::Pebble => ellipse(x, y, 0.5, 0.7, 0.25, 0.1, 0.)
            .min(ellipse(x, y, 0.49, 0.5, 0.18, 0.08, -0.12))
            .min(ellipse(x, y, 0.51, 0.34, 0.11, 0.06, 0.1)),
        Logo::Tide => {
            let sun = circle(x, y, 0.5, 0.48, 0.16).max(y - 0.5);
            let wave = (y - (0.6 + 0.04 * (x * 22.).sin())).abs() - 0.025;
            let wave2 = (y - (0.7 + 0.04 * (x * 22. + 1.5).sin())).abs() - 0.025;
            sun.min(wave.max((x - 0.5).abs() - 0.3))
                .min(wave2.max((x - 0.5).abs() - 0.3))
        }
    };
    c = over(c, fg, fill(d, px));
    c
}

fn cat(x: f32, y: f32, px: f32) -> Rgb {
    let mut c = mix(hex(0xFFD56B), hex(0xFF9A3C), y);
    let fur = hex(0x2B2B30);
    let ears = triangle(x, y, [(0.22, 0.5), (0.27, 0.16), (0.45, 0.34)]).min(triangle(
        x,
        y,
        [(0.78, 0.5), (0.55, 0.34), (0.73, 0.16)],
    ));
    let head = ellipse(x, y, 0.5, 0.56, 0.3, 0.26, 0.);
    c = over(
        c,
        fur,
        fill(
            head.min(ears).min(rbox(x, y, 0.5, 0.98, 0.32, 0.18, 0.15)),
            px,
        ),
    );
    for side in [-1f32, 1.] {
        let ex = 0.5 + side * 0.12;
        c = over(
            c,
            hex(0x9BD34A),
            fill(ellipse(x, y, ex, 0.53, 0.06, 0.05, 0.), px),
        );
        c = over(
            c,
            hex(0x0A0A0A),
            fill(ellipse(x, y, ex, 0.53, 0.015, 0.045, 0.), px),
        );
    }
    c = over(
        c,
        hex(0xE07A8A),
        fill(
            triangle(x, y, [(0.47, 0.62), (0.53, 0.62), (0.5, 0.66)]),
            px,
        ),
    );
    c
}
