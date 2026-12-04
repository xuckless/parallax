//! Virtual heavy-inertia scrolling engine (inspired by Lenis `heavyScroll`:
//! `lerp: 0.07`, `wheelMultiplier: 0.8`). Wheel input moves a clamped virtual
//! target and the viewport catches up with weight, driving parallax depth,
//! echo velocity, and scroll-tempo flicker strikes.

use parallax::gpui::{ScrollDelta, px};
use parallax::motion::{Curve, Curves};

/// Base per-60Hz-frame catch-up factor (matching Lenis `lerp: 0.07`).
const LERP_60HZ: f32 = 0.07;

/// Wheel delta multiplier (matching Lenis `wheelMultiplier: 0.8`).
const WHEEL_MULTIPLIER: f32 = 0.8;

/// Logical pixels per line-scroll tick when a wheel sends `ScrollDelta::Lines`.
const LINE_PX: f32 = 28.0;

/// Virtual scroll state: decoupled `target` and damped `current` positions.
#[derive(Clone, Copy, Debug)]
pub struct VirtualScroll {
    /// Current rendered scroll offset in logical px (`0.0..=max_scroll`).
    pub current: f32,
    /// Target scroll offset in logical px (`0.0..=max_scroll`).
    pub target: f32,
    /// Smoothed scroll velocity in logical px/ms (positive = scrolling down).
    pub velocity: f32,
    /// Maximum scroll offset (`(content_height - viewport_height).max(0.0)`).
    pub max_scroll: f32,
    /// Active programmatic smooth scroll (e.g. clicking a nav anchor).
    anim: Option<ProgrammaticScroll>,
}

#[derive(Clone, Copy, Debug)]
struct ProgrammaticScroll {
    from: f32,
    to: f32,
    start_ms: f32,
    dur_ms: f32,
}

impl Default for VirtualScroll {
    fn default() -> Self {
        Self {
            current: 0.0,
            target: 0.0,
            velocity: 0.0,
            max_scroll: 0.0,
            anim: None,
        }
    }
}

impl VirtualScroll {
    /// Update maximum scrollable distance (`(content_h - viewport_h).max(0)`).
    pub fn set_bounds(&mut self, content_h: f32, viewport_h: f32) {
        self.max_scroll = (content_h - viewport_h).max(0.0);
        self.target = self.target.clamp(0.0, self.max_scroll);
        self.current = self.current.clamp(0.0, self.max_scroll);
    }

    /// Apply a GPUI `ScrollDelta` from a mouse wheel or trackpad.
    pub fn on_wheel(&mut self, delta: ScrollDelta, reduced_motion: bool) {
        self.anim = None;
        let dy = match delta {
            ScrollDelta::Pixels(p) => -f32::from(p.y) * WHEEL_MULTIPLIER,
            ScrollDelta::Lines(p) => -p.y * LINE_PX * WHEEL_MULTIPLIER,
        };
        self.target = (self.target + dy).clamp(0.0, self.max_scroll);
        if reduced_motion {
            self.current = self.target;
            self.velocity = 0.0;
        }
    }

    /// Apply a direct pixel drag delta (for touch or scrollbar dragging).
    pub fn scroll_by(&mut self, dy: f32, immediate: bool) {
        self.anim = None;
        self.target = (self.target + dy).clamp(0.0, self.max_scroll);
        if immediate {
            self.current = self.target;
        }
    }

    /// Smoothly glide to `y` over `dur_ms` (used by navbar links and CTAs).
    pub fn scroll_to(&mut self, y: f32, now_ms: f32, dur_ms: f32, reduced_motion: bool) {
        let clamped = y.clamp(0.0, self.max_scroll);
        if reduced_motion || dur_ms <= 1.0 {
            self.anim = None;
            self.target = clamped;
            self.current = clamped;
            self.velocity = 0.0;
            return;
        }
        self.target = clamped;
        self.anim = Some(ProgrammaticScroll {
            from: self.current,
            to: clamped,
            start_ms: now_ms,
            dur_ms,
        });
    }

