//! The tube engine: every lit element strikes through hard cuts between off (0),
//! dim (`DIM`), and on (1). Seeded with Mulberry32 so each tube flickers identically.

/// Dim state while a gas tube warms up.
pub const DIM: f32 = 0.28;

/// A hard-cut step: `(opacity_level, duration_ms)`.
pub type Seg = (f32, f32);

/// Mulberry32 PRNG matching `flicker.ts`'s `rng()`.
#[derive(Clone, Copy)]
pub struct Rng {
    state: i32,
}

impl Rng {
    /// Seed from a string, matching `[...seed].reduce((a, c) => (a * 31 + c.charCodeAt(0)) | 0, 7)`.
    pub fn seeded(seed: &str) -> Self {
        let mut s: i32 = 7;
        for ch in seed.encode_utf16() {
            s = s.wrapping_mul(31).wrapping_add(i32::from(ch));
        }
        Self { state: s }
    }

    /// Next float in `[0, 1)`.
    pub fn next_f32(&mut self) -> f32 {
        self.state = self.state.wrapping_add(0x6d2b_79f5_u32 as i32);
        let s = self.state as u32;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        ((t ^ (t >> 14)) as f64 / 4_294_967_296.0) as f32
    }
}

/// Full strike sequence: blinks, dim warm-up, then steady (500–1100 ms at tempo 1).
pub fn strike_segs(seed: &str, tempo: f32) -> Vec<Seg> {
    let mut r = Rng::seeded(seed);
    let mut segs = vec![(0.0, 20.0 + r.next_f32() * 60.0)];
    let count = ((2.0 + (r.next_f32() * 3.0).floor()) * tempo).round() as usize;
    let n = count.max(if tempo < 0.3 { 0 } else { 1 });
    for _ in 0..n {
        let level = if r.next_f32() < 0.55 { 1.0 } else { DIM };
        segs.push((level, 25.0 + r.next_f32() * 70.0));
        segs.push((0.0, 35.0 + r.next_f32() * 130.0));
    }
    segs.push((DIM, 90.0 + r.next_f32() * 180.0));
    segs.push((0.0, 25.0 + r.next_f32() * 45.0));
    if tempo > 0.6 && r.next_f32() < 0.5 {
        segs.push((1.0, 40.0 + r.next_f32() * 40.0));
        segs.push((DIM, 30.0 + r.next_f32() * 50.0));
    }
    for seg in &mut segs {
        seg.1 *= tempo;
    }
    segs
}

/// A tube dying for a moment and catching again (~300 ms).
pub fn twitch_segs(seed: &str) -> Vec<Seg> {
    let mut r = Rng::seeded(seed);
    let mut segs = vec![
        (0.0, 30.0 + r.next_f32() * 40.0),
        (1.0, 20.0 + r.next_f32() * 30.0),
        (0.0, 40.0 + r.next_f32() * 60.0),
    ];
    if r.next_f32() < 0.6 {
        segs.push((DIM, 60.0 + r.next_f32() * 90.0));
        segs.push((0.0, 20.0 + r.next_f32() * 30.0));
    }
    segs
}

/// Light strike for everyday UI (hover, tabs, dropdown rows): 180 ms.
pub const BLINK_SEGS: &[Seg] = &[
    (0.0, 20.0),
    (1.0, 35.0),
    (0.0, 40.0),
    (DIM, 40.0),
    (1.0, 45.0),
];

/// Tube switching off: cut to dim, then dark (140 ms).
pub const CUT_SEGS: &[Seg] = &[(1.0, 49.0), (DIM, 49.0), (0.0, 42.0)];

/// Quick restrike (400 ms).
pub const RESTRIKE_SEGS: &[Seg] = &[
    (1.0, 30.0),
    (0.0, 50.0),
    (1.0, 40.0),
    (DIM, 60.0),
    (1.0, 220.0),
];

/// Total duration in ms of a segment list.
pub fn total_ms(segs: &[Seg]) -> f32 {
    segs.iter().map(|s| s.1).sum()
}

