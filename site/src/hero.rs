//! The hero canvas: platform logos strike on at different depths, then each
//! silhouette travels an arc and folds into a bar of the mark. Once locked, the
//! camera swings round to show the outlined copies standing behind it.
//! Also used in `HeroMode::Locked` for the Parallax motion demo.

use std::collections::VecDeque;

use parallax::gpui::{
    App, Bounds, ContentMask, FontWeight, Pixels, Point, SharedString, Window, bounds, fill, point,
    px, size,
};

use crate::brand::{BARS, P2, paint_poly, paint_poly_smooth, paint_poly_stroke};
use crate::flicker::{DIM, Rng, Seg, level_at, strike_segs, total_ms};
use crate::logos::LOGOS;
use crate::tokens::{BLACK, VALUES, colour, colour_alpha};

const IN_MS: f32 = 1500.0;
const HOLD_MS: f32 = 2300.0;
const MOVE_MS: f32 = 820.0;
const GAP_MS: f32 = 70.0;
const MORPH_MS: f32 = MOVE_MS + GAP_MS * 4.0;
const UNLOCK_MS: f32 = 650.0;
const SWING_MS: f32 = 1400.0;
/// After the lock, the swing (1400 ms) and the copies' strikes (up to ~1900 ms) are done by this time.
const SETTLE_MS: f32 = 2600.0;
/// An idle twitch or tear shows for this long after it starts.
const IDLE_EVENT_MS: f32 = 400.0;

const TWITCH_SEGS: &[Seg] = &[
    (0.0, 40.0),
    (1.0, 30.0),
    (0.0, 60.0),
    (DIM, 80.0),
    (0.0, 25.0),
];

/// Where logos wait, as fractions of free half-width and half-height.
const SLOTS: [P2; 5] = [
    [-0.76, -0.50],
    [-0.36, 0.56],
    [0.04, -0.60],
    [0.44, 0.60],
    [0.78, -0.30],
];

/// Per-logo depth (in 500px-mark coordinates).
const LOGO_Z: [f32; 5] = [60.0, -60.0, -220.0, -300.0, -460.0];

/// Whether the hero plays the intro morph or starts locked as the 3D mark.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HeroMode {
    Intro,
    Locked,
}

/// Explicit hero animation phase.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HeroPhase {
    In,
    Hold,
    Morph,
    Locked,
    Unlock,
    Explode,
}

/// Where the mark sits on the stage.
#[derive(Clone, Copy)]
pub struct HeroLayout {
    pub cx: f32,
    pub cy: f32,
    pub size: f32,
    pub top: f32,
    pub bottom: f32,
}

/// A crisp SVG platform logo currently floating/striking on the hero stage (`p <= 0 || local < 110`).
#[derive(Clone)]
pub struct FloatingLogo {
    pub id: &'static str,
    pub cx: f32,
    pub cy: f32,
    pub size: f32,
    pub hex: u32,
    pub alpha: f32,
    /// Torn bands while the logo lets go, relative to its centre.
    pub slices: Vec<LogoSlice>,
}

/// One torn band of a floating logo: `y` from the logo's centre, `h` tall, shifted `dx`, drawn in `hex`.
#[derive(Clone, Copy)]
pub struct LogoSlice {
    pub y: f32,
    pub h: f32,
    pub dx: f32,
    pub hex: u32,
}

#[derive(Clone, Copy)]
struct Spot {
    x: f32,
    y: f32,
    side: f32,
}

#[derive(Clone, Copy)]
struct Cam {
    yaw: f32,
    pitch: f32,
}

struct Piece {
    logo_idx: usize,
    src: Vec<P2>,
    dst: Vec<P2>,
}

