// Ported from software-mansion/react-native-gesture-handler
// packages/react-native-gesture-handler/src/components/ReanimatedSwipeable/ReanimatedSwipeable.tsx @ 8771eb9
// (handleRelease, updateAnimatedEvent: the open and close thresholds, DRAG_TOSS, no overshoot on a side without
// actions). Copyright (c) 2016 Software Mansion. MIT, see third_party/react-native-gesture-handler/LICENSE.
// The full swipe follows flutter/flutter packages/flutter/lib/src/widgets/dismissible.dart @ 3.50.1
// (_DismissibleState._handleDragEnd: the drag past `dismissThreshold` of the row, or a fling past
// `_kMinFlingVelocity`). Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Changed: `rowState` (-1, 0, 1) is `Swipe::Open(side)` / `Closed`; friction and overshoot friction are 1 (the
// defaults), so a drag maps to the offset one to one. Dropped: the will-open/open callbacks (the row's state is the
// app's to read), two-finger tracking, `dragOffsetFromLeftEdge` (GPUI's touch slop starts the drag).

//! Swipe actions as data: where a row rests ([`Swipe`]) and where a released drag sends it ([`settle`]). The row
//! (list.rs) feeds touch drags in and animates the offset.

/// The side of a row a swipe reveals actions on, in logical terms: `Leading` is the left in left-to-right layouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipeSide {
    Leading,
    Trailing,
}

/// Where a row with swipe actions is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Swipe {
    /// At rest, closed.
    Closed,
    /// A finger drags it: `from` is where it rested when the drag started (offset px, positive to the right), `drag`
    /// how far the finger moved since.
    Dragging { from: f32, drag: f32 },
    /// At rest with one side's actions showing.
    Open(SwipeSide),
    /// A full swipe ran the outermost action of `side`; the row slides out.
    Triggered(SwipeSide),
}

/// One row's geometry: its width and the width of each side's actions, in physical (left, right) order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwipeGeometry {
    pub row_width: f32,
    pub left: f32,
    pub right: f32,
    /// Whether a full swipe runs the outermost action on the left, on the right.
    pub full_left: bool,
    pub full_right: bool,
    /// `dismissThreshold`: the fraction of the row a drag must pass for a full swipe.
    pub full_fraction: f32,
    /// `_kMinFlingVelocity`, px per second.
    pub fling_velocity: f32,
}

/// Where a released row goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Settle {
    /// To this offset (0 closed, `left` or `-right` open).
    Rest(f32),
    /// Off the row's edge on this physical side (`true`: right), running that side's outermost action.
    Full { right: bool },
}

/// `DRAG_TOSS`: how much of the release velocity (px/s) counts as travel.
const DRAG_TOSS: f32 = 0.05;

impl SwipeGeometry {
    /// The offset a drag shows: free toward a side with actions, none toward a side without (`overshootLeft` /
    /// `overshootRight` default to having actions; with no actions there is nothing to reveal).
    pub fn offset(&self, from: f32, drag: f32) -> f32 {
        let offset = from + drag;
        let min = if self.right > 0. {
            f32::NEG_INFINITY
        } else {
            0.
        };
        let max = if self.left > 0. { f32::INFINITY } else { 0. };
        offset.clamp(min, max)
    }

    /// `handleRelease` with a full swipe in front: where a drag released at `offset` with `velocity` (px/s, positive
    /// to the right) goes, given it started from `from` (the row's resting offset).
    pub fn settle(&self, from: f32, offset: f32, velocity: f32) -> Settle {
        // Dismissible: past the threshold of the row and past the side's actions, or flung that way from past them.
        let full = |right: bool| {
            // Off to the right shows (and runs) the left side's actions.
            let (allowed, width, sign) = match right {
                true => (self.full_left, self.left, 1.),
                false => (self.full_right, self.right, -1.),
            };
            let along = offset * sign;
            let flung = velocity * sign > self.fling_velocity && along > width;
            allowed && along > width && (along > self.row_width * self.full_fraction || flung)
        };
        for right in [true, false] {
            if full(right) {
                return Settle::Full { right };
            }
        }
        let translation = offset - from + DRAG_TOSS * velocity;
        let (left_threshold, right_threshold) = (self.left / 2., self.right / 2.);
        let to = match from {
            // Closed: open a side once past half its actions.
            0. => match translation {
                t if t > left_threshold && self.left > 0. => self.left,
                t if t < -right_threshold && self.right > 0. => -self.right,
                _ => 0.,
            },
            // Left side open: stays open unless pushed back past half.
            f if f > 0. => match translation > -left_threshold {
                true => self.left,
                false => 0.,
            },
            _ => match translation < right_threshold {
                true => -self.right,
                false => 0.,
            },
        };
        Settle::Rest(to)
    }
}

