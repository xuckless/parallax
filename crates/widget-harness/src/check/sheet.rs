//! The pictures an agent reads: every sheet at most 1540 x 784 px, so no model shrinks it, one picture pixel per device
//! pixel (the zoom at 8 times, nearest neighbour), each cell with its name above it.

use ab_glyph::{Font as _, FontRef, PxScale, ScaleFont as _};
use image::{Rgba, RgbaImage, imageops};

use super::motion::{CHANNELS, FPS, Run};
use super::record::Rect;

pub const WIDE: u32 = 1540;
pub const TALL: u32 = 784;
const PAPER: Rgba<u8> = Rgba([44, 46, 52, 255]);
const INK: Rgba<u8> = Rgba([236, 236, 240, 255]);
const LABEL: u32 = 18;
const GAP: u32 = 8;

/// Draws labels with the demo's Noto Sans (OFL).
pub struct Pen {
    font: FontRef<'static>,
}

impl Pen {
    pub fn new() -> anyhow::Result<Pen> {
        let font = include_bytes!("../../../../examples/hello/fonts/NotoSans-Regular.ttf");
        Ok(Pen {
            font: FontRef::try_from_slice(font)?,
        })
    }

    pub fn write(&self, on: &mut RgbaImage, x: i32, y: i32, size: f32, text: &str, ink: Rgba<u8>) {
        let font = self.font.as_scaled(PxScale::from(size));
        let mut pen = x as f32;
        for c in text.chars() {
            let id = font.glyph_id(c);
            let glyph =
                id.with_scale_and_position(size, ab_glyph::point(pen, y as f32 + font.ascent()));
            pen += font.h_advance(id);
            let Some(outline) = self.font.outline_glyph(glyph) else {
                continue;
            };
            let b = outline.px_bounds();
            outline.draw(|gx, gy, cover| {
                dot(
                    on,
                    b.min.x as i32 + gx as i32,
                    b.min.y as i32 + gy as i32,
                    ink,
                    cover,
                );
            });
        }
    }
}

fn dot(on: &mut RgbaImage, x: i32, y: i32, ink: Rgba<u8>, cover: f32) {
    let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
        return;
    };
    if let Some(p) = on.get_pixel_mut_checked(x, y) {
        for i in 0..3 {
            p[i] = (p[i] as f32 + (ink[i] as f32 - p[i] as f32) * cover.min(1.)) as u8;
        }
    }
}

fn blank(w: u32, h: u32) -> RgbaImage {
    RgbaImage::from_pixel(w, h, PAPER)
}

/// `rect` of `image`, cut to it.
pub fn crop(image: &RgbaImage, rect: Rect) -> RgbaImage {
    let x = rect.x.max(0.) as u32;
    let y = rect.y.max(0.) as u32;
    let w = (rect.right().ceil() as u32)
        .min(image.width())
        .saturating_sub(x);
    let h = (rect.bottom().ceil() as u32)
        .min(image.height())
        .saturating_sub(y);
    imageops::crop_imm(
        image,
        x.min(image.width() - 1),
        y.min(image.height() - 1),
        w.max(1),
        h.max(1),
    )
    .to_image()
}

pub struct Cell {
    pub label: String,
    pub image: RgbaImage,
}

/// Lays `cells` out in rows, on as many sheets as they need: more cells make another sheet, never smaller cells.
pub fn sheets(pen: &Pen, title: &str, cells: &[Cell]) -> Vec<RgbaImage> {
    let mut out = Vec::new();
    let mut page = blank(WIDE, TALL);
    let top = LABEL + GAP;
    let (mut x, mut y, mut row) = (GAP, top, 0);
    pen.write(&mut page, GAP as i32, 3, 15., title, INK);
    for cell in cells {
        // A cell larger than a sheet keeps its top left.
        let image = crop(
            &cell.image,
            Rect {
                x: 0.,
                y: 0.,
                w: (WIDE - 2 * GAP) as f32,
                h: (TALL - top - LABEL - GAP) as f32,
            },
        );
        let (w, h) = (image.width().max(150), image.height() + LABEL);
        if x + w + GAP > WIDE {
            (x, y, row) = (GAP, y + row + GAP, 0);
        }
        if y + h > TALL {
            out.push(std::mem::replace(&mut page, blank(WIDE, TALL)));
            pen.write(&mut page, GAP as i32, 3, 15., title, INK);
            (x, y, row) = (GAP, top, 0);
        }
        pen.write(&mut page, x as i32, y as i32, 13., &cell.label, INK);
        imageops::overlay(&mut page, &image, x as i64, (y + LABEL) as i64);
        x += w + GAP;
        row = row.max(h);
    }
    out.push(page);
    out
}