    /// Advance the virtual scroll simulation by `dt_ms` at `now_ms`.
    pub fn tick(&mut self, dt_ms: f32, now_ms: f32, reduced_motion: bool) {
        let prev = self.current;
        if let Some(a) = self.anim {
            let p = ((now_ms - a.start_ms) / a.dur_ms).clamp(0.0, 1.0);
            let e = Curves::EASE_OUT_CUBIC.transform(p);
            self.current = (a.from + (a.to - a.from) * e).clamp(0.0, self.max_scroll);
            self.target = self.current;
            if p >= 1.0 {
                self.anim = None;
            }
        } else if reduced_motion {
            self.current = self.target;
        } else {
            // Frame-rate-independent exponential damping matching Lenis lerp=0.07 at 60Hz.
            let frames = (dt_ms / 16.6667).clamp(0.1, 4.0);
            let alpha = 1.0 - (1.0 - LERP_60HZ).powf(frames);
            let diff = self.target - self.current;
            if diff.abs() < 0.15 {
                self.current = self.target;
            } else {
                self.current += diff * alpha;
            }
        }

        let inst_v = (self.current - prev) / dt_ms.max(1.0);
        self.velocity += (inst_v - self.velocity) * 0.25;
        if self.velocity.abs() < 0.002 {
            self.velocity = 0.0;
        }
    }

    /// Whether the page stands still: no programmatic glide, caught up with the target, no velocity left.
    pub fn at_rest(&self) -> bool {
        self.anim.is_none() && self.current == self.target && self.velocity == 0.0
    }

    /// Scroll progress in `0.0..=1.0` across the whole document (for the edge indicator).
    pub fn progress(&self) -> f32 {
        if self.max_scroll <= 1.0 {
            0.0
        } else {
            (self.current / self.max_scroll).clamp(0.0, 1.0)
        }
    }

    /// Whether a band `[top, bottom]` is within `margin` px of the current viewport.
    pub fn is_visible(&self, top: f32, bottom: f32, viewport_h: f32, margin: f32) -> bool {
        let v_top = self.current - margin;
        let v_bot = self.current + viewport_h + margin;
        bottom >= v_top && top <= v_bot
    }

    /// Convert a vertical offset into GPUI `Pixels` (negated for translating content upward).
    pub fn offset_px(&self) -> parallax::gpui::Pixels {
        px(-self.current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parallax::gpui::point;

    #[test]
    fn wheel_clamps_and_damps() {
        let mut vs = VirtualScroll::default();
        vs.set_bounds(2000.0, 800.0);
        assert_eq!(vs.max_scroll, 1200.0);

        // Scroll down with pixel wheel delta (negative y = scroll down in GPUI).
        vs.on_wheel(ScrollDelta::Pixels(point(px(0.0), px(-500.0))), false);
        assert!((vs.target - 400.0).abs() < 1e-3);
        assert_eq!(vs.current, 0.0);

        // Catch up over 120 frames.
        for i in 1..=120 {
            vs.tick(16.6667, i as f32 * 16.6667, false);
        }
        assert!((vs.current - 400.0).abs() < 1.0);

        // Clamp past bottom.
        vs.on_wheel(ScrollDelta::Pixels(point(px(0.0), px(-5000.0))), true);
        assert_eq!(vs.current, 1200.0);
    }

    #[test]
    fn visibility_culling_table() {
        let mut vs = VirtualScroll {
            current: 1000.0,
            ..Default::default()
        };
        vs.set_bounds(4000.0, 800.0);
        let cases = [
            ("above margin", 0.0, 500.0, false),
            ("touches top margin", 700.0, 950.0, true),
            ("inside viewport", 1100.0, 1400.0, true),
            ("below margin", 2200.0, 2600.0, false),
        ];
        for (name, top, bot, want) in cases {
            assert_eq!(vs.is_visible(top, bot, 800.0, 200.0), want, "{name}");
        }
    }
}