/// Stateful hero simulation, updated each frame and painted onto a GPUI `canvas`.
pub struct HeroState {
    pub mode: HeroMode,
    pub phase: HeroPhase,
    pub tube: u32,
    pub hold_ms: f32,
    pub clock_ms: f32,
    pub phase_start_ms: f32,
    pub cycle: u32,
    pub locked_once: bool,
    spots: [Spot; 5],
    ptr: P2,
    /// Where the pointer asks the camera to go (the camera eases after it).
    want: P2,
    /// The camera drift's own clock: it runs only while the hero is not settled.
    drift_ms: f32,
    cams: VecDeque<Cam>,
    idle_rng: Rng,
    idle_at_ms: f32,
    idle_kind: u8,
    idle_bar: usize,
    in_segs: Vec<Vec<Seg>>,
    copy_segs: [Vec<Seg>; 3],
    pieces: Vec<Piece>,
    centred_bars: [[P2; 4]; 3],
}

impl HeroState {
    pub fn new(mode: HeroMode, tube: u32, hold_ms: f32, reduced_motion: bool) -> Self {
        let centred_bars = BARS.map(|b| b.pts.map(|[x, y]| [x - 60.0, y - 60.0]));
        let pieces = build_pieces(&centred_bars);
        let phase = if mode == HeroMode::Locked || reduced_motion {
            HeroPhase::Locked
        } else {
            HeroPhase::In
        };
        let phase_start_ms = if phase == HeroPhase::Locked {
            -100_000.0
        } else {
            0.0
        };
        let in_segs = (0..LOGOS.len())
            .map(|i| strike_segs(&format!("logo{i}"), 0.8))
            .collect();
        let copy_segs = [
            strike_segs("copy1", 0.7),
            strike_segs("copy2", 0.7),
            strike_segs("copy3", 0.7),
        ];
        Self {
            mode,
            phase,
            tube,
            hold_ms,
            clock_ms: 0.0,
            phase_start_ms,
            cycle: 0,
            locked_once: phase == HeroPhase::Locked,
            spots: place_spots(0),
            ptr: [0.0, 0.0],
            want: [0.0, 0.0],
            drift_ms: 0.0,
            cams: VecDeque::with_capacity(16),
            idle_rng: Rng::seeded("idle"),
            idle_at_ms: 102_500.0,
            idle_kind: 0,
            idle_bar: 0,
            in_segs,
            copy_segs,
            pieces,
            centred_bars,
        }
    }

    /// Jump straight to the locked mark (when the visitor starts scrolling early).
    pub fn skip(&mut self) -> bool {
        if self.cycle == 0 && matches!(self.phase, HeroPhase::In | HeroPhase::Morph) {
            self.phase = HeroPhase::Locked;
            self.phase_start_ms = self.clock_ms;
            if !self.locked_once {
                self.locked_once = true;
                return true;
            }
        }
        false
    }

