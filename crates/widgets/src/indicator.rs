//! A selection indicator that slides to the selected child of a row: a tab's underline (tabs.rs), a segmented
//! control's thumb (segmented.rs). The row tracks a GPUI `ScrollHandle`, whose last layout gives each child's
//! bounds; the indicator is an absolute child of the row, so it scrolls with the tabs.

use gpui::{App, Bounds, Pixels, ScrollHandle, Window, point};
use parallax_motion::{Motion, ReduceMotion, Transition};

/// Where the indicator is: nowhere until the row has been laid out once, then a motion toward the selected child.
pub(crate) enum Indicator {
    Unplaced,
    Placed {
        motion: Motion<Bounds<Pixels>>,
        target: Bounds<Pixels>,
    },
}

impl Indicator {
    /// The indicator's bounds in the row this frame, heading for `selected`'s child (from the row's last layout):
    /// it lands there at once the first time, then moves with `transition`. `None` with nothing selected, or before the
    /// row's first layout, when it asks for one more frame.
    pub(crate) fn follow(
        &mut self,
        row: &ScrollHandle,
        selected: Option<usize>,
        transition: Transition,
        reduce_motion: ReduceMotion,
        window: &mut Window,
        cx: &App,
    ) -> Option<Bounds<Pixels>> {
        let selected = selected?;
        let Some(target) = child_in_row(row, selected) else {
            return match self {
                Indicator::Unplaced => {
                    // The row has no layout yet: draw again once it has one.
                    window.on_next_frame(|window, _| window.refresh());
                    None
                }
                Indicator::Placed { motion, .. } => Some(motion.sample(window, cx)),
            };
        };
        match self {
            Indicator::Unplaced => {
                *self = Indicator::Placed {
                    motion: Motion::new(target).with_reduce_motion(reduce_motion),
                    target,
                };
            }
            Indicator::Placed { motion, target: to } if *to != target => {
                *to = target;
                motion.to(target, transition);
            }
            Indicator::Placed { .. } => {}
        }
        match self {
            Indicator::Placed { motion, .. } => Some(motion.sample(window, cx)),
            Indicator::Unplaced => None,
        }
    }
}

/// Child `ix`'s bounds relative to the row's own origin (where an absolute child's `left` and `top` count from), in
/// the row's unscrolled content: from the row's last layout.
pub(crate) fn child_in_row(row: &ScrollHandle, ix: usize) -> Option<Bounds<Pixels>> {
    let child = row.bounds_for_item(ix)?;
    let origin = row.bounds().origin;
    Some(Bounds::new(
        point(child.origin.x - origin.x, child.origin.y - origin.y),
        child.size,
    ))
}
