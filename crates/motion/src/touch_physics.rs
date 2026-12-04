// Ported from the owner's design: touch-physics.ts (band, bandClamp, clamp, springStep). Same names (snake_case) and
// constants. Dropped: `reducedMotion` and the rAF `useLoop` (GPUI's frame loop and the caller's clock drive the steps).

//! Touch physics: a rubber band past an edge and one damped-spring step. Pure functions over plain numbers, so a
//! caller can step them from any clock (the window's frames, or a harness's virtual time).

/// Rubber band: input overshoot `d` (px) maps onto an asymptote of `k` px.
pub fn band(d: f32, k: f32) -> f32 {
    d.signum() * k * (1. - 1. / (d.abs() / k + 1.))
}

/// Clamp with rubber banding past both ends.
pub fn band_clamp(v: f32, min: f32, max: f32, k: f32) -> f32 {
    if v < min {
        min + band(v - min, k)
    } else if v > max {
        max + band(v - max, k)
    } else {
        v
    }
}

/// A damped spring's position and velocity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringState {
    /// Position.
    pub x: f32,
    /// Velocity, per second.
    pub v: f32,
}

/// One semi-implicit Euler step of a damped spring (stiffness `k`, damping `c`, `dt` seconds). Returns true while
/// still moving; at rest it lands exactly on `target`.
pub fn spring_step(s: &mut SpringState, target: f32, k: f32, c: f32, dt: f32) -> bool {
    let a = -k * (s.x - target) - c * s.v;
    s.v += a * dt;
    s.x += s.v * dt;
    if s.v.abs() < 0.02 && (s.x - target).abs() < 0.02 {
        s.x = target;
        s.v = 0.;
        return false;
    }
    true
}