    /// Advance the hero clock by `dt_ms`. Returns `true` on the frame the mark first locks.
    pub fn tick(
        &mut self,
        dt_ms: f32,
        want_ptr: P2,
        scroll_progress: f32,
        stage_w: f32,
        reduced_motion: bool,
    ) -> bool {
        let mut just_locked = false;
        self.clock_ms += dt_ms;
        let t = self.clock_ms - self.phase_start_ms;
        match self.phase {
            HeroPhase::In if t >= IN_MS => {
                self.phase = HeroPhase::Morph;
                self.phase_start_ms = self.clock_ms;
            }
            HeroPhase::Hold if t >= HOLD_MS => {
                self.phase = HeroPhase::Morph;
                self.phase_start_ms = self.clock_ms;
            }
            HeroPhase::Morph if t >= MORPH_MS => {
                self.phase = HeroPhase::Locked;
                self.phase_start_ms = self.clock_ms;
                self.idle_at_ms = 2600.0 + self.idle_rng.next_f32() * 3000.0;
                if !self.locked_once {
                    self.locked_once = true;
                    just_locked = true;
                }
            }
            HeroPhase::Locked if self.hold_ms > 0.0 && t >= self.hold_ms => {
                self.phase = HeroPhase::Unlock;
                self.phase_start_ms = self.clock_ms;
            }
            HeroPhase::Unlock if t >= UNLOCK_MS => {
                self.cycle += 1;
                self.spots = place_spots(self.cycle);
                self.phase = HeroPhase::Explode;
                self.phase_start_ms = self.clock_ms;
            }
            HeroPhase::Explode if t >= MORPH_MS => {
                self.phase = HeroPhase::Hold;
                self.phase_start_ms = self.clock_ms;
            }
            _ => {}
        }

        let sp = if reduced_motion {
            0.0
        } else {
            scroll_progress.clamp(0.0, 1.5)
        };
        let target = if reduced_motion { [0.0, 0.0] } else { want_ptr };
        self.want = target;
        self.ptr[0] += (target[0] - self.ptr[0]) * 0.07;
        self.ptr[1] += (target[1] - self.ptr[1]) * 0.07;
        // The camera's drift stops once nothing else moves, so a settled hero asks for no frames.
        if !self.calm() {
            self.drift_ms += dt_ms.min(50.0);
        }

        let t_now = self.clock_ms - self.phase_start_ms;
        let turn = match self.phase {
            HeroPhase::Locked => ease_in_out(t_now / SWING_MS),
            HeroPhase::Unlock => 1.0 - ease_in_out(t_now / UNLOCK_MS),
            _ => 0.0,
        };
        let drift = if reduced_motion {
            0.0
        } else {
            (self.drift_ms / 2300.0).sin() * 0.04
        };
        let base_yaw = if stage_w < 700.0 { -0.34 } else { -0.44 };
        let cam = Cam {
            yaw: turn * base_yaw + self.ptr[0] * 0.17 + drift - sp * 0.3 * turn,
            pitch: turn * 0.12 - self.ptr[1] * 0.11 + drift * 0.4,
        };
        self.cams.push_back(cam);
        if self.cams.len() > 14 {
            self.cams.pop_front();
        }

        if self.phase == HeroPhase::Locked
            && !reduced_motion
            && t_now > self.idle_at_ms + IDLE_EVENT_MS
        {
            self.idle_at_ms = t_now + 3500.0 + self.idle_rng.next_f32() * 4500.0;
            self.idle_kind ^= 1;
            self.idle_bar = (self.idle_rng.next_f32() * 3.0) as usize % 3;
        }

        just_locked
    }

    /// Whether nothing on the stage moves: the mark locked, swung round, its copies lit, the camera still and no
    /// idle twitch or tear showing. Then the page asks for no frames until [`HeroState::wake_in`].
    pub fn settled(&self) -> bool {
        let still = |c: &Cam, d: &Cam| (c.yaw - d.yaw).abs() + (c.pitch - d.pitch).abs() < 1e-4;
        let cams_still = match (self.cams.front(), self.cams.back()) {
            (Some(a), Some(b)) => still(a, b) && self.cams.len() >= 13,
            _ => false,
        };
        self.calm() && cams_still
    }

    /// Settled but for the camera's echo history catching up: the drift stops here, so the camera can come to rest.
    fn calm(&self) -> bool {
        let t = self.clock_ms - self.phase_start_ms;
        let since = t - self.idle_at_ms;
        self.phase == HeroPhase::Locked
            && t >= SETTLE_MS
            && !(0.0..IDLE_EVENT_MS).contains(&since)
            && (self.want[0] - self.ptr[0]).abs() + (self.want[1] - self.ptr[1]).abs() < 1e-3
    }

