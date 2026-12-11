//! The pictures' shaders: every scene is a function of a point (x across 0..aspect, y down 0..1) returning linear
//! light (1.0 = SDR white; HDR scenes go past it). Built once per picture from its seed (`scene`), then sampled
//! per pixel with supersampling by main.rs.
//!
//! To add a scene: a `Scene` variant, its arm in `scene`, a row naming it in main.rs's tables.

pub type Rgb = [f32; 3];

/// A shader: (x, y, the size of one pixel) to light.
pub type Shader = Box<dyn Fn(f32, f32, f32) -> Rgb + Sync>;

/// xorshift64*, as the app's `Rng` (src/data.rs).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * ((self.next() >> 40) as f32 / (1u64 << 24) as f32)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

// --- colour and shape helpers ---

/// `#rrggbb` as linear light.
pub fn hex(c: u32) -> Rgb {
    let f = |v: u32| {
        let s = (v & 0xff) as f32 / 255.;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    [f(c >> 16), f(c >> 8), f(c)]
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

pub fn add(a: Rgb, b: Rgb) -> Rgb {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn scale(a: Rgb, k: f32) -> Rgb {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Coverage of a signed distance (negative inside), anti-aliased over a pixel.
pub fn fill(d: f32, px: f32) -> f32 {
    (0.5 - d / px).clamp(0., 1.)
}

/// A Gaussian falloff of distance `d` with width `w`.
pub fn glow(d: f32, w: f32) -> f32 {
    (-(d * d) / (w * w)).exp()
}

pub fn circle(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> f32 {
    (x - cx).hypot(y - cy) - r
}

/// A rounded box centred at (cx, cy) with half size (hw, hh) and corner radius `r`.
pub fn rbox(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let (qx, qy) = ((x - cx).abs() - hw + r, (y - cy).abs() - hh + r);
    qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - r
}

/// Distance to the segment a–b.
pub fn segment(x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (px, py, dx, dy) = (x - ax, y - ay, bx - ax, by - ay);
    let h = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
    (px - dx * h).hypot(py - dy * h)
}

/// An ellipse's approximate signed distance.
pub fn ellipse(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32, angle: f32) -> f32 {
    let (s, c) = angle.sin_cos();
    let (dx, dy) = (x - cx, y - cy);
    let (u, v) = (dx * c + dy * s, -dx * s + dy * c);
    let k = (u / rx).hypot(v / ry);
    (k - 1.) * rx.min(ry)
}

/// A triangle's signed distance (Inigo Quilez's sdTriangle).
pub fn triangle(x: f32, y: f32, p: [(f32, f32); 3]) -> f32 {
    let e = [
        (p[1].0 - p[0].0, p[1].1 - p[0].1),
        (p[2].0 - p[1].0, p[2].1 - p[1].1),
        (p[0].0 - p[2].0, p[0].1 - p[2].1),
    ];
    let v = [
        (x - p[0].0, y - p[0].1),
        (x - p[1].0, y - p[1].1),
        (x - p[2].0, y - p[2].1),
    ];
    let s = (e[0].0 * e[2].1 - e[0].1 * e[2].0).signum();
    let mut d = f32::MAX;
    let mut sign = f32::MAX;
    for i in 0..3 {
        let (ex, ey) = e[i];
        let (vx, vy) = v[i];
        let h = ((vx * ex + vy * ey) / (ex * ex + ey * ey)).clamp(0., 1.);
        let (qx, qy) = (vx - ex * h, vy - ey * h);
        d = d.min(qx * qx + qy * qy);
        sign = sign.min(s * (vx * ey - vy * ex));
    }
    -d.sqrt() * sign.signum()
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    (h ^ (h >> 16)) as f32 / u32::MAX as f32
}

/// Smooth value noise, 0..1.
pub fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (ux, uy) = (fx * fx * (3. - 2. * fx), fy * fy * (3. - 2. * fy));
    let a = hash(ix, iy, seed);
    let b = hash(ix + 1, iy, seed);
    let c = hash(ix, iy + 1, seed);
    let d = hash(ix + 1, iy + 1, seed);
    a + (b - a) * ux + (c - a) * uy + (a - b - c + d) * ux * uy
}

/// Fractal noise, 0..1.
pub fn fbm(x: f32, y: f32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut f, mut norm) = (0., 0.5, 1., 0.);
    for o in 0..octaves {
        sum += amp * noise(x * f, y * f, seed + o);
        norm += amp;
        amp *= 0.5;
        f *= 2.03;
    }
    sum / norm
}

/// Fine film grain, ±`k`: keeps gradients from banding once encoded.
pub fn grain(c: Rgb, x: f32, y: f32, px: f32, k: f32) -> Rgb {
    let n = hash((x / px) as i32, (y / px) as i32, 7) - 0.5;
    c.map(|v| (v + n * k * (v.sqrt() + 0.02)).max(0.))
}

/// Paint `colour` over `base` with coverage `a`.
pub fn over(base: Rgb, colour: Rgb, a: f32) -> Rgb {
    mix(base, colour, a.clamp(0., 1.))
}

// --- scenes ---

/// What a picture shows. Variants carry their look.
#[derive(Clone, Copy, Debug)]
pub enum Scene {
    /// Sky, sun and ridges; water below when `water`; harbour cranes when `cranes`; pines when `pines`.
    Landscape {
        sky: [u32; 4],
        water: bool,
        cranes: bool,
        pines: bool,
        sun: f32,
        horizon: f32,
    },
    /// A night street of towers, lit windows, neon signs and wet reflections; `hdr` lights past white.
    NeonCity { hdr: bool },
    /// Soft colour fields (a mesh gradient) with grain.
    Mesh { palette: [u32; 5] },
    /// Rings, a planet and stars.
    Orbits { palette: [u32; 5] },
    /// The Parallax mark lit on a dark floor; `bright` is the near bar's light (past 1 is HDR).
    Mark { bright: f32, tint: u32 },
    /// Flat circles, half discs and bars on paper.
    Bauhaus { palette: [u32; 5] },
    /// A cup of coffee from above with latte art, on wood.
    Coffee,
    /// Roasted beans scattered, or a bag of them.
    Beans { bag: bool },
    /// A geometric cat: on a keyboard, in a window at night, or by a desk monitor.
    Cat { place: CatPlace },
    /// Monstera leaves and pots; `shelf` for a shelf of small pots.
    Plants { shelf: bool },
    /// App screens: phones, skeleton rows, padding overlays or a wall of green checks.
    Ui { kind: UiKind },
    /// A bar chart that is a mountain range.
    Chart,
    /// A sea of soft orbs in one light.
    Orbs { palette: [u32; 5] },
    /// Pencil wireframes on paper, pens beside them.
    Sketch,
    /// Confetti over a big cup: a celebration.
    Confetti,
    /// Rain on glass over soft colour.
    Rain { palette: [u32; 5] },
    /// The HDR sun over water (light to 8× white).
    HdrSunset,
    /// HDR neon tubes on a dark wall.
    HdrNeon,
}

#[derive(Clone, Copy, Debug)]
pub enum CatPlace {
    Keyboard,
    Window,
    Desk,
}

#[derive(Clone, Copy, Debug)]
pub enum UiKind {
    Phones,
    Skeleton,
    Padding,
    Checks,
}

/// The shader for `scene` from `seed`, `aspect` wide.
pub fn scene(scene: Scene, seed: u64, aspect: f32) -> Shader {
    let mut rng = Rng::new(seed);
    let w = aspect;
    match scene {
        Scene::Landscape {
            sky,
            water,
            cranes,
            pines,
            sun,
            horizon,
        } => landscape(&mut rng, w, sky, water, cranes, pines, sun, horizon),
        Scene::NeonCity { hdr } => neon_city(&mut rng, w, hdr),
        Scene::Mesh { palette } => mesh(&mut rng, w, palette),
        Scene::Orbits { palette } => orbits(&mut rng, w, palette),
        Scene::Mark { bright, tint } => mark(w, bright, tint),
        Scene::Bauhaus { palette } => bauhaus(&mut rng, w, palette),
        Scene::Coffee => coffee(&mut rng, w),
        Scene::Beans { bag } => beans(&mut rng, w, bag),
        Scene::Cat { place } => cat(&mut rng, w, place),
        Scene::Plants { shelf } => plants(&mut rng, w, shelf),
        Scene::Ui { kind } => ui(&mut rng, w, kind),
        Scene::Chart => chart(&mut rng, w),
        Scene::Orbs { palette } => orbs(&mut rng, w, palette),
        Scene::Sketch => sketch(&mut rng, w),
        Scene::Confetti => confetti(&mut rng, w),
        Scene::Rain { palette } => rain(&mut rng, w, palette),
        Scene::HdrSunset => hdr_sunset(&mut rng, w),
        Scene::HdrNeon => hdr_neon(&mut rng, w),
    }
}

#[allow(clippy::too_many_arguments)]
fn landscape(
    rng: &mut Rng,
    w: f32,
    sky: [u32; 4],
    water: bool,
    cranes: bool,
    pines: bool,
    sun_height: f32,
    horizon: f32,
) -> Shader {
    let sky = sky.map(hex);
    let (sx, sy) = (w * rng.range(0.3, 0.7), horizon - sun_height);
    let seed = rng.below(1000) as u32;
    let layers = 4;
    let crane_x: Vec<f32> = (0..3)
        .map(|i| w * (0.12 + 0.3 * i as f32 + rng.range(-0.05, 0.05)))
        .collect();
    Box::new(move |x, y, px| {
        let ground_y = if water { horizon } else { 1.1 };
        let shade = |x: f32, y: f32| -> Rgb {
            // Sky: four stops top to horizon, the sun's halo over it.
            let t = (y / horizon).clamp(0., 1.);
            let mut c = if t < 0.5 {
                mix(sky[0], sky[1], smooth(0., 0.5, t))
            } else {
                mix(sky[1], sky[2], smooth(0.5, 1., t))
            };
            let d = (x - sx).hypot((y - sy) * 1.1);
            c = add(c, scale(sky[3], 0.9 * glow(d, 0.28) + 0.5 * glow(d, 0.08)));
            c = over(c, mix(sky[3], [1., 0.97, 0.9], 0.6), fill(d - 0.045, px));
            // Thin clouds lit from below.
            let cloud = smooth(0.55, 0.75, fbm(x * 3. + 1.3, y * 9., 4, seed + 9))
                * smooth(0.05, 0.3, y)
                * (1. - t);
            c = over(c, mix(sky[2], sky[3], 0.5), cloud * 0.55);
            // Ridges: far ones hazed toward the sky.
            for l in 0..layers {
                let k = l as f32 / (layers - 1) as f32;
                let base = horizon - 0.2 + 0.07 * l as f32 + if water { -0.02 } else { 0.08 };
                let ridge = base
                    - 0.22
                        * (1. - 0.5 * k)
                        * fbm(
                            x * (1.4 + l as f32 * 0.9) + l as f32 * 7.,
                            0.5,
                            5,
                            seed + l as u32,
                        );
                if y > ridge && y < ground_y {
                    let rock = mix(mix(sky[1], sky[0], 0.6), [0.004, 0.004, 0.008], k);
                    let haze = (1. - k) * 0.55;
                    c = mix(rock, mix(sky[2], sky[1], 0.5), haze);
                    c = add(c, scale(sky[3], 0.25 * glow(y - ridge, 0.01) * (1. - k)));
                }
            }
            if pines {
                for i in 0..14 {
                    let tx = w * (i as f32 + 0.5) / 14. + 0.03 * (i as f32 * 2.3).sin();
                    let th = 0.12 + 0.06 * (i as f32 * 1.7).cos().abs();
                    let top = horizon - th;
                    let half = (y - top).max(0.) * 0.28;
                    if y > top && y < horizon && (x - tx).abs() < half {
                        c = [0.006, 0.012, 0.01];
                    }
                }
            }
            if cranes {
                for (i, cx) in crane_x.iter().enumerate() {
                    let top = horizon - 0.32 + 0.05 * i as f32;
                    let mut d = segment(x, y, *cx, horizon, *cx, top) - 0.006;
                    d = d.min(segment(x, y, cx - 0.06, top + 0.02, cx + 0.22, top + 0.02) - 0.004);
                    d = d.min(segment(x, y, *cx, top - 0.04, cx + 0.2, top + 0.02) - 0.0015);
                    d = d.min(segment(x, y, *cx, top - 0.04, cx - 0.06, top + 0.02) - 0.0015);
                    d = d.min(segment(x, y, cx + 0.14, top + 0.02, cx + 0.14, top + 0.12) - 0.001);
                    c = over(c, [0.01, 0.008, 0.012], fill(d, px));
                }
            }
            c
        };
        if water && y > horizon {
            // Mirror with ripples, darker and bluer with depth, and the sun's streak.
            let depth = (y - horizon) / (1. - horizon);
            let ripple = 0.004 * (1. + 4. * depth) * (fbm(x * 20., y * 140., 3, seed + 3) - 0.5);
            let mut c = scale(
                shade(x + ripple * 3., 2. * horizon - y + ripple),
                0.62 - 0.25 * depth,
            );
            let streak = glow((x - sx) / (0.05 + 0.3 * depth), 1.)
                * smooth(0.45, 0.75, fbm(x * 30., y * 260., 2, seed));
            c = add(c, scale(sky[3], 0.8 * streak * (1. - depth * 0.6)));
            return grain(c, x, y, px, 0.03);
        }
        grain(shade(x, y), x, y, px, 0.03)
    })
}

fn neon_city(rng: &mut Rng, w: f32, hdr: bool) -> Shader {
    let seed = rng.below(1000) as u32;
    let boost = if hdr { 3.5 } else { 1. };
    let signs: Vec<(f32, f32, f32, f32, Rgb)> = (0..5)
        .map(|i| {
            let colour = [
                hex(0xFF2E88),
                hex(0x2EE6FF),
                hex(0xFF4A1C),
                hex(0xB26BFF),
                hex(0x39FF9C),
            ][i % 5];
            (
                w * rng.range(0.08, 0.92),
                rng.range(0.25, 0.55),
                rng.range(0.03, 0.09),
                rng.range(0.012, 0.03),
                colour,
            )
        })
        .collect();
    let street = 0.78;
    Box::new(move |x, y, px| {
        let scene = |x: f32, y: f32| -> Rgb {
            let mut c = mix(hex(0x0B0820), hex(0x2A1240), smooth(0., street, y));
            c = add(c, scale(hex(0xFF2E88), 0.12 * glow(y - street, 0.25)));
            // Three rows of towers, nearer ones taller and darker.
            for row in 0..3 {
                let cols = 7 + row * 3;
                let cw = w / cols as f32;
                let i = (x / cw).floor();
                let r = hash(i as i32, row, seed);
                let top = 0.12 + 0.45 * r + 0.12 * (2 - row) as f32;
                if y > top && y < street {
                    let inset = cw * 0.08;
                    let lx = x - i * cw;
                    if lx > inset && lx < cw - inset {
                        c = mix(hex(0x120E24), hex(0x05040A), row as f32 / 2.);
                        // Windows: a grid, some lit warm or cold.
                        let (wx, wy) = (lx / (cw * 0.16), (y - top) / 0.026);
                        let (gx, gy) = (wx.floor() as i32, wy.floor() as i32);
                        let on = hash(gx + i as i32 * 31, gy, seed + row as u32) > 0.62;
                        let inside = wx.fract() > 0.3
                            && wy.fract() > 0.35
                            && lx > inset * 2.
                            && lx < cw - inset * 2.;
                        if on && inside {
                            let warm = hash(gx, gy + 7, seed) > 0.4;
                            let lit = if warm { hex(0xFFC07A) } else { hex(0x9AD8FF) };
                            c = scale(lit, 0.55 + 0.3 * (1. - row as f32 / 2.));
                        }
                    }
                }
            }
            for (sx, sy, hw, hh, colour) in &signs {
                let d = rbox(x, y, *sx, *sy, *hw, *hh, hh * 0.9).abs() - 0.0025;
                c = add(
                    c,
                    scale(*colour, boost * (fill(d, px) * 1.2 + 0.35 * glow(d, 0.02))),
                );
            }
            c
        };
        if y > street {
            // Wet street: a blurred, rippled mirror.
            let depth = (y - street) / (1. - street);
            let wobble = 0.01 * (fbm(x * 8., y * 60., 3, seed) - 0.5);
            let mut c = scale(
                scene(x + wobble, 2. * street - y + wobble * 2.),
                0.45 * (1. - depth * 0.5),
            );
            c = add(c, scale(hex(0x1A1030), 0.4));
            let stripe = fill((x - w * 0.5).abs() - 0.004 * (1. + 8. * depth), px)
                * (((y - street) * 40. / (0.2 + depth)).sin() > 0.) as i32 as f32;
            c = add(c, scale([0.6, 0.6, 0.55], 0.4 * stripe));
            return grain(c, x, y, px, 0.05);
        }
        grain(scene(x, y), x, y, px, 0.04)
    })
}

fn mesh(rng: &mut Rng, w: f32, p: [u32; 5]) -> Shader {
    let p = p.map(hex);
    let blobs: Vec<(f32, f32, f32, Rgb)> = (0..6)
        .map(|i| {
            (
                w * rng.range(-0.1, 1.1),
                rng.range(-0.1, 1.1),
                rng.range(0.25, 0.55),
                p[1 + (i % 4)],
            )
        })
        .collect();
    let seed = rng.below(1000) as u32;
    Box::new(move |x, y, px| {
        let warp = 0.08 * (fbm(x * 2., y * 2., 3, seed) - 0.5);
        let (x2, y2) = (x + warp, y - warp);
        let (mut sum, mut weight) = ([0.; 3], 0.);
        for (bx, by, r, c) in &blobs {
            let k = glow((x2 - bx).hypot(y2 - by), *r);
            sum = add(sum, scale(*c, k));
            weight += k;
        }
        let c = mix(
            p[0],
            scale(sum, 1. / weight.max(1e-4)),
            (weight * 1.4).min(1.),
        );
        grain(c, x, y, px, 0.12)
    })
}

fn orbits(rng: &mut Rng, w: f32, p: [u32; 5]) -> Shader {
    let p = p.map(hex);
    let (cx, cy) = (w * rng.range(0.35, 0.65), rng.range(0.4, 0.6));
    let tilt = rng.range(-0.4, 0.4);
    let moons: Vec<(f32, f32)> = (1..5)
        .map(|i| (0.13 * i as f32 + 0.05, rng.range(0., std::f32::consts::TAU)))
        .collect();
    let seed = rng.below(1000) as u32;
    Box::new(move |x, y, px| {
        let mut c = mix(p[1], p[0], smooth(0., 0.9, (x - cx).hypot(y - cy)));
        let star = hash((x / px / 2.) as i32, (y / px / 2.) as i32, seed);
        if star > 0.996 {
            c = add(c, scale([1., 1., 1.], (star - 0.996) * 200.));
        }
        let (s, co) = tilt.sin_cos();
        let (dx, dy) = (x - cx, y - cy);
        let (u, v) = (dx * co + dy * s, -dx * s + dy * co);
        for (r, a) in &moons {
            let ring = ((u / (r * 1.7)).hypot(v / (r * 0.55)) - 1.).abs() * r;
            c = add(
                c,
                scale(
                    p[4],
                    0.35 * fill(ring - 0.0012, px) + 0.05 * glow(ring, 0.01),
                ),
            );
            let (mx, my) = (r * 1.7 * a.cos(), r * 0.55 * a.sin());
            let dm = (u - mx).hypot(v - my) - 0.012 - 0.008 * r;
            c = over(c, p[2 + (*r * 20.) as usize % 3], fill(dm, px));
        }
        // The planet: lit from the top left, an atmosphere rim.
        let d = (x - cx).hypot(y - cy);
        let pr = 0.11;
        if d < pr + px {
            let nz = (1. - (d / pr).powi(2)).max(0.).sqrt();
            let light = ((-(x - cx) / pr) * 0.5 + (-(y - cy) / pr) * 0.5 + nz * 0.7).max(0.);
            let bands = 0.5 + 0.5 * ((y - cy) / pr * 9. + fbm(x * 20., y * 5., 2, seed) * 2.).sin();
            let surface = mix(p[2], p[3], bands);
            c = over(c, scale(surface, 0.15 + 0.95 * light), fill(d - pr, px));
        }
        c = add(c, scale(p[3], 0.25 * glow(d - pr, 0.03)));
        grain(c, x, y, px, 0.05)
    })
}

/// The mark's bars in its 120 box (guide/brand.md): bottom y, top y, bottom-left x, and lightness.
const MARK_BARS: [(f32, f32, f32, f32); 3] = [
    (112., 32., 8., 1.0),
    (100., 20., 40., 0.54),
    (88., 8., 72., 0.24),
];

/// Signed distance to the mark's bar `b` in mark units.
fn mark_bar(mx: f32, my: f32, b: (f32, f32, f32, f32)) -> f32 {
    let (bottom, top, left, _) = b;
    // The bar shears 16 right over its 80 height.
    let t = (bottom - my) / (bottom - top);
    let x0 = left + 16. * t;
    let dx = (x0 - mx).max(mx - x0 - 22.);
    let dy = (top - my).max(my - bottom);
    // Shear shrinks x distances by its slope.
    let dx = dx * 80. / (80f32.hypot(16.));
    dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.)
}

fn mark(w: f32, bright: f32, tint: u32) -> Shader {
    let tint = hex(tint);
    Box::new(move |x, y, px| {
        let unit = 0.55 / 120.;
        let floor = 0.78;
        let mark_at = |x: f32, y: f32| -> Rgb {
            let (mx, my) = ((x - w / 2.) / unit + 60., (y - 0.5) / unit + 60. - 10.);
            let mut c: Rgb = mix(
                hex(0x0A0A0C),
                hex(0x16161A),
                smooth(0.9, 0.2, (x - w / 2.).hypot(y - 0.45)),
            );
            for b in MARK_BARS {
                let d = mark_bar(mx, my, b) * unit;
                let light = b.3 * bright;
                c = add(
                    c,
                    scale(
                        tint,
                        light * 0.35 * glow(d, 0.05) + light * 0.25 * glow(d, 0.015),
                    ),
                );
                c = over(c, scale([1., 1., 1.], light.max(b.3)), fill(d, px));
            }
            c
        };
        if y > floor {
            let depth = (y - floor) / (1. - floor);
            let c = scale(
                mark_at(x, 2. * floor - y + 0.004 * (y * 400.).sin()),
                0.25 * (1. - depth),
            );
            return grain(add(c, scale(hex(0x0A0A0C), 1.)), x, y, px, 0.04);
        }
        grain(mark_at(x, y), x, y, px, 0.03)
    })
}

fn bauhaus(rng: &mut Rng, w: f32, p: [u32; 5]) -> Shader {
    let p = p.map(hex);
    let shapes: Vec<(u8, f32, f32, f32, f32, Rgb)> = (0..7)
        .map(|i| {
            (
                (i % 3) as u8,
                w * rng.range(0.1, 0.9),
                rng.range(0.1, 0.9),
                rng.range(0.12, 0.3),
                rng.range(0., std::f32::consts::PI),
                p[1 + rng.below(3)],
            )
        })
        .collect();
    let paper = mix(p[4], [0.85, 0.82, 0.76], 0.6);
    Box::new(move |x, y, px| {
        let mut c = paper;
        for (kind, sx, sy, r, a, colour) in &shapes {
            let d = match kind {
                0 => circle(x, y, *sx, *sy, *r),
                1 => {
                    // A half disc: the circle cut by a line through its centre at angle `a`.
                    let (s, co) = a.sin_cos();
                    circle(x, y, *sx, *sy, *r).max((x - sx) * co + (y - sy) * s)
                }
                _ => {
                    let (s, co) = a.sin_cos();
                    let (dx, dy) = (x - sx, y - sy);
                    rbox(
                        dx * co + dy * s,
                        -dx * s + dy * co,
                        0.,
                        0.,
                        *r * 1.1,
                        r * 0.22,
                        0.,
                    )
                }
            };
            c = over(c, *colour, fill(d, px) * 0.94);
        }
        let paper_tex = 0.04 * (fbm(x * 60., y * 60., 2, 3) - 0.5);
        grain(c.map(|v| v + paper_tex * v), x, y, px, 0.08)
    })
}

fn wood(x: f32, y: f32, seed: u32) -> Rgb {
    let grain_line = (y * 34. + 3. * fbm(x * 2., y * 6., 4, seed)).sin() * 0.5 + 0.5;
    mix(
        hex(0x5A3420),
        hex(0x8A5A38),
        grain_line * 0.7 + 0.3 * fbm(x * 40., y * 3., 2, seed + 1),
    )
}

fn coffee(rng: &mut Rng, w: f32) -> Shader {
    let (cx, cy) = (w * 0.5 + rng.range(-0.05, 0.05), 0.5);
    let seed = rng.below(1000) as u32;
    let beans: Vec<(f32, f32, f32)> = (0..9)
        .map(|_| {
            (
                w * rng.range(0., 1.),
                rng.range(0., 1.),
                rng.range(0., std::f32::consts::PI),
            )
        })
        .collect();
    Box::new(move |x, y, px| {
        let mut c = wood(x, y, seed);
        // Shadow, saucer, cup, handle.
        c = scale(
            c,
            1. - 0.6 * glow(circle(x, y, cx + 0.03, cy + 0.04, 0.33).max(0.), 0.06),
        );
        for (bx, by, a) in &beans {
            let d = ellipse(x, y, *bx, *by, 0.035, 0.024, *a);
            if (bx - cx).hypot(by - cy) > 0.38 {
                let crease = (ellipse(x, y, *bx, *by, 0.03, 0.002, *a)).abs() - 0.002;
                c = over(c, hex(0x2E1A10), fill(d, px));
                c = over(c, hex(0x150A05), fill(crease, px) * fill(d, px));
            }
        }
        c = over(c, hex(0xEDE6DC), fill(circle(x, y, cx, cy, 0.32), px));
        c = over(
            c,
            hex(0xD8CFC2),
            fill(circle(x, y, cx, cy, 0.3).abs() - 0.004, px),
        );
        c = over(
            c,
            hex(0xF4EFE8),
            fill(rbox(x, y, cx + 0.27, cy, 0.07, 0.035, 0.035), px),
        );
        c = over(c, hex(0xF7F3EE), fill(circle(x, y, cx, cy, 0.22), px));
        // Crema and the latte heart, a rosetta of stacked leaves.
        let d = (x - cx).hypot(y - cy);
        if d < 0.19 + px {
            let crema = mix(
                hex(0x6B3A1E),
                hex(0xA0643A),
                smooth(0.19, 0.0, d) * 0.6 + 0.3 * fbm(x * 30., y * 30., 3, seed),
            );
            c = over(c, crema, fill(d - 0.19, px));
            let (hx, hy) = (x - cx, y - cy + 0.02);
            for i in 0..5 {
                let r = 0.12 - 0.022 * i as f32;
                let leaf = ellipse(hx, hy, 0., -0.06 + 0.035 * i as f32, r, r * 0.45, 0.);
                c = over(c, hex(0xF1E3CF), fill(leaf, px) * 0.95);
                c = over(
                    c,
                    crema,
                    fill(
                        ellipse(hx, hy, 0., -0.05 + 0.035 * i as f32, r * 0.92, r * 0.3, 0.),
                        px,
                    ) * 0.9,
                );
            }
            c = over(
                c,
                hex(0xF1E3CF),
                fill(segment(hx, hy, 0., -0.12, 0., 0.11) - 0.006, px),
            );
        }
        grain(c, x, y, px, 0.05)
    })
}

fn beans(rng: &mut Rng, w: f32, bag: bool) -> Shader {
    let seed = rng.below(1000) as u32;
    let beans: Vec<(f32, f32, f32, f32)> = (0..if bag { 26 } else { 70 })
        .map(|_| {
            (
                w * rng.range(-0.05, 1.05),
                rng.range(-0.05, 1.05),
                rng.range(0., std::f32::consts::PI),
                rng.range(0.8, 1.2),
            )
        })
        .collect();
    Box::new(move |x, y, px| {
        let mut c = if bag {
            mix(hex(0x1B1B22), hex(0x2A2433), y)
        } else {
            wood(x * 0.5, y, seed)
        };
        for (bx, by, a, s) in &beans {
            if bag && (x - w / 2.).abs() < 0.3 && y > 0.12 && y < 0.95 {
                continue;
            }
            let d = ellipse(x, y, *bx, *by, 0.05 * s, 0.034 * s, *a);
            let light = smooth(
                0.05,
                -0.03,
                ellipse(x, y, bx - 0.01, by - 0.01, 0.04 * s, 0.025 * s, *a),
            );
            c = scale(c, 1. - 0.5 * glow(d.max(0.), 0.012));
            c = over(c, mix(hex(0x3A2012), hex(0x7A4528), light), fill(d, px));
            let crease = ellipse(x, y, *bx, *by, 0.042 * s, 0.003 * s, *a);
            c = over(c, hex(0x1A0D06), fill(crease, px) * fill(d, px));
        }
        if bag {
            // A matte bag: body, folded top, a round label with three bars (the house roaster's mark).
            let body = rbox(x, y, w / 2., 0.56, 0.27, 0.38, 0.03);
            let shade = 0.6 + 0.4 * smooth(w / 2. + 0.27, w / 2. - 0.27, x);
            c = scale(c, 1. - 0.5 * glow(body.max(0.), 0.03));
            c = over(c, scale(hex(0x101014), shade), fill(body, px));
            c = over(
                c,
                scale(hex(0x1C1C24), shade),
                fill(rbox(x, y, w / 2., 0.2, 0.27, 0.03, 0.01), px),
            );
            let label = circle(x, y, w / 2., 0.56, 0.16);
            c = over(c, hex(0xFF4A1C), fill(label, px));
            for (i, k) in [0.95f32, 0.55, 0.25].iter().enumerate() {
                let bx = w / 2. - 0.06 + 0.045 * i as f32;
                let t = (0.62 - y) / 0.12;
                let d = rbox(x - 0.02 * t, y, bx, 0.56, 0.012, 0.06, 0.);
                c = over(c, [*k, *k, *k], fill(d, px));
            }
            c = over(
                c,
                hex(0xF5F0E8),
                fill(rbox(x, y, w / 2., 0.81, 0.12, 0.008, 0.004), px),
            );
            c = over(
                c,
                hex(0x8A8A8A),
                fill(rbox(x, y, w / 2., 0.84, 0.08, 0.005, 0.003), px),
            );
        }
        grain(c, x, y, px, 0.05)
    })
}

/// A geometric cat sitting at (cx, cy) with head radius `r`, painted over `c`; `fur` is its coat.
#[allow(clippy::too_many_arguments)]
fn draw_cat(
    c: Rgb,
    x: f32,
    y: f32,
    px: f32,
    cx: f32,
    cy: f32,
    r: f32,
    fur: Rgb,
    eyes: Rgb,
    look: f32,
) -> Rgb {
    let mut c = c;
    let body = ellipse(x, y, cx, cy + r * 1.7, r * 1.25, r * 1.25, 0.);
    let tail = segment(x, y, cx + r * 1.1, cy + r * 2.6, cx + r * 2.1, cy + r * 1.4) - r * 0.16;
    c = over(c, fur, fill(body.min(tail), px));
    let ears = triangle(
        x,
        y,
        [
            (cx - r * 0.95, cy - r * 0.3),
            (cx - r * 0.75, cy - r * 1.35),
            (cx - r * 0.15, cy - r * 0.85),
        ],
    )
    .min(triangle(
        x,
        y,
        [
            (cx + r * 0.95, cy - r * 0.3),
            (cx + r * 0.15, cy - r * 0.85),
            (cx + r * 0.75, cy - r * 1.35),
        ],
    ));
    let head = ellipse(x, y, cx, cy, r, r * 0.88, 0.);
    c = over(c, fur, fill(head.min(ears), px));
    let inner = triangle(
        x,
        y,
        [
            (cx - r * 0.8, cy - r * 0.5),
            (cx - r * 0.72, cy - r * 1.1),
            (cx - r * 0.35, cy - r * 0.8),
        ],
    )
    .min(triangle(
        x,
        y,
        [
            (cx + r * 0.8, cy - r * 0.5),
            (cx + r * 0.35, cy - r * 0.8),
            (cx + r * 0.72, cy - r * 1.1),
        ],
    ));
    c = over(c, hex(0xE89AA0), fill(inner, px) * 0.8);
    for side in [-1f32, 1.] {
        let (ex, ey) = (cx + side * r * 0.4, cy - r * 0.05);
        c = over(
            c,
            eyes,
            fill(ellipse(x, y, ex, ey, r * 0.2, r * 0.17, 0.), px),
        );
        c = over(
            c,
            hex(0x0A0A0A),
            fill(
                ellipse(x, y, ex + look * r * 0.05, ey, r * 0.05, r * 0.14, 0.),
                px,
            ),
        );
        c = over(
            c,
            [1., 1., 1.],
            fill(circle(x, y, ex + r * 0.06, ey - r * 0.06, r * 0.035), px),
        );
        for k in [-1f32, 0., 1.] {
            let wd = segment(
                x,
                y,
                cx + side * r * 0.3,
                cy + r * 0.35,
                cx + side * r * 1.25,
                cy + r * (0.25 + 0.12 * k),
            ) - r * 0.008;
            c = over(c, hex(0xF0F0F0), fill(wd, px) * 0.8);
        }
    }
    c = over(
        c,
        hex(0xE07A8A),
        fill(
            triangle(
                x,
                y,
                [
                    (cx - r * 0.1, cy + r * 0.22),
                    (cx + r * 0.1, cy + r * 0.22),
                    (cx, cy + r * 0.34),
                ],
            ),
            px,
        ),
    );
    c
}

fn cat(rng: &mut Rng, w: f32, place: CatPlace) -> Shader {
    let seed = rng.below(1000) as u32;
    let fur = [hex(0x2B2B30), hex(0xD9822B), hex(0x8C8C94)][rng.below(3)];
    Box::new(move |x, y, px| {
        let c = match place {
            CatPlace::Keyboard => {
                let mut c = mix(hex(0x2C3E50), hex(0x1A252F), y);
                c = add(
                    c,
                    scale(hex(0xFFB36B), 0.3 * glow((x - w * 0.8).hypot(y - 0.1), 0.5)),
                );
                // A keyboard in perspective-free rows of keys.
                let kb = rbox(x, y, w / 2., 0.8, w * 0.46, 0.17, 0.03);
                c = over(c, hex(0xC9CCD1), fill(kb, px));
                let (kx, ky) = ((x - w * 0.06) / (w * 0.88 / 14.), (y - 0.65) / (0.3 / 5.));
                if kx > 0. && kx < 14. && ky > 0. && ky < 5. {
                    let key = rbox(kx.fract(), ky.fract(), 0.5, 0.5, 0.4, 0.38, 0.12);
                    let k = if hash(kx as i32, ky as i32, seed) > 0.93 {
                        hex(0xFF4A1C)
                    } else {
                        hex(0xF2F3F5)
                    };
                    c = over(c, k, fill(key * 0.05, px));
                }
                draw_cat(c, x, y, px, w * 0.5, 0.33, 0.13, fur, hex(0x9BD34A), 0.3)
            }
            CatPlace::Window => {
                let mut c = mix(hex(0x0D1B3A), hex(0x2D4A7A), y);
                let star = hash((x / px / 2.) as i32, (y / px / 2.) as i32, seed);
                if star > 0.997 {
                    c = add(c, [0.8, 0.8, 0.8]);
                }
                let moon = circle(x, y, w * 0.72, 0.22, 0.08);
                c = add(c, scale(hex(0xFFF3C4), 0.25 * glow(moon.max(0.), 0.08)));
                c = over(c, hex(0xFFF3C4), fill(moon, px));
                c = over(
                    c,
                    mix(hex(0x0D1B3A), hex(0x2D4A7A), 0.3),
                    fill(circle(x, y, w * 0.75, 0.2, 0.07), px) * 0.0,
                );
                // The frame and the sill.
                let frame = (x - w / 2.).abs().min((y - 0.42).abs()) - 0.008;
                let outer = rbox(x, y, w / 2., 0.42, w * 0.46, 0.4, 0.).abs() - 0.03;
                c = over(c, hex(0x1A1410), fill(frame.min(outer), px));
                c = over(
                    c,
                    hex(0x2A1E16),
                    fill(rbox(x, y, w / 2., 0.92, w * 0.6, 0.1, 0.), px),
                );
                draw_cat(
                    c,
                    x,
                    y,
                    px,
                    w * 0.38,
                    0.54,
                    0.12,
                    scale(fur, 0.25),
                    hex(0xF2C14E),
                    -0.4,
                )
            }
            CatPlace::Desk => {
                let mut c = mix(hex(0xE9E4DA), hex(0xD6CFC2), y);
                let monitor = rbox(x, y, w * 0.58, 0.4, w * 0.3, 0.24, 0.02);
                c = scale(c, 1. - 0.25 * glow(monitor.max(0.), 0.04));
                c = over(c, hex(0x18181C), fill(monitor, px));
                let screen = rbox(x, y, w * 0.58, 0.4, w * 0.29, 0.225, 0.01);
                // On the screen: a dark editor with coloured code bars.
                if screen < 0. {
                    c = hex(0x111216);
                    let line = ((y - 0.19) / 0.03).floor();
                    let lx = x - (w * 0.31 + 0.02 * (hash(line as i32, 0, seed) * 4.).floor());
                    let len = w * 0.08 + w * 0.28 * hash(line as i32, 1, seed);
                    if line >= 0. && ((y - 0.19) / 0.03).fract() > 0.35 && lx > 0. && lx < len {
                        c = [hex(0xFF4A1C), hex(0x7AD3FF), hex(0xC792EA), hex(0xC3E88D)]
                            [hash(line as i32, 2, seed).mul_add(4., 0.) as usize % 4];
                        c = scale(c, 0.8);
                    }
                }
                c = over(
                    c,
                    hex(0x2A2A30),
                    fill(rbox(x, y, w * 0.58, 0.7, 0.02, 0.07, 0.), px),
                );
                c = over(
                    c,
                    hex(0xB89470),
                    fill(rbox(x, y, w / 2., 0.9, w * 0.6, 0.12, 0.), px),
                );
                c = over(
                    c,
                    hex(0x3E7D4F),
                    fill(ellipse(x, y, w * 0.12, 0.62, 0.05, 0.14, 0.4), px),
                );
                c = over(
                    c,
                    hex(0x2F6B40),
                    fill(ellipse(x, y, w * 0.1, 0.66, 0.05, 0.13, -0.5), px),
                );
                c = over(
                    c,
                    hex(0xD9D2C5),
                    fill(rbox(x, y, w * 0.11, 0.78, 0.05, 0.05, 0.01), px),
                );
                draw_cat(c, x, y, px, w * 0.2, 0.55, 0.09, fur, hex(0x9BD34A), 0.6)
            }
        };
        grain(c, x, y, px, 0.04)
    })
}

fn leaf(
    x: f32,
    y: f32,
    px: f32,
    c: Rgb,
    bx: f32,
    by: f32,
    size: f32,
    angle: f32,
    colour: Rgb,
) -> Rgb {
    let (s, co) = angle.sin_cos();
    let (dx, dy) = (x - bx, y - by);
    let (u, v) = (dx * co + dy * s, -dx * s + dy * co);
    let d = ellipse(u, v, size, 0., size, size * 0.7, 0.);
    // Monstera slits: thin wedges cut from the edge toward the midrib.
    let a = v.atan2(u - size * 0.2);
    let slit =
        ((a * 5.).sin().abs() - 0.12) * 0.03 + ((u - size).hypot(v) - size * 0.45).max(0.) * 0.0;
    let cut = slit.min(0.) < 0. && (u - size).hypot(v) > size * 0.35;
    let mut c = c;
    if !cut {
        c = scale(c, 1. - 0.3 * glow(d.max(0.), 0.015));
        let vein = segment(u, v, 0., 0., size * 1.9, 0.) - 0.003;
        let shade = mix(
            scale(colour, 0.7),
            colour,
            smooth(-size * 0.7, size * 0.7, v),
        );
        c = over(c, shade, fill(d, px));
        c = over(
            c,
            mix(colour, [0.8, 0.9, 0.6], 0.3),
            fill(vein, px) * fill(d, px),
        );
    }
    c
}

fn plants(rng: &mut Rng, w: f32, shelf: bool) -> Shader {
    let seed = rng.below(1000) as u32;
    let leaves: Vec<(f32, f32, f32, f32)> = (0..9)
        .map(|_| {
            (
                w * rng.range(0.25, 0.75),
                rng.range(0.3, 0.6),
                rng.range(0.1, 0.17),
                rng.range(-2.9, -0.2),
            )
        })
        .collect();
    Box::new(move |x, y, px| {
        let mut c = mix(hex(0xEDE3D1), hex(0xD9C9AE), y);
        c = add(
            c,
            scale(
                hex(0xFFE2B0),
                0.25 * glow((x - w * 0.15).hypot(y - 0.1), 0.6),
            ),
        );
        if shelf {
            for row in 0..2 {
                let sy = 0.45 + 0.42 * row as f32;
                c = over(
                    c,
                    hex(0x8A6A4A),
                    fill(rbox(x, y, w / 2., sy, w * 0.5, 0.015, 0.), px),
                );
                for i in 0..4 {
                    let px0 = w * (0.14 + 0.24 * i as f32);
                    let pot_col =
                        [hex(0xC8643C), hex(0xF2EEE6), hex(0x3B4A5C), hex(0xE0B050)][(i + row) % 4];
                    let k = hash(i as i32, row as i32, seed);
                    for j in 0..5 {
                        let a = -1.57 + (j as f32 - 2.) * 0.45;
                        c = leaf(
                            x,
                            y,
                            px,
                            c,
                            px0,
                            sy - 0.1,
                            0.06 + 0.03 * k,
                            a,
                            mix(hex(0x2F6B3A), hex(0x6FAF55), k),
                        );
                    }
                    let pot = rbox(
                        x,
                        y,
                        px0,
                        sy - 0.07,
                        0.06 - (y - (sy - 0.07)) * 0.15,
                        0.055,
                        0.01,
                    );
                    c = over(c, pot_col, fill(pot, px));
                }
            }
        } else {
            for (i, (bx, by, size, a)) in leaves.iter().enumerate() {
                let stem = segment(x, y, w / 2., 0.78, *bx, *by) - 0.004;
                c = over(c, hex(0x3C6B35), fill(stem, px));
                let k = i as f32 / 9.;
                c = leaf(
                    x,
                    y,
                    px,
                    c,
                    *bx,
                    *by,
                    *size,
                    *a,
                    mix(hex(0x1F5A32), hex(0x4E9A48), k),
                );
            }
            let pot = rbox(x, y, w / 2., 0.87, 0.16 - (y - 0.87) * 0.3, 0.12, 0.02);
            c = scale(c, 1. - 0.3 * glow(pot.max(0.), 0.03));
            c = over(c, hex(0xC8643C), fill(pot, px));
            c = over(
                c,
                hex(0xA8502E),
                fill(rbox(x, y, w / 2., 0.76, 0.18, 0.02, 0.01), px),
            );
        }
        grain(c, x, y, px, 0.04)
    })
}

fn ui(rng: &mut Rng, w: f32, kind: UiKind) -> Shader {
    let seed = rng.below(1000) as u32;
    Box::new(move |x, y, px| {
        let accent = hex(0xFF4A1C);
        let c = match kind {
            UiKind::Phones => {
                let mut c = mix(hex(0xFFD9C7), hex(0xFF9E7A), x / w);
                for i in 0..3 {
                    let cx = w * (0.22 + 0.28 * i as f32);
                    let cy = 0.53 + if i == 1 { -0.04 } else { 0.03 };
                    let phone = rbox(x, y, cx, cy, 0.13, 0.4, 0.05);
                    c = scale(c, 1. - 0.25 * glow(phone.max(0.), 0.04));
                    c = over(c, hex(0x111111), fill(phone, px));
                    let screen = rbox(x, y, cx, cy, 0.12, 0.385, 0.04);
                    if screen < 0. {
                        c = [1., 1., 1.];
                        // Each screen: a hero art block, a title bar, two text bars, a button.
                        let hero = rbox(x, y, cx, cy - 0.18, 0.1, 0.12, 0.02);
                        let hue = [hex(0xFF4A1C), hex(0x7F5AF0), hex(0x2CB67D)][i];
                        c = over(
                            c,
                            mix(hue, [1., 1., 1.], 0.3 * (y - cy + 0.3) / 0.24),
                            fill(hero, px),
                        );
                        c = over(
                            c,
                            hex(0x111111),
                            fill(rbox(x, y, cx - 0.02, cy + 0.0, 0.08, 0.012, 0.006), px),
                        );
                        c = over(
                            c,
                            hex(0xC8C8C8),
                            fill(rbox(x, y, cx - 0.01, cy + 0.05, 0.09, 0.007, 0.004), px),
                        );
                        c = over(
                            c,
                            hex(0xC8C8C8),
                            fill(rbox(x, y, cx - 0.03, cy + 0.08, 0.07, 0.007, 0.004), px),
                        );
                        c = over(
                            c,
                            accent,
                            fill(rbox(x, y, cx, cy + 0.29, 0.09, 0.025, 0.025), px),
                        );
                        for d in 0..3 {
                            let on = d == i;
                            c = over(
                                c,
                                if on { accent } else { hex(0xDDDDDD) },
                                fill(
                                    circle(x, y, cx - 0.02 + 0.02 * d as f32, cy + 0.22, 0.005),
                                    px,
                                ),
                            );
                        }
                    }
                }
                c
            }
            UiKind::Skeleton => {
                let mut c = hex(0x0E0E10);
                let shimmer = 0.5 + 0.5 * ((x - y * 0.6) * 6.).sin();
                let bar = mix(hex(0x1F1F24), hex(0x2D2D34), shimmer);
                for row in 0..4 {
                    let ry = 0.14 + 0.23 * row as f32;
                    c = over(c, bar, fill(circle(x, y, 0.12, ry, 0.05), px));
                    c = over(
                        c,
                        bar,
                        fill(rbox(x, y, 0.38, ry - 0.025, 0.2, 0.014, 0.014), px),
                    );
                    c = over(
                        c,
                        bar,
                        fill(
                            rbox(x, y, 0.2 + w * 0.36, ry + 0.015, w * 0.36, 0.012, 0.012),
                            px,
                        ),
                    );
                    c = over(
                        c,
                        bar,
                        fill(
                            rbox(x, y, 0.2 + w * 0.26, ry + 0.05, w * 0.26, 0.012, 0.012),
                            px,
                        ),
                    );
                    if row % 2 == 0 {
                        c = over(
                            c,
                            scale(bar, 0.85),
                            fill(rbox(x, y, w * 0.86, ry, w * 0.08, 0.05, 0.016), px),
                        );
                    }
                }
                c = over(
                    c,
                    accent,
                    fill(rbox(x, y, w / 2., 0.94, 0.04, 0.012, 0.012), px),
                );
                c
            }
            UiKind::Padding => {
                let mut c = hex(0xF4F5F7);
                for (i, (cx, cy, hw, hh)) in [
                    (0.3, 0.3, 0.22, 0.18),
                    (0.95, 0.3, 0.33, 0.18),
                    (0.62, 0.74, 0.55, 0.16),
                ]
                .iter()
                .enumerate()
                {
                    let cx = cx * w / 1.33;
                    let outer = rbox(x, y, cx, *cy, *hw, *hh, 0.02);
                    let inner = rbox(x, y, cx, *cy, hw - 0.04, hh - 0.04, 0.01);
                    let pad = outer < 0. && inner > 0.;
                    c = over(c, [1., 1., 1.], fill(outer, px));
                    if pad {
                        // The overlay's padding hatch in green, margins in orange.
                        let hatch = ((x + y) * 160.).sin() > 0.4;
                        c = mix(c, hex(0x9FE2A8), if hatch { 0.8 } else { 0.5 });
                    }
                    c = over(c, hex(0x7EB6FF), fill(inner, px) * 0.35);
                    c = over(c, hex(0x2B6CD8), fill(inner.abs() - 0.0015, px));
                    c = over(c, hex(0xF29E4C), fill(outer.abs() - 0.0015, px));
                    c = over(
                        c,
                        hex(0x26262B),
                        fill(
                            rbox(x, y, cx - hw * 0.3, cy - hh * 0.3, hw * 0.45, 0.012, 0.006),
                            px,
                        ),
                    );
                    c = over(
                        c,
                        hex(0x9A9AA2),
                        fill(
                            rbox(
                                x,
                                y,
                                cx - hw * 0.2,
                                cy + 0.01 + 0.02 * i as f32,
                                hw * 0.55,
                                0.008,
                                0.004,
                            ),
                            px,
                        ),
                    );
                }
                c
            }
            UiKind::Checks => {
                let mut c = mix(hex(0x0B1F14), hex(0x06120B), y);
                let (gx, gy) = (x / (w / 12.), (y - 0.08) / (0.84 / 6.));
                if gy > 0. && gy < 6. {
                    let (cx, cy) = (gx.fract() - 0.5, gy.fract() - 0.5);
                    let pass = hash(gx as i32, gy as i32, seed) > 0.04;
                    let tile = rbox(cx, cy, 0., 0., 0.36, 0.36, 0.12) * (w / 12.);
                    let colour = if pass { hex(0x2FBF71) } else { hex(0xE5484D) };
                    c = over(c, scale(colour, 0.25), fill(tile, px));
                    let tick = segment(cx, cy, -0.16, 0.0, -0.04, 0.13)
                        .min(segment(cx, cy, -0.04, 0.13, 0.18, -0.14))
                        * (w / 12.)
                        - 0.004;
                    c = over(c, colour, fill(tick, px));
                }
                c
            }
        };
        grain(c, x, y, px, 0.03)
    })
}

fn chart(rng: &mut Rng, w: f32) -> Shader {
    let seed = rng.below(1000) as u32;
    let bars = 22;
    let heights: Vec<f32> = (0..bars)
        .map(|i| {
            let t = i as f32 / bars as f32;
            0.15 + 0.55 * (1. - (t - 0.55).abs() * 1.6).max(0.) + 0.18 * fbm(t * 6., 0., 3, seed)
        })
        .collect();
    Box::new(move |x, y, px| {
        let mut c = mix(hex(0x1D2B53), hex(0xFF9E7A), smooth(0., 0.95, y));
        c = add(
            c,
            scale(
                hex(0xFFD56B),
                0.5 * glow((x - w * 0.7).hypot(y - 0.35), 0.18),
            ),
        );
        let bw = w / bars as f32;
        let i = ((x / bw) as usize).min(bars - 1);
        let top = 0.9 - heights[i] * 0.8;
        let inside = (x - i as f32 * bw - bw / 2.).abs() < bw * 0.38;
        if inside && y > top && y < 0.9 {
            let snow = y < top + 0.025 && heights[i] > 0.45;
            c = if snow {
                hex(0xF4F6FA)
            } else {
                mix(hex(0x3A2F5B), hex(0x1A1530), (y - top) / 0.6)
            };
        }
        c = over(c, hex(0xF4F6FA), fill((y - 0.9).abs() - 0.002, px));
        for k in 1..4 {
            let gy = 0.9 - 0.2 * k as f32;
            if ((x / 0.02) as i32) % 2 == 0 {
                c = over(c, [1., 1., 1.], fill((y - gy).abs() - 0.0008, px) * 0.35);
            }
        }
        grain(c, x, y, px, 0.04)
    })
}

fn orbs(rng: &mut Rng, w: f32, p: [u32; 5]) -> Shader {
    let p = p.map(hex);
    let mut balls: Vec<(f32, f32, f32, Rgb)> = (0..60)
        .map(|_| {
            let depth = rng.range(0., 1.);
            (
                w * rng.range(-0.05, 1.05),
                0.25 + depth * 0.8 + rng.range(-0.1, 0.1),
                0.02 + 0.09 * depth,
                p[1 + rng.below(4)],
            )
        })
        .collect();
    balls.sort_by(|a, b| a.2.total_cmp(&b.2));
    Box::new(move |x, y, px| {
        let mut c = mix(p[0], scale(p[1], 0.6), y);
        for (bx, by, r, colour) in &balls {
            // Far orbs are soft (depth of field), near ones crisp.
            let blur = px + (0.06 - r).abs() * 0.15;
            let d = circle(x, y, *bx, *by, *r);
            if d > blur * 2. {
                continue;
            }
            let (nx, ny) = ((x - bx) / r, (y - by) / r);
            let nz = (1. - nx * nx - ny * ny).max(0.).sqrt();
            let light = (-nx * 0.45 - ny * 0.6 + nz * 0.65).max(0.);
            let spec = light.powf(24.);
            let shade = add(scale(*colour, 0.12 + 0.95 * light), [spec * 0.8; 3]);
            c = over(c, shade, (0.5 - d / blur).clamp(0., 1.));
        }
        grain(c, x, y, px, 0.05)
    })
}

fn sketch(rng: &mut Rng, w: f32) -> Shader {
    let seed = rng.below(1000) as u32;
    Box::new(move |x, y, px| {
        let mut c = mix(hex(0x2E2A26), hex(0x3A342E), fbm(x * 3., y * 3., 3, seed));
        let paper = rbox(x, y, w * 0.45, 0.5, w * 0.36, 0.44, 0.005);
        c = scale(c, 1. - 0.5 * glow(paper.max(0.), 0.03));
        let mut ink = 0f32;
        if paper < 0. {
            c = mix(hex(0xFAF7F0), hex(0xEFEADF), fbm(x * 40., y * 40., 2, seed));
            // A wobbly pencil wireframe: two phones and arrows.
            let wob = 0.002 * (fbm(x * 80., y * 80., 2, seed + 4) - 0.5);
            for (i, cx) in [w * 0.28, w * 0.58].iter().enumerate() {
                let frame = rbox(x + wob, y, *cx, 0.48, 0.12, 0.3, 0.03).abs() - 0.0018;
                let hero = rbox(x, y + wob, *cx, 0.36, 0.09, 0.08, 0.).abs() - 0.0014;
                let cross = segment(x, y, cx - 0.09, 0.28, cx + 0.09, 0.44).min(segment(
                    x,
                    y,
                    cx - 0.09,
                    0.44,
                    cx + 0.09,
                    0.28,
                )) - 0.001;
                let mut d = frame.min(hero).min(cross);
                for l in 0..3 {
                    d = d.min(
                        segment(
                            x + wob,
                            y,
                            cx - 0.09,
                            0.52 + 0.04 * l as f32,
                            cx + 0.05 - 0.03 * (l + i) as f32,
                            0.52 + 0.04 * l as f32,
                        ) - 0.0016,
                    );
                }
                d = d.min(rbox(x, y, *cx, 0.71, 0.07, 0.018, 0.018).abs() - 0.0016);
                ink = ink.max(fill(d, px));
            }
            let arrow = segment(x, y, w * 0.41, 0.48, w * 0.45, 0.48)
                .min(segment(x, y, w * 0.45, 0.48, w * 0.44, 0.47))
                .min(segment(x, y, w * 0.45, 0.48, w * 0.44, 0.49))
                - 0.0018;
            ink = ink.max(fill(arrow, px));
            c = over(c, hex(0x3C3C44), ink * 0.85);
            c = over(
                c,
                hex(0xFF4A1C),
                fill(circle(x, y, w * 0.58, 0.71, 0.012), px) * 0.7,
            );
        }
        // Pens: an orange one and a black one at angles.
        for (i, (ax, ay, bx, by, col)) in [
            (w * 0.84, 0.2, w * 0.96, 0.85, 0xFF4A1C),
            (w * 0.9, 0.12, w * 0.78, 0.8, 0x1A1A1E),
        ]
        .iter()
        .enumerate()
        {
            let d = segment(x, y, *ax, *ay, *bx, *by) - 0.018;
            c = scale(
                c,
                1. - 0.4
                    * glow(
                        segment(x - 0.01, y - 0.01, *ax, *ay, *bx, *by).max(0.) - 0.018,
                        0.015,
                    ),
            );
            c = over(c, hex(*col), fill(d, px));
            c = over(
                c,
                add(hex(*col), [0.2; 3]),
                fill(segment(x, y, ax - 0.006, *ay, bx - 0.006, *by) - 0.004, px) * 0.6,
            );
            c = over(
                c,
                hex(0xC9C9CF),
                fill(circle(x, y, *ax, *ay, 0.02 - 0.004 * i as f32), px),
            );
        }
        grain(c, x, y, px, 0.04)
    })
}

fn confetti(rng: &mut Rng, w: f32) -> Shader {
    let bits: Vec<(f32, f32, f32, Rgb, u8)> = (0..140)
        .map(|_| {
            let colours = [0xFF4A1C, 0xFFD56B, 0x7F5AF0, 0x2CB67D, 0xFF8FB1, 0x7AD3FF];
            (
                w * rng.range(0., 1.),
                rng.range(0., 1.),
                rng.range(0., std::f32::consts::PI),
                hex(colours[rng.below(6)]),
                rng.below(3) as u8,
            )
        })
        .collect();
    Box::new(move |x, y, px| {
        let mut c = mix(hex(0x1A0B2E), hex(0x3D1A6E), y);
        c = add(
            c,
            scale(
                hex(0xFF4A1C),
                0.35 * glow((x - w / 2.).hypot(y - 0.6), 0.35),
            ),
        );
        // A big mug in the middle, steam above.
        let mug = rbox(x, y, w / 2., 0.64, 0.16, 0.2, 0.04);
        let handle = (rbox(x, y, w / 2. + 0.2, 0.62, 0.06, 0.08, 0.05).abs() - 0.018)
            .max(-(x - w / 2. - 0.16));
        c = over(c, hex(0xF5F0E8), fill(mug.min(handle), px));
        c = over(
            c,
            hex(0xFF4A1C),
            fill(rbox(x, y, w / 2., 0.64, 0.16, 0.05, 0.), px) * fill(mug, px),
        );
        for s in 0..3 {
            let sx = w / 2. - 0.06 + 0.06 * s as f32;
            let steam = (x - sx - 0.015 * ((y * 30.) + s as f32).sin()).abs() - 0.006;
            c = over(
                c,
                [1., 1., 1.],
                fill(steam, px) * smooth(0.42, 0.3, y) * smooth(0.18, 0.3, y) * 0.6,
            );
        }
        for (bx, by, a, colour, kind) in &bits {
            let d = match kind {
                0 => ellipse(x, y, *bx, *by, 0.012, 0.005, *a),
                1 => circle(x, y, *bx, *by, 0.006),
                _ => ellipse(x, y, *bx, *by, 0.018, 0.003, *a),
            };
            c = over(c, *colour, fill(d, px));
        }
        grain(c, x, y, px, 0.04)
    })
}

fn rain(rng: &mut Rng, w: f32, p: [u32; 5]) -> Shader {
    let base = mesh(rng, w, p);
    let seed = rng.below(1000) as u32;
    let drops: Vec<(f32, f32, f32)> = (0..90)
        .map(|_| {
            (
                w * rng.range(0., 1.),
                rng.range(0., 1.),
                rng.range(0.004, 0.016),
            )
        })
        .collect();
    Box::new(move |x, y, px| {
        // Out of focus behind the glass: the colour fields, dimmed; drops refract a sharper, brighter copy.
        let mut c = scale(base(x, y, px), 0.75);
        for (dx, dy, r) in &drops {
            let d = ellipse(x, y, *dx, *dy, *r, r * 1.2, 0.);
            if d < px {
                let (nx, ny) = ((x - dx) / r, (y - dy) / r);
                let refr = base(dx - nx * r * 3., dy - ny * r * 3., px);
                let lit = add(scale(refr, 1.1), [0.25 * (-ny).max(0.).powi(6); 3]);
                c = over(c, lit, fill(d, px));
            }
            let trail = segment(x, y, *dx, dy - 0.15 * r * 10., *dx, *dy) - r * 0.25;
            c = over(c, scale(c, 1.15), fill(trail, px) * 0.5);
        }
        let streak = smooth(0.9, 1., noise(x * 200., y * 4., seed));
        grain(add(c, [0.03 * streak; 3]), x, y, px, 0.04)
    })
}

fn hdr_sunset(rng: &mut Rng, w: f32) -> Shader {
    let sx = w * rng.range(0.42, 0.58);
    let seed = rng.below(1000) as u32;
    Box::new(move |x, y, px| {
        let horizon = 0.6;
        let sy = horizon - 0.035;
        let sun_at = |x: f32, y: f32| {
            let d = (x - sx).hypot(y - sy);
            8.0 * fill(d - 0.04, px) + 1.6 * glow(d, 0.08) + 0.6 * glow(d, 0.3)
        };
        let c = if y < horizon {
            let t = y / horizon;
            let sky = mix(hex(0x1B1640), hex(0xF27A3C), t * t);
            let sky = mix(sky, hex(0xFFC27A), smooth(0.75, 1., t) * 0.6);
            let cloud = smooth(0.58, 0.72, fbm(x * 2.5, y * 10., 4, seed)) * smooth(0.1, 0.45, y);
            let mut c = over(sky, mix(hex(0x5A2A4A), hex(0xFFB070), t), cloud * 0.7);
            c = add(c, scale([1., 0.62, 0.3], sun_at(x, y)));
            c
        } else {
            let depth = (y - horizon) / (1. - horizon);
            let ripple = fbm(x * 18., y * 160., 3, seed + 2);
            let streak = glow((x - sx) / (0.03 + 0.25 * depth), 1.) * smooth(0.4, 0.75, ripple);
            let mut c = mix(hex(0x5A2C34), hex(0x0E0A18), depth.sqrt());
            c = add(
                c,
                scale([1., 0.55, 0.25], 4.5 * streak * (1. - 0.6 * depth)),
            );
            c
        };
        // A headland on the left.
        let land =
            horizon - 0.07 * (1. - smooth(0., w * 0.3, x)) - 0.02 * fbm(x * 10., 0., 3, seed);
        let c = if y > land && y < horizon + 0.003 && x < w * 0.35 {
            [0.01, 0.006, 0.01]
        } else {
            c
        };
        grain(c, x, y, px, 0.03)
    })
}

fn hdr_neon(rng: &mut Rng, w: f32) -> Shader {
    let shift = rng.range(-0.05, 0.05);
    let seed = rng.below(1000) as u32;
    Box::new(move |x, y, px| {
        // A brick wall, barely lit.
        let row = (y / 0.05).floor();
        let bx = (x / 0.12 + 0.5 * (row % 2.)).fract();
        let mortar = bx < 0.04 || (y / 0.05).fract() < 0.08;
        let mut c = if mortar {
            hex(0x0B0A0E)
        } else {
            scale(hex(0x3A2224), 0.5 + 0.5 * fbm(x * 30., y * 30., 2, seed))
        };
        c = scale(c, 0.4);
        // Tubes: a wave, a circle and a bar; each a hot core and a wide glow on the bricks.
        let tubes: [(f32, Rgb); 3] = [
            (
                ((y - (0.32 + shift + 0.05 * (x * 9.).sin())).abs() - 0.006)
                    .max(-(x - w * 0.08))
                    .max(x - w * 0.92),
                [3.5, 0.3, 1.8],
            ),
            (
                (circle(x, y, w * 0.68, 0.62, 0.15)).abs() - 0.007,
                [0.3, 2.8, 3.6],
            ),
            (
                segment(x, y, w * 0.12, 0.72, w * 0.42, 0.72) - 0.007,
                [4.0, 1.6, 0.2],
            ),
        ];
        for (d, colour) in tubes {
            let core = fill(d, px);
            c = add(
                c,
                scale(colour, 0.35 * glow(d, 0.02) + 0.12 * glow(d, 0.09)),
            );
            c = add(
                c,
                scale(
                    mix(colour, [colour[0].max(colour[1]).max(colour[2]); 3], 0.5),
                    1.4 * core,
                ),
            );
        }
        grain(c, x, y, px, 0.03)
    })
}