impl Swipe {
    /// The offset this resting state shows (a drag's offset comes from [`SwipeGeometry::offset`]).
    pub fn rest(self, geometry: &SwipeGeometry, rtl: bool) -> f32 {
        match self {
            Swipe::Closed => 0.,
            Swipe::Dragging { from, drag } => geometry.offset(from, drag),
            Swipe::Open(side) => match physical_right(side, rtl) {
                // The leading side (left in LTR) is revealed by moving the row right.
                true => -geometry.right,
                false => geometry.left,
            },
            Swipe::Triggered(side) => match physical_right(side, rtl) {
                true => -geometry.row_width,
                false => geometry.row_width,
            },
        }
    }
}

/// Whether `side`'s actions sit on the physical right.
pub fn physical_right(side: SwipeSide, rtl: bool) -> bool {
    matches!(
        (side, rtl),
        (SwipeSide::Trailing, false) | (SwipeSide::Leading, true)
    )
}

/// The logical side whose actions show on the physical left (`right` false) or right.
pub fn side_on(right: bool, rtl: bool) -> SwipeSide {
    match right != rtl {
        true => SwipeSide::Trailing,
        false => SwipeSide::Leading,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: SwipeGeometry = SwipeGeometry {
        row_width: 400.,
        left: 80.,
        right: 160.,
        full_left: false,
        full_right: true,
        full_fraction: 0.4,
        fling_velocity: 700.,
    };

    /// `handleRelease`'s branches and the full swipe, one row each: (name, geometry, from, offset, velocity, settle).
    #[test]
    fn release_follows_swipeable_and_dismissible() {
        let only_right = SwipeGeometry { left: 0., ..ROW };
        let rows = [
            (
                "closed: short of half the actions closes",
                ROW,
                0.,
                -70.,
                0.,
                Settle::Rest(0.),
            ),
            (
                "closed: past half the right actions opens them",
                ROW,
                0.,
                -90.,
                0.,
                Settle::Rest(-160.),
            ),
            (
                "closed: past half the left actions opens them",
                ROW,
                0.,
                50.,
                0.,
                Settle::Rest(80.),
            ),
            (
                "closed: DRAG_TOSS counts the fling",
                ROW,
                0.,
                -60.,
                -500.,
                Settle::Rest(-160.),
            ),
            (
                "left open: a small push back stays open",
                ROW,
                80.,
                60.,
                0.,
                Settle::Rest(80.),
            ),
            (
                "left open: past half back closes",
                ROW,
                80.,
                30.,
                0.,
                Settle::Rest(0.),
            ),
            (
                "right open: past half back closes",
                ROW,
                -160.,
                -70.,
                0.,
                Settle::Rest(0.),
            ),
            (
                "right open: stays open",
                ROW,
                -160.,
                -120.,
                0.,
                Settle::Rest(-160.),
            ),
            (
                "a side without actions never opens",
                only_right,
                0.,
                300.,
                0.,
                Settle::Rest(0.),
            ),
            (
                "full swipe: past 40% and the actions runs the outermost",
                ROW,
                0.,
                -170.,
                0.,
                Settle::Full { right: false },
            ),
            (
                "full swipe: not past the actions stays a rest",
                SwipeGeometry { right: 200., ..ROW },
                0.,
                -170.,
                0.,
                Settle::Rest(-200.),
            ),
            (
                "full swipe: a fling past the actions",
                SwipeGeometry {
                    row_width: 1000.,
                    ..ROW
                },
                -160.,
                -170.,
                -800.,
                Settle::Full { right: false },
            ),
            (
                "full swipe off on that side",
                ROW,
                0.,
                300.,
                0.,
                Settle::Rest(80.),
            ),
        ];
        for (name, geometry, from, offset, velocity, settle) in rows {
            assert_eq!(geometry.settle(from, offset, velocity), settle, "{name}");
        }
    }

    /// A drag moves the row freely toward a side with actions and not at all toward one without.
    #[test]
    fn offset_overshoots_only_toward_actions() {
        let only_right = SwipeGeometry { left: 0., ..ROW };
        let rows = [
            ("toward the right actions", ROW, 0., -300., -300.),
            ("toward the left actions", ROW, 0., 120., 120.),
            ("no left actions: held at zero", only_right, 0., 50., 0.),
            ("from open", ROW, -160., 40., -120.),
        ];
        for (name, geometry, from, drag, offset) in rows {
            assert_eq!(geometry.offset(from, drag), offset, "{name}");
        }
    }

    /// Logical sides land on the physical side the layout direction puts them.
    #[test]
    fn sides_follow_the_layout_direction() {
        let rows = [
            (SwipeSide::Trailing, false, true),
            (SwipeSide::Leading, false, false),
            (SwipeSide::Trailing, true, false),
            (SwipeSide::Leading, true, true),
        ];
        for (side, rtl, right) in rows {
            assert_eq!(physical_right(side, rtl), right, "{side:?} rtl {rtl}");
            assert_eq!(side_on(right, rtl), side, "{side:?} rtl {rtl}");
        }
        assert_eq!(Swipe::Open(SwipeSide::Trailing).rest(&ROW, false), -160.);
        assert_eq!(Swipe::Open(SwipeSide::Trailing).rest(&ROW, true), 80.);
    }
}