    /// How long a settled hero can sleep before something happens: the next idle event or the end of the hold.
    pub fn wake_in(&self, reduced_motion: bool) -> Option<f32> {
        let t = self.clock_ms - self.phase_start_ms;
        let idle = (!reduced_motion && self.phase == HeroPhase::Locked)
            .then(|| (self.idle_at_ms - t).max(0.0));
        let hold = (self.phase == HeroPhase::Locked && self.hold_ms > 0.0)
            .then(|| (self.hold_ms - t).max(0.0));
        match (idle, hold) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// Immediately trigger the unlock → explode flyaway animation from the locked mark.
    pub fn trigger_flyaway(&mut self) {
        if self.phase == HeroPhase::Locked {
            self.phase = HeroPhase::Unlock;
            self.phase_start_ms = self.clock_ms;
        }
    }

    /// Projected crisp SVG logos currently visible at rest/striking/holding on the hero stage.
    pub fn floating_logos(
        &self,
        w: f32,
        h: f32,
        layout: HeroLayout,
        scroll_progress: f32,
        reduced_motion: bool,
    ) -> Vec<FloatingLogo> {
        if matches!(self.phase, HeroPhase::Locked | HeroPhase::Unlock) || w < 1.0 || h < 1.0 {
            return Vec::new();
        }
        let t = self.clock_ms - self.phase_start_ms;
        let k = layout.size / 500.0;
        let d = layout.size * 3.0;
        let sp = if reduced_motion {
            0.0
        } else {
            scroll_progress.clamp(0.0, 1.5)
        };
        let ox = layout.cx;
        let oy = layout.cy + sp * h * 0.3;
        let cam = self.cams.back().copied().unwrap_or(Cam {
            yaw: 0.0,
            pitch: 0.0,
        });
        let wide = self.cycle == 0;
        let logo_size = (w.min(h) * 0.16).clamp(56.0, 136.0);
        let mid_y = (layout.top + h - layout.bottom) / 2.0;
        let half_h = (h - layout.top - layout.bottom) / 2.0;

        let mut out = Vec::with_capacity(LOGOS.len());
        for i in (0..LOGOS.len()).rev() {
            let local = match self.phase {
                HeroPhase::Morph => t - i as f32 * GAP_MS,
                HeroPhase::Explode => MORPH_MS - t - i as f32 * GAP_MS,
                _ => -1.0,
            };
            let p = match self.phase {
                HeroPhase::Morph => ease_in_out((t - i as f32 * GAP_MS) / MOVE_MS),
                HeroPhase::Explode => {
                    1.0 - ease_in_out((t - (LOGOS.len() - 1 - i) as f32 * GAP_MS) / MOVE_MS)
                }
                _ => 0.0,
            };
            if !(p <= 0.0 || (0.0..110.0).contains(&local)) {
                continue;
            }
            let ms = t - 120.0 - i as f32 * 110.0;
            let lit = if self.phase == HeroPhase::In {
                level_at(&self.in_segs[i], ms)
            } else {
                1.0
            };
            if lit <= 0.001 {
                continue;
            }
            let sp_slot = self.spots[i];
            let hx = if wide {
                w / 2.0 + sp_slot.x * (w / 2.0 - logo_size * 0.7)
            } else {
                (layout.cx + sp_slot.x * layout.size * 1.05)
                    .clamp(logo_size * 0.7, w - logo_size * 0.7)
            } - layout.cx;
            let hy = if wide {
                mid_y + sp_slot.y * (half_h - logo_size * 0.7)
            } else {
                (layout.cy + sp_slot.y * layout.size * 0.8).clamp(
                    layout.top + logo_size * 0.7,
                    h - layout.bottom - logo_size * 0.7,
                )
            } - layout.cy;
            let hz = LOGO_Z[i] * k;

            let cy = cam.yaw.cos();
            let sy = cam.yaw.sin();
            let cp = cam.pitch.cos();
            let sn = cam.pitch.sin();
            let x1 = hx * cy + hz * sy;
            let z1 = -hx * sy + hz * cy;
            let y1 = hy * cp - z1 * sn;
            let z2 = hy * sn + z1 * cp;
            let f = d / (d - z2).max(1.0);
            let near = LOGOS[i].bar;
            let hex = if self.phase == HeroPhase::In && ms < total_ms(&self.in_segs[i]) {
                self.tube
            } else {
                VALUES[near]
            };
            // Letting go: two bands tear sideways, the first in the tube colour (hard cuts every 40 ms).
            let size = (logo_size * f).clamp(24.0, 220.0);
            let slices = match (0.0..110.0).contains(&local) {
                true => {
                    let mut r = Rng::seeded(&format!("let{i}{}", (local / 40.0).floor() as i32));
                    (0..2)
                        .map(|n| {
                            let y = -size / 2.0 + r.next_f32() * size * 0.8;
                            let h = size * (0.08 + r.next_f32() * 0.14);
                            let dx = (r.next_f32() - 0.5) * size * 0.7;
                            LogoSlice {
                                y,
                                h,
                                dx,
                                hex: if n == 0 { self.tube } else { VALUES[near] },
                            }
                        })
                        .collect()
                }
                false => Vec::new(),
            };
            out.push(FloatingLogo {
                id: LOGOS[i].id,
                cx: ox + x1 * f,
                cy: oy + y1 * f,
                size,
                hex,
                alpha: lit,
                slices,
            });
        }
        out
    }

    /// Paint the current hero frame into `stage_bounds`. Returns projected `Z-*` depth labels
    /// to paint right after (so text painting can borrow `&mut App` cleanly).
    pub fn paint(
        &self,
        window: &mut Window,
        stage_bounds: Bounds<Pixels>,
        layout: HeroLayout,
        scroll_progress: f32,
        depth_gap: f32,
        reduced_motion: bool,
    ) -> Vec<(Point<Pixels>, SharedString, f32, f32)> {
        let mut z_labels = Vec::new();
        let w = f32::from(stage_bounds.size.width);
        let h = f32::from(stage_bounds.size.height);
        if w < 1.0 || h < 1.0 {
            return z_labels;
        }
        let origin_x = f32::from(stage_bounds.origin.x);
        let origin_y = f32::from(stage_bounds.origin.y);
        let t = self.clock_ms - self.phase_start_ms;
        let s = layout.size / 120.0;
        let k = layout.size / 500.0;
        let d = layout.size * 3.0;
        let sp = if reduced_motion {
            0.0
        } else {
            scroll_progress.clamp(0.0, 1.5)
        };
        let ox = origin_x + layout.cx;
        let oy = origin_y + layout.cy + sp * h * 0.3;

        let cam = self.cams.back().copied().unwrap_or(Cam {
            yaw: 0.0,
            pitch: 0.0,
        });

        let project = |x: f32, y: f32, z: f32, c: Cam| -> Point<Pixels> {
            let cy = c.yaw.cos();
            let sy = c.yaw.sin();
            let cp = c.pitch.cos();
            let sn = c.pitch.sin();
            let x1 = x * cy + z * sy;
            let z1 = -x * sy + z * cy;
            let y1 = y * cp - z1 * sn;
            let z2 = y * sn + z1 * cp;
            let f = d / (d - z2).max(1.0);
            point(px(ox + x1 * f), px(oy + y1 * f))
        };

        if matches!(self.phase, HeroPhase::Locked | HeroPhase::Unlock) {
            let pop = if self.phase == HeroPhase::Locked && t < 140.0 {
                0.92 + 0.08 * ease_out(t / 140.0)
            } else {
                1.0
            };
            let gap = depth_gap * k * (1.0 + sp * 0.8);
            let bar_pts = |b: usize, z: f32, c: Cam, scale: f32| -> [Point<Pixels>; 4] {
                self.centred_bars[b].map(|[x, y]| project(x * s * scale, y * s * scale, z, c))
            };

            // Outlined copies behind the mark at Z-160, Z-320, Z-480.
            for n in (1..=3).rev() {
                let lit = if self.phase == HeroPhase::Unlock {
                    if t < 70.0 * n as f32 { DIM } else { 0.0 }
                } else {
                    level_at(&self.copy_segs[n - 1], t - 320.0 - n as f32 * 170.0)
                };
                if lit <= 0.001 {
                    continue;
                }
                let hex = if n == 1 { VALUES[2] } else { VALUES[3] };
                let stroke = colour_alpha(hex, lit);
                let lw = (1.6 * k).max(1.0);
                for b in (0..3).rev() {
                    let pts = bar_pts(b, -gap * n as f32, cam, 1.0);
                    paint_poly_stroke(window, &pts, lw, stroke);
                }
                if layout.size > 220.0 {
                    let at = project(
                        self.centred_bars[0][0][0] * s,
                        self.centred_bars[0][0][1] * s + 8.0 + n as f32 * 16.0,
                        -gap * n as f32,
                        cam,
                    );
                    let font_px = if layout.size > 320.0 { 13.0 } else { 11.0 };
                    let text: SharedString =
                        format!("Z-{}", ((gap * n as f32) / k.max(0.01)).round() as i32).into();
                    z_labels.push((at, text, font_px, lit));
                }
            }

            // Camera-lag echoes behind the mark.
            for (e, back) in [12usize, 6usize].iter().enumerate() {
                if self.cams.len() > *back {
                    let old = self.cams[self.cams.len() - 1 - *back];
                    if (old.yaw - cam.yaw).abs() + (old.pitch - cam.pitch).abs() >= 0.006 {
                        let fill_c = colour(VALUES[if e == 1 { 2 } else { 3 }]);
                        for b in (0..3).rev() {
                            let pts = bar_pts(b, 0.0, old, pop);
                            paint_poly(window, &pts, fill_c);
                        }
                    }
                }
            }

            let since = t - self.idle_at_ms;
            let paint_mark_bars = |window: &mut Window, dx: f32| {
                for b in (0..3).rev() {
                    let alpha = if self.phase == HeroPhase::Locked
                        && self.idle_kind == 1
                        && b == self.idle_bar
                        && since >= 0.0
                    {
                        level_at(TWITCH_SEGS, since)
                    } else {
                        1.0
                    };
                    if alpha <= 0.001 {
                        continue;
                    }
                    let mut pts = bar_pts(b, 0.0, cam, pop);
                    if dx != 0.0 {
                        for p in &mut pts {
                            p.x += px(dx);
                        }
                    }
                    paint_poly(window, &pts, colour_alpha(VALUES[BARS[b].value], alpha));
                }
            };

            paint_mark_bars(window, 0.0);

            // Glitch slice bands on impact or idle tear.
            let tearing = self.phase == HeroPhase::Locked
                && !reduced_motion
                && (t < 170.0 || (self.idle_kind == 0 && (0.0..160.0).contains(&since)));
            if tearing {
                let mut r = Rng::seeded(&format!("slice{}", (t / 45.0).floor() as i32));
                for _ in 0..2 {
                    let y = oy - layout.size * 0.45 + r.next_f32() * layout.size * 0.8;
                    let bh = layout.size * (0.04 + r.next_f32() * 0.1);
                    let dx = (r.next_f32() - 0.5) * layout.size * 0.24;
                    let slice_bounds = bounds(point(px(origin_x), px(y)), size(px(w), px(bh)));
                    window.with_content_mask(
                        Some(ContentMask {
                            bounds: slice_bounds,
                        }),
                        |window| {
                            window.paint_quad(fill(slice_bounds, colour(BLACK)));
                            paint_mark_bars(window, dx);
                        },
                    );
                }
            }

            // Two thin tube-coloured impact bands for two frames on intro lock.
            if self.phase == HeroPhase::Locked
                && !reduced_motion
                && t < 90.0
                && self.mode == HeroMode::Intro
            {
                let suffix = if t < 45.0 { "a" } else { "b" };
                let mut r = Rng::seeded(&format!("tear{}{suffix}", self.cycle));
                let band_col = colour(self.tube);
                for _ in 0..2 {
                    let y = oy + (r.next_f32() - 0.5) * layout.size * 1.1;
                    let bh = 2.0 + r.next_f32() * 7.0;
                    window.paint_quad(fill(
                        bounds(point(px(origin_x), px(y)), size(px(w), px(bh))),
                        band_col,
                    ));
                }
            }
        } else {
            // In / Hold / Morph / Explode: logos floating at depth and morphing into the bars.
            let wide = self.cycle == 0;
            let logo_size = (w.min(h) * 0.16).clamp(56.0, 140.0);
            let ls = logo_size / 24.0;
            let mid_y = (layout.top + h - layout.bottom) / 2.0;
            let half_h = (h - layout.top - layout.bottom) / 2.0;

            let home: [[f32; 3]; 5] = std::array::from_fn(|i| {
                let sp_slot = self.spots[i];
                let x = if wide {
                    w / 2.0 + sp_slot.x * (w / 2.0 - logo_size * 0.7)
                } else {
                    (layout.cx + sp_slot.x * layout.size * 1.05)
                        .clamp(logo_size * 0.7, w - logo_size * 0.7)
                };
                let y = if wide {
                    mid_y + sp_slot.y * (half_h - logo_size * 0.7)
                } else {
                    (layout.cy + sp_slot.y * layout.size * 0.8).clamp(
                        layout.top + logo_size * 0.7,
                        h - layout.bottom - logo_size * 0.7,
                    )
                };
                [x - layout.cx, y - layout.cy, LOGO_Z[i] * k]
            });

            let prog = |i: usize, at: f32| -> f32 {
                match self.phase {
                    HeroPhase::Morph => ease_in_out((at - i as f32 * GAP_MS) / MOVE_MS),
                    HeroPhase::Explode => {
                        1.0 - ease_in_out((at - (LOGOS.len() - 1 - i) as f32 * GAP_MS) / MOVE_MS)
                    }
                    _ => 0.0,
                }
            };

            let morph_pts = |pc: &Piece, p: f32| -> Vec<Point<Pixels>> {
                let [hx, hy, hz] = home[pc.logo_idx];
                let dist = hx.hypot(hy);
                let arc =
                    (std::f32::consts::PI * p).sin() * dist * 0.2 * self.spots[pc.logo_idx].side;
                let len = dist.max(1.0);
                let ax = (-hy / len) * arc;
                let ay = (hx / len) * arc;
                pc.src
                    .iter()
                    .zip(pc.dst.iter())
                    .map(|(a, dst)| {
                        let x = (a[0] * ls + hx) * (1.0 - p) + dst[0] * s * p + ax;
                        let y = (a[1] * ls + hy) * (1.0 - p) + dst[1] * s * p + ay;
                        let z = hz * (1.0 - p);
                        project(x, y, z, cam)
                    })
                    .collect()
            };

            for i in (0..LOGOS.len()).rev() {
                let bar = LOGOS[i].bar;
                let near = bar;
                let far = BARS[bar].value;
                let local = match self.phase {
                    HeroPhase::Morph => t - i as f32 * GAP_MS,
                    HeroPhase::Explode => MORPH_MS - t - i as f32 * GAP_MS,
                    _ => -1.0,
                };
                let p = prog(i, t);

                if p <= 0.0 || (0.0..110.0).contains(&local) {
                    // Rendered as crisp high-resolution GPUI SVGs via `floating_logos()`.
                    continue;
                }

                // In flight: two darker echoes behind, then the smooth-curved morphing shape itself.
                let value = if p < 0.5 { near } else { far };
                for (lag, step) in [(120.0_f32, 2usize), (60.0_f32, 1usize)] {
                    let q = prog(i, t - lag);
                    if (q - p).abs() < 0.004 {
                        continue;
                    }
                    let echo_col = colour(VALUES[(value + step).min(4)]);
                    for pc in self.pieces.iter().filter(|pc| pc.logo_idx == i) {
                        let pts = morph_pts(pc, q);
                        paint_poly_smooth(window, &pts, echo_col);
                    }
                }
                let main_col = colour(VALUES[value]);
                for pc in self.pieces.iter().filter(|pc| pc.logo_idx == i) {
                    let pts = morph_pts(pc, p);
                    paint_poly_smooth(window, &pts, main_col);
                }
            }
        }
        z_labels
    }
}

/// Paint projected `Z-160`/`Z-320`/`Z-480` depth labels returned by [`HeroState::paint`].
pub fn paint_z_labels(
    window: &mut Window,
    cx: &mut App,
    labels: &[(Point<Pixels>, SharedString, f32, f32)],
) {
    for (at, text, font_px, lit) in labels {
        crate::ui::paint_label(
            window,
            cx,
            *at,
            text.clone(),
            (*font_px, FontWeight::MEDIUM),
            VALUES[2],
            *lit,
        );
    }
}

use crate::fx::ease as ease_in_out;

/// The lock pop's ease-out, as the design's canvas code: `1 - (1 - x)³`.
fn ease_out(x: f32) -> f32 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3)
}