/// `rect` of `image` at 8 times, no smoothing; `boost` multiplies its distance from the page, to see faint shadows.
pub fn zoom(image: &RgbaImage, x: f32, y: f32, boost: bool) -> RgbaImage {
    const SIDE: u32 = 32;
    let page = super::pixels::page(image);
    RgbaImage::from_fn(SIDE * 8, SIDE * 8, |px, py| {
        let (sx, sy) = (x as i32 + px as i32 / 8, y as i32 + py as i32 / 8);
        let c = super::pixels::at(image, sx, sy).unwrap_or(page);
        let c = if boost {
            std::array::from_fn(|i| (page[i] + (c[i] - page[i]) * 8.).clamp(0., 255.))
        } else {
            c
        };
        Rgba([c[0] as u8, c[1] as u8, c[2] as u8, 255])
    })
}

/// Stands for a cut that is one flat colour: struck through.
pub fn nothing() -> RgbaImage {
    RgbaImage::from_fn(256, 256, |x, y| if (x + y) % 32 < 2 { INK } else { PAPER })
}

/// The part of the pictures anything is in, over the whole motion.
fn used(run: &Run) -> Rect {
    let Some(first) = run.pictures.first() else {
        return Rect::default();
    };
    let page = super::pixels::page(first);
    let all = Rect {
        x: 0.,
        y: 0.,
        w: first.width() as f32,
        h: first.height() as f32,
    };
    (run.pictures.iter().step_by(6))
        .filter_map(|p| super::pixels::ink(p, all, page, 3.))
        .reduce(|a, b| a.join(&b))
        .unwrap_or(all)
        .grow(8.)
}

/// Twelve pictures from the first input until all is still, over the curves of what moved most.
pub fn filmstrip(pen: &Pen, title: &str, run: &Run) -> RgbaImage {
    let mut page = blank(WIDE, TALL);
    pen.write(&mut page, GAP as i32, 3, 15., title, INK);
    if run.pictures.is_empty() {
        return page;
    }
    let area = used(run);
    let moving = |i: usize| i > 0 && run.pictures[i] != run.pictures[i - 1];
    let last = (0..run.pictures.len())
        .rev()
        .find(|i| moving(*i))
        .unwrap_or(0);
    let first = ((run.inputs.first().copied().unwrap_or(0.) * FPS) as usize).min(last);
    let (cell_w, cell_h) = (WIDE / 6, 210);
    for n in 0..12u32 {
        let i = first + (last - first) * n as usize / 11;
        let cut = crop(&run.pictures[i.min(run.pictures.len() - 1)], area);
        let fit = ((cell_w - GAP) as f32 / cut.width() as f32)
            .min((cell_h - LABEL - 4) as f32 / cut.height() as f32)
            .min(1.);
        let small = if fit < 1. {
            let size = |v: u32| ((v as f32 * fit) as u32).max(1);
            imageops::resize(
                &cut,
                size(cut.width()),
                size(cut.height()),
                imageops::FilterType::Triangle,
            )
        } else {
            cut
        };
        let (x, y) = (n % 6 * cell_w + GAP / 2, LABEL + GAP + n / 6 * cell_h);
        pen.write(
            &mut page,
            x as i32,
            y as i32,
            13.,
            &format!("{:.0} ms", i as f64 / FPS * 1000.),
            INK,
        );
        imageops::overlay(&mut page, &small, x as i64, (y + LABEL) as i64);
    }
    curves(pen, &mut page, run, LABEL + GAP + 2 * cell_h);
    page
}

const HUES: [Rgba<u8>; 6] = [
    Rgba([255, 120, 110, 255]),
    Rgba([110, 220, 130, 255]),
    Rgba([110, 170, 255, 255]),
    Rgba([255, 210, 90, 255]),
    Rgba([220, 140, 255, 255]),
    Rgba([120, 230, 230, 255]),
];

