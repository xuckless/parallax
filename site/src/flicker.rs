//! The tube engine: every lit element strikes through hard cuts between off (0),
//! dim (`DIM`), and on (1). Seeded with Mulberry32 so each tube flickers identically.
//! With reduced motion strikes become plain fades and twitches are off, as in the design.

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

/// Tube level `ms` into a sequence: `0.0` before start, `1.0` once finished (`levelAt`).
pub fn level_at(segs: &[Seg], ms: f32) -> f32 {
    hold_at(segs, ms, 0.0, 1.0)
}

/// Level `ms` into hard cuts: `before` until they start, `after` once they end.
fn hold_at(segs: &[Seg], mut ms: f32, before: f32, after: f32) -> f32 {
    if ms < 0.0 {
        return before;
    }
    for &(level, dur) in segs {
        if ms < dur {
            return level;
        }
        ms -= dur;
    }
    after
}

/// Scroll-driven tempo: normal reading keeps 1.0, fast scrolling shortens toward 0.15.
pub fn tempo_for(speed_px_per_ms: f32) -> f32 {
    const FLOOR: f32 = 0.15;
    (1.0 / (1.0 + (speed_px_per_ms - 0.3).max(0.0) * 2.0)).clamp(FLOOR, 1.0)
}

/// How a tube's level moves: hard cuts (the brand), or a plain fade (reduced motion).
#[derive(Clone, Debug, PartialEq)]
pub enum Wave {
    /// Hard cuts; `before` until the first starts, `after` once the last ends.
    Cuts {
        segs: Vec<Seg>,
        before: f32,
        after: f32,
    },
    /// Linear `from` → `to` over `ms`.
    Fade { from: f32, to: f32, ms: f32 },
}

/// One tube: its wave, when it starts, and whether it strikes in the tube colour.
#[derive(Clone, Debug, PartialEq)]
pub struct TubeState {
    pub wave: Wave,
    pub start_ms: f32,
    pub tint: bool,
}

impl TubeState {
    fn cuts(segs: Vec<Seg>, start_ms: f32, (before, after): (f32, f32), tint: bool) -> Self {
        Self {
            wave: Wave::Cuts {
                segs,
                before,
                after,
            },
            start_ms,
            tint,
        }
    }

    fn fade(from: f32, to: f32, ms: f32, start_ms: f32) -> Self {
        Self {
            wave: Wave::Fade { from, to, ms },
            start_ms,
            tint: false,
        }
    }

    /// Steadily on.
    pub fn lit() -> Self {
        Self::fade(1.0, 1.0, 0.0, 0.0)
    }

    /// Off until something strikes it.
    pub fn dark() -> Self {
        Self::fade(0.0, 0.0, 0.0, 0.0)
    }

    /// The full strike at `now_ms + delay_ms`; with reduced motion a 200 ms fade (× tempo), untinted.
    pub fn strike(
        seed: &str,
        now_ms: f32,
        delay_ms: f32,
        tempo: f32,
        tint: bool,
        reduced: bool,
    ) -> Self {
        match reduced {
            true => Self::fade(0.0, 1.0, 200.0 * tempo, now_ms + delay_ms),
            false => Self::cuts(
                strike_segs(seed, tempo),
                now_ms + delay_ms,
                (0.0, 1.0),
                tint,
            ),
        }
    }

    /// A tube dying for a moment and catching again; nothing with reduced motion.
    pub fn twitch(seed: &str, now_ms: f32, reduced: bool) -> Self {
        match reduced {
            true => Self::lit(),
            false => Self::cuts(twitch_segs(seed), now_ms, (1.0, 1.0), false),
        }
    }

    /// The light everyday strike (180 ms); a 120 ms fade with reduced motion.
    pub fn blink(now_ms: f32, delay_ms: f32, reduced: bool) -> Self {
        match reduced {
            true => Self::fade(0.0, 1.0, 120.0, now_ms + delay_ms),
            false => Self::cuts(BLINK_SEGS.to_vec(), now_ms + delay_ms, (1.0, 1.0), false),
        }
    }

    /// Switch the tube off; a 100 ms fade with reduced motion.
    pub fn cut(now_ms: f32, reduced: bool) -> Self {
        match reduced {
            true => Self::fade(1.0, 0.0, 100.0, now_ms),
            false => Self::cuts(CUT_SEGS.to_vec(), now_ms, (1.0, 0.0), false),
        }
    }

    /// A quick restrike that lands on; nothing with reduced motion.
    pub fn restrike(now_ms: f32, reduced: bool) -> Self {
        match reduced {
            true => Self::lit(),
            false => Self::cuts(RESTRIKE_SEGS.to_vec(), now_ms, (1.0, 1.0), false),
        }
    }

    fn duration(&self) -> f32 {
        match &self.wave {
            Wave::Cuts { segs, .. } => total_ms(segs),
            Wave::Fade { ms, .. } => *ms,
        }
    }

    /// `(opacity, is_tinted)` at `now_ms`.
    pub fn eval(&self, now_ms: f32) -> (f32, bool) {
        let t = now_ms - self.start_ms;
        let level = match &self.wave {
            Wave::Cuts {
                segs,
                before,
                after,
            } => hold_at(segs, t, *before, *after),
            Wave::Fade { from, to, ms } => from + (to - from) * (t / ms.max(1e-3)).clamp(0.0, 1.0),
        };
        (level, self.tint && t >= 0.0 && t < self.duration())
    }

    /// Whether the tube still changes at or after `now_ms`.
    pub fn is_running(&self, now_ms: f32) -> bool {
        now_ms - self.start_ms < self.duration()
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
    fn tube_table() {
        let strike = |reduced| TubeState::strike("a", 0.0, 0.0, 1.0, true, reduced);
        let cases = [
            (
                "strike, before its delay",
                TubeState::strike("a", 0.0, 50.0, 1.0, true, false),
                10.0,
                (0.0, false),
            ),
            (
                "strike starts dark and tinted",
                strike(false),
                1.0,
                (0.0, true),
            ),
            (
                "strike lands on, untinted",
                strike(false),
                5000.0,
                (1.0, false),
            ),
            (
                "reduced strike is a fade",
                strike(true),
                100.0,
                (0.5, false),
            ),
            (
                "cut starts on",
                TubeState::cut(0.0, false),
                10.0,
                (1.0, false),
            ),
            (
                "cut ends dark",
                TubeState::cut(0.0, false),
                500.0,
                (0.0, false),
            ),
            (
                "reduced cut is a fade",
                TubeState::cut(0.0, true),
                50.0,
                (0.5, false),
            ),
            (
                "twitch ends on",
                TubeState::twitch("t", 0.0, false),
                5000.0,
                (1.0, false),
            ),
            (
                "reduced twitch stays on",
                TubeState::twitch("t", 0.0, true),
                10.0,
                (1.0, false),
            ),
            (
                "blink, before its delay, stays on",
                TubeState::blink(0.0, 50.0, false),
                10.0,
                (1.0, false),
            ),
            ("dark", TubeState::dark(), 10.0, (0.0, false)),
        ];
        for (name, tube, at, want) in cases {
            let (level, tint) = tube.eval(at);
            assert!(
                (level - want.0).abs() < 1e-4 && tint == want.1,
                "{name}: {level} {tint}"
            );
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