fn mix(a: P2, b: P2, t: f32) -> P2 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

fn ring_of(q: [P2; 4], n: usize) -> Vec<P2> {
    let lens: [f32; 4] = std::array::from_fn(|i| {
        let a = q[i];
        let b = q[(i + 1) % 4];
        (b[0] - a[0]).hypot(b[1] - a[1])
    });
    let sum: f32 = lens.iter().sum();
    let mut cnt: [usize; 4] = lens.map(|l| ((n as f32 * l) / sum).round().max(1.0) as usize);
    let total_cnt: usize = cnt.iter().sum();
    let max_idx = lens
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(i, _)| i)
        .unwrap_or(0);
    if total_cnt < n {
        cnt[max_idx] += n - total_cnt;
    } else if total_cnt > n {
        cnt[max_idx] = cnt[max_idx].saturating_sub(total_cnt - n).max(1);
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..4 {
        let a = q[i];
        let b = q[(i + 1) % 4];
        for k in 0..cnt[i] {
            out.push(mix(a, b, k as f32 / cnt[i] as f32));
        }
    }
    out
}

fn align_ring(src: &[P2], dst: &[P2]) -> Vec<P2> {
    let area = |p: &[P2]| -> f32 {
        let n = p.len();
        (0..n)
            .map(|i| p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1])
            .sum()
    };
    let mut s = src.to_vec();
    if area(&s) * area(dst) < 0.0 {
        s.reverse();
    }
    let norm = |p: &[P2]| -> Vec<P2> {
        let mut x0 = f32::INFINITY;
        let mut x1 = f32::NEG_INFINITY;
        let mut y0 = f32::INFINITY;
        let mut y1 = f32::NEG_INFINITY;
        for &[x, y] in p {
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
        }
        let k = 1.0 / (x1 - x0).max(y1 - y0).max(1e-5);
        p.iter()
            .map(|&[x, y]| [(x - (x0 + x1) / 2.0) * k, (y - (y0 + y1) / 2.0) * k])
            .collect()
    };
    let a = norm(&s);
    let b = norm(dst);
    let n = s.len().min(dst.len());
    let mut best = 0;
    let mut least = f32::INFINITY;
    for k in 0..n {
        let mut d = 0.0;
        for i in 0..n {
            let p = a[(i + k) % n];
            let q = b[i];
            d += (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2);
        }
        if d < least {
            least = d;
            best = k;
        }
    }
    (0..n).map(|i| s[(i + best) % n]).collect()
}