/// One graph per channel; the six things that moved most in each, a line at every input.
fn curves(pen: &Pen, page: &mut RgbaImage, run: &Run, top: u32) {
    let (w, h) = (WIDE / 3, (TALL - top) / 2);
    let n = run
        .tracks
        .iter()
        .map(|t| t.values.len())
        .max()
        .unwrap_or(1)
        .max(2);
    for (c, channel) in CHANNELS.iter().enumerate() {
        let (x0, y0) = (c as u32 % 3 * w + GAP, top + c as u32 / 3 * h);
        let (gw, gh) = ((w - 2 * GAP - 150) as f32, (h - LABEL - GAP) as f32);
        let range = |t: &super::motion::Track| {
            t.values
                .iter()
                .flatten()
                .fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v[c]), a.1.max(v[c])))
        };
        let mut moved: Vec<_> = (run.tracks.iter())
            .map(|t| (range(t), t))
            .filter(|((low, high), _)| high - low > if c == 5 { 0.02 } else { 0.5 })
            .collect();
        moved.sort_by(|a, b| (b.0.1 - b.0.0).total_cmp(&(a.0.1 - a.0.0)));
        moved.truncate(6);
        let low = moved.iter().map(|m| m.0.0).fold(f32::MAX, f32::min);
        let high = moved.iter().map(|m| m.0.1).fold(f32::MIN, f32::max);
        let title = if moved.is_empty() {
            format!("{channel}: still")
        } else {
            format!("{channel} {low:.1} to {high:.1}")
        };
        pen.write(page, x0 as i32, y0 as i32, 13., &title, INK);
        let base = (y0 + LABEL) as f32;
        for t in &run.inputs {
            let x = x0 as f32 + (t / run.end) as f32 * gw;
            for y in 0..gh as i32 {
                dot(
                    page,
                    x as i32,
                    base as i32 + y,
                    INK,
                    if y % 6 < 3 { 0.5 } else { 0. },
                );
            }
        }
        for (k, (_, track)) in moved.iter().enumerate() {
            pen.write(
                page,
                (x0 as f32 + gw) as i32 + 6,
                base as i32 + k as i32 * 16,
                12.,
                &track.name,
                HUES[k],
            );
            let point = |i: usize| {
                track.values.get(i).copied().flatten().map(|v| {
                    (
                        x0 as f32 + i as f32 / (n - 1) as f32 * gw,
                        base + gh - 2. - (v[c] - low) / (high - low).max(1e-3) * (gh - 4.),
                    )
                })
            };
            for i in 1..n {
                if let (Some(a), Some(b)) = (point(i - 1), point(i)) {
                    let steps = (b.1 - a.1).abs().max(b.0 - a.0).ceil().max(1.) as i32;
                    for s in 0..=steps {
                        let k_ = s as f32 / steps as f32;
                        dot(
                            page,
                            (a.0 + (b.0 - a.0) * k_) as i32,
                            (a.1 + (b.1 - a.1) * k_) as i32,
                            HUES[k],
                            1.,
                        );
                    }
                }
            }
        }
    }
}

/// The motion as a video at a display's rate. `ffmpeg` makes it; without it there is none.
pub fn video(run: &Run, to: &std::path::Path) -> anyhow::Result<()> {
    use std::io::Write as _;
    let Some(first) = run.pictures.first() else {
        return Ok(());
    };
    let area = used(run);
    let even = |v: f32| (v as u32 / 2 * 2).max(2);
    let cut = crop(first, area);
    let (w, h) = (even(cut.width() as f32), even(cut.height() as f32));
    let mut child = std::process::Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
        ])
        .args(["-s", &format!("{w}x{h}"), "-r", "60", "-i", "-"])
        .args([
            "-c:v",
            "libvpx-vp9",
            "-crf",
            "18",
            "-b:v",
            "0",
            "-deadline",
            "realtime",
            "-cpu-used",
            "8",
        ])
        .args(["-pix_fmt", "yuv444p"])
        .arg(to)
        .stdin(std::process::Stdio::piped())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        for picture in &run.pictures {
            let frame = imageops::crop_imm(
                &**picture,
                area.x.max(0.) as u32,
                area.y.max(0.) as u32,
                w,
                h,
            )
            .to_image();
            stdin.write_all(frame.as_raw())?;
        }
    }
    anyhow::ensure!(child.wait()?.success(), "ffmpeg failed");
    Ok(())
}
