//! A selection indicator that slides to the selected child of a row: a tab's underline (tabs.rs), a segmented
//! control's thumb (segmented.rs). The row tracks a GPUI `ScrollHandle`, whose last layout gives each child's
//! bounds; the indicator is an absolute child of the row, so it scrolls with the tabs. A look may stretch it along
//! its motion (G18, `GlassTokens::stretch`, docs/widgets-glass.md).

use gpui::{App, Bounds, Pixels, ScrollHandle, Window, point, px};
use parallax_motion::{Motion, ReduceMotion, Transition};

use crate::{glass::stretch, glass_motion::in_flight};

/// Where the indicator is: nowhere until the row has been laid out once, then a motion toward the selected child.
pub(crate) enum Indicator {
    Unplaced,
    Placed {
        motion: Motion<Bounds<Pixels>>,
        target: Bounds<Pixels>,
        /// The child it marks.
        child: usize,
    },
}

/// Child `ix`'s bounds in `row`'s last layout, relative to the row's own origin (where an absolute child's `left` and
/// `top` count from), in the row's unscrolled content.
fn place(row: &ScrollHandle, ix: usize) -> Option<Bounds<Pixels>> {
    let origin = row.bounds().origin;
    row.bounds_for_item(ix)
        .map(|child| Bounds::new(child.origin - origin, child.size))
}

/// For the row's `on_children_prepainted`: asks for one more frame when the layout just made puts the selected child
/// elsewhere than where this frame's indicator went, which was read from the layout before.
pub(crate) fn recheck(
    row: &ScrollHandle,
    selected: Option<usize>,
) -> impl Fn(Vec<Bounds<Pixels>>, &mut Window, &mut App) + 'static {
    let row = row.clone();
    let now = move || selected.and_then(|ix| place(&row, ix));
    let drawn = now();
    move |_, window, _| {
        if now() != drawn {
            window.on_next_frame(|window, _| window.refresh());
        }
    }
}

impl Indicator {
    /// Whether it is still on its way: a look's lens stays up until then ([`in_flight`]).
    pub(crate) fn travels(&self) -> bool {
        match self {
            Indicator::Placed { motion, target, .. } => {
                let off = motion.value().origin - target.origin;
                in_flight(off.x, target.size.width) || in_flight(off.y, target.size.height)
            }
            Indicator::Unplaced => false,
        }
    }

    /// How much of the row's child `ix` the indicator covers while it moves, 0 to 1; `None` at rest, when it covers the
    /// selected one. What is written there changes its ink by it, so word and mark are one movement.
    pub(crate) fn covers(&self, row: &ScrollHandle, ix: usize) -> Option<f32> {
        let Indicator::Placed { motion, .. } = self else {
            return None;
        };
        let child = row.bounds_for_item(ix).filter(|_| motion.is_animating())?;
        let origin = child.origin - row.bounds().origin;
        let shared = motion
            .value()
            .intersect(&Bounds::new(point(origin.x, origin.y), child.size))
            .size;
        let share = |of: Pixels, whole: Pixels| (of / whole.max(px(1.))).clamp(0., 1.);
        Some(share(shared.width, child.size.width) * share(shared.height, child.size.height))
    }

    /// The indicator's bounds in the row this frame, heading for `selected`'s child (from the row's last layout):
    /// it lands there at once the first time and when only the layout changed (a resize, a longer label), and moves with
    /// `transition` to another child. `None` with nothing selected, or before the row's first layout. The row calls
    /// [`recheck`] once laid out. `strength` is the look's G18 stretch: the bounds lengthen
    /// along the indicator's motion by its velocity (0: they are the motion's value).
    #[allow(
        clippy::too_many_arguments,
        reason = "one call per tab row and segmented control"
    )]
    pub(crate) fn follow(
        &mut self,
        row: &ScrollHandle,
        selected: Option<usize>,
        transition: Transition,
        reduce_motion: ReduceMotion,
        strength: f32,
        window: &mut Window,
        cx: &App,
    ) -> Option<Bounds<Pixels>> {
        let selected = selected?;
        let Some(target) = place(row, selected) else {
            return match self {
                Indicator::Unplaced => None,
                Indicator::Placed { motion, .. } => Some(stretched(motion, strength, window, cx)),
            };
        };
        match self {
            Indicator::Placed { target: to, .. } if *to == target => {}
            Indicator::Placed {
                motion,
                target: to,
                child,
            } if *child != selected || motion.is_animating() => {
                *to = target;
                *child = selected;
                motion.to(target, transition);
            }
            _ => {
                *self = Indicator::Placed {
                    motion: Motion::new(target)
                        .with_reduce_motion(reduce_motion)
                        .keeping_speed(),
                    target,
                    child: selected,
                };
            }
        }
        match self {
            Indicator::Placed { motion, .. } => Some(stretched(motion, strength, window, cx)),
            Indicator::Unplaced => None,
        }
    }
}

/// The motion's bounds this frame, stretched by its velocity.
fn stretched(
    motion: &mut Motion<Bounds<Pixels>>,
    strength: f32,
    window: &mut Window,
    cx: &App,
) -> Bounds<Pixels> {
    let bounds = motion.sample(window, cx);
    stretch(bounds, motion.velocity().origin, strength)
}