fn build_pieces(centred_bars: &[[P2; 4]; 3]) -> Vec<Piece> {
    let mut out = Vec::new();
    for (li, logo) in LOGOS.iter().enumerate() {
        let ring_count = logo.rings.len();
        for (ri, ring) in logo.rings.iter().enumerate() {
            let src: Vec<P2> = ring.iter().map(|&[x, y]| [x - 12.0, y - 12.0]).collect();
            let mut q = centred_bars[logo.bar];
            if logo.stack {
                let k = ring_count as f32;
                let t1 = 1.0 - ri as f32 / k;
                let t0 = 1.0 - (ri + 1) as f32 / k;
                q = [
                    mix(q[0], q[3], t0),
                    mix(q[1], q[2], t0),
                    mix(q[1], q[2], t1),
                    mix(q[0], q[3], t1),
                ];
            }
            let dst = ring_of(q, src.len());
            let aligned = align_ring(&src, &dst);
            out.push(Piece {
                logo_idx: li,
                src: aligned,
                dst,
            });
        }
    }
    out
}

fn place_spots(cycle: u32) -> [Spot; 5] {
    let mut r = Rng::seeded(&format!("cycle{cycle}"));
    let mut order: [usize; 5] = [0, 1, 2, 3, 4];
    // Fisher-Yates shuffle with seeded PRNG.
    for i in (1..5).rev() {
        let j = (r.next_f32() * (i + 1) as f32) as usize % (i + 1);
        order.swap(i, j);
    }
    std::array::from_fn(|i| {
        let slot = SLOTS[order[i]];
        Spot {
            x: slot[0] + (r.next_f32() - 0.5) * 0.12,
            y: slot[1] + (r.next_f32() - 0.5) * 0.12,
            side: if r.next_f32() < 0.5 { -1.0 } else { 1.0 },
        }
    })
}