/// Tube level `ms` into a sequence: `0.0` before start, `1.0` once finished.
pub fn level_at(segs: &[Seg], mut ms: f32) -> f32 {
    if ms < 0.0 {
        return 0.0;
    }
    for &(level, dur) in segs {
        if ms < dur {
            return level;
        }
        ms -= dur;
    }
    1.0
}

/// Like `level_at`, but stays at `0.0` once finished (for `cut`).
pub fn cut_level_at(segs: &[Seg], mut ms: f32) -> f32 {
    if ms < 0.0 {
        return 1.0;
    }
    for &(level, dur) in segs {
        if ms < dur {
            return level;
        }
        ms -= dur;
    }
    0.0
}

/// Scroll-driven tempo: normal reading keeps 1.0, fast scrolling shortens toward 0.15.
pub fn tempo_for(speed_px_per_ms: f32) -> f32 {
    const FLOOR: f32 = 0.15;
    (1.0 / (1.0 + (speed_px_per_ms - 0.3).max(0.0) * 2.0)).clamp(FLOOR, 1.0)
}

/// Active tube animation state for a UI element or wordmark letter.
#[derive(Clone)]
pub struct TubeState {
    pub segs: Vec<Seg>,
    pub start_ms: f32,
    pub tint: bool,
    pub ends_off: bool,
}

impl TubeState {
    /// Start a strike at `now_ms + delay_ms`.
    pub fn strike(seed: &str, now_ms: f32, delay_ms: f32, tempo: f32, tint: bool) -> Self {
        Self {
            segs: strike_segs(seed, tempo),
            start_ms: now_ms + delay_ms,
            tint,
            ends_off: false,
        }
    }

    /// Start a twitch at `now_ms`.
    pub fn twitch(seed: &str, now_ms: f32) -> Self {
        Self {
            segs: twitch_segs(seed),
            start_ms: now_ms,
            tint: false,
            ends_off: false,
        }
    }

    /// Start a quick blink at `now_ms + delay_ms`.
    pub fn blink(now_ms: f32, delay_ms: f32) -> Self {
        Self {
            segs: BLINK_SEGS.to_vec(),
            start_ms: now_ms + delay_ms,
            tint: false,
            ends_off: false,
        }
    }

    /// Switch the tube off at `now_ms`.
    pub fn cut(now_ms: f32) -> Self {
        Self {
            segs: CUT_SEGS.to_vec(),
            start_ms: now_ms,
            tint: false,
            ends_off: true,
        }
    }

    /// Restrike at `now_ms`.
    pub fn restrike(now_ms: f32) -> Self {
        Self {
            segs: RESTRIKE_SEGS.to_vec(),
            start_ms: now_ms,
            tint: false,
            ends_off: false,
        }
    }

    /// `(opacity, is_tinted)` at `now_ms`.
    pub fn eval(&self, now_ms: f32) -> (f32, bool) {
        let elapsed = now_ms - self.start_ms;
        let total = total_ms(&self.segs);
        let level = if self.ends_off {
            cut_level_at(&self.segs, elapsed)
        } else {
            level_at(&self.segs, elapsed)
        };
        let tinted = self.tint && elapsed >= 0.0 && elapsed < total;
        (level, tinted)
    }

    /// Whether the sequence has completed at `now_ms`.
    pub fn is_done(&self, now_ms: f32) -> bool {
        now_ms - self.start_ms >= total_ms(&self.segs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_at_table() {
        let segs = [(0.0, 20.0), (DIM, 30.0), (1.0, 40.0)];
        let cases = [
            ("before start", -5.0, 0.0),
            ("first seg", 10.0, 0.0),
            ("second seg", 25.0, DIM),
            ("third seg", 60.0, 1.0),
            ("after end", 200.0, 1.0),
        ];
        for (name, ms, want) in cases {
            assert!((level_at(&segs, ms) - want).abs() < 1e-6, "{name}");
        }
    }

    #[test]
    fn tempo_table() {
        let cases = [
            ("still", 0.0, 1.0),
            ("slow", 0.3, 1.0),
            ("medium", 0.8, 0.5),
            ("very fast", 100.0, 0.15),
        ];
        for (name, speed, want) in cases {
            assert!((tempo_for(speed) - want).abs() < 1e-5, "{name}");
        }
    }
}
