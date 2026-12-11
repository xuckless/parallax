//! A span along one axis that moves by its two edges: the edge leading the travel runs one transition, the edge
//! trailing it another (by default [`trailing`]: the leading one 15% slower), so the span stretches as it goes and
//! catches up.
//! The owner's sliding-pill rule (2026-12-10: 260 ms leading, 300 ms trailing), shared by the widgets' tab bar pill
//! and parallax-style's per-edge layout morph. An edge whose target doesn't change stays exactly still.

use gpui::{App, Window};

use crate::motion::{Motion, Spring, SpringForm, Timing, Transition};

/// How much slower the trailing edge is than the leading one: its duration, or its spring's period, times this.
const TRAILING_FACTOR: f32 = 1.15;

/// The trailing edge's transition for `leading`: the same, 15% slower (260 ms becomes 300 ms). A spring keeps its
/// damping ratio (the same bounce) and its period grows by the factor: a duration-form spring's duration times it, a
/// physical one's stiffness over its square and damping over it.
pub fn trailing(leading: &Transition) -> Transition {
    match leading {
        Transition::Timing(timing) => Timing::new(
            timing.duration.mul_f32(TRAILING_FACTOR),
            timing.curve.clone(),
        )
        .into(),
        Transition::Spring(spring) => Spring {
            form: match spring.form {
                SpringForm::Physical { stiffness, damping } => SpringForm::Physical {
                    stiffness: stiffness / (TRAILING_FACTOR * TRAILING_FACTOR),
                    damping: damping / TRAILING_FACTOR,
                },
                SpringForm::Duration {
                    duration,
                    damping_ratio,
                } => SpringForm::Duration {
                    duration: duration.mul_f32(TRAILING_FACTOR),
                    damping_ratio,
                },
            },
            ..*spring
        }
        .into(),
    }
}

/// Two edges along one axis, `(start, end)`, each its own motion toward `target`.
pub struct Span {
    edges: [Motion<f32>; 2],
    target: (f32, f32),
}

impl Span {
    /// At rest where `edges` are (build them with the kind and reduce-motion setting the caller needs).
    pub fn new(edges: [Motion<f32>; 2]) -> Self {
        let target = (edges[0].value(), edges[1].value());
        Span { edges, target }
    }

    /// Where the span heads (or rests).
    pub fn target(&self) -> (f32, f32) {
        self.target
    }

    /// Heads to `target`: the edge in the direction of travel (where the two edges go together; in a pure resize, the
    /// one that moves) by `leading`, the other by `trailing`. `Motion::to` keeps a running edge's velocity and leaves
    /// an edge whose target is unchanged alone.
    pub fn to(&mut self, target: (f32, f32), leading: &Transition, trailing: &Transition) {
        let forward = (target.0 - self.target.0) + (target.1 - self.target.1) > 0.0;
        let [start, end] = &mut self.edges;
        let (start_by, end_by) = match forward {
            true => (trailing, leading),
            false => (leading, trailing),
        };
        start.to(target.0, start_by.clone());
        end.to(target.1, end_by.clone());
        self.target = target;
    }

    /// Jumps to `target` (a re-measure, not a move).
    pub fn set(&mut self, target: (f32, f32)) {
        self.edges[0].set(target.0);
        self.edges[1].set(target.1);
        self.target = target;
    }

    /// The span this frame, ticked to it (asking for the next while it moves), ordered `(min, max)`: edges that cross
    /// while a spring overshoots don't invert it.
    pub fn sample(&mut self, window: &mut Window, cx: &App) -> (f32, f32) {
        let (a, b) = (
            self.edges[0].sample(window, cx),
            self.edges[1].sample(window, cx),
        );
        (a.min(b), a.max(b))
    }
}
