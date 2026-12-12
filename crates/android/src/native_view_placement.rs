//! Where a native view is on GPUI's Android surface, and what Java is told when a frame changes it. Pure, so it is
//! tested on any host; `native_view.rs` holds one per attached view and takes the visible part and the background
//! from GPUI's core `native_view_placement` (docs/native-view-android.md).

// The scene's side runs on Android alone; the host's tests read the records.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use gpui::{
    Bounds, NativeViewPointerInput, PaintNativeView, Point, Rgba, ScaledPixels,
    native_view_placement::{
        ScrollGroupPlacement, StackedItem, ViewBoundsAndClip, back_to_front_order,
        view_bounds_and_clip,
    },
};

/// The underlay's colour as an Android colour int (ARGB) from the core's `background` (the last shown view's that
/// asks for one), drawn opaque as macOS paints its window; transparent for none, so the Activity's own window
/// background shows.
pub(crate) fn argb(background: Option<Rgba>) -> i32 {
    let Some(Rgba { r, g, b, .. }) = background else {
        return 0;
    };
    let byte = |channel: f32| (channel.clamp(0., 1.) * 255.).round() as u32;
    (0xff00_0000 | byte(r) << 16 | byte(g) << 8 | byte(b)) as i32
}

/// Where Java last placed a view, in GPUI surface pixels, or in its group's content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Placement {
    Hidden,
    Shown {
        /// The scroll group whose content `bounds` is in.
        group: Option<u64>,
        bounds: Bounds<i32>,
        /// The part GPUI's content mask lets show, in the view's own pixels.
        clip: Bounds<i32>,
        /// Paint order among the `n` views and groups beside it: -n (painted first, bottom) to -1 (last, top). Java
        /// stacks SurfaceControls by it (`setLayer`, under GPUI's buffer at 0) and Views by Z.
        layer: i32,
        /// Java's `NativeViews.TOUCHES_*` ([`touches`]).
        touches: i32,
    },
}

impl Placement {
    /// `place` (core `place`: whole device pixels, but for a paint transform's) at `layer`.
    pub(crate) fn of(
        place: ViewBoundsAndClip,
        layer: i32,
        pointer_input: NativeViewPointerInput,
    ) -> Self {
        let (bounds, clip) = (pixels(place.bounds), pixels(place.clip));
        Placement::Shown {
            group: place.group.map(|group| group.id),
            bounds,
            clip: Bounds {
                origin: clip.origin - bounds.origin,
                size: clip.size,
            },
            layer,
            touches: touches(pointer_input),
        }
    }

    /// `NativeViews.place`'s record for view `handle` (`NativeViews.RECORD` ints): {handle, shown (0 no, 1 on the
    /// surface, 2 in a group), x, y, width, height, layer, clip left, top, right, bottom, touches, group id (low,
    /// high)}.
    pub(crate) fn record(self, handle: i32) -> [i32; 14] {
        match self {
            Placement::Hidden => [handle, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            Placement::Shown {
                group,
                bounds,
                clip,
                layer,
                touches,
            } => {
                let [low, high] = halves(group.unwrap_or(0));
                [
                    handle,
                    if group.is_some() { 2 } else { 1 },
                    bounds.origin.x,
                    bounds.origin.y,
                    bounds.size.width,
                    bounds.size.height,
                    layer,
                    clip.origin.x,
                    clip.origin.y,
                    clip.origin.x + clip.size.width,
                    clip.origin.y + clip.size.height,
                    touches,
                    low,
                    high,
                ]
            }
        }
    }
}

/// Where a scene shows one scroll group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GroupPlacement {
    id: u64,
    /// The part of the surface its content shows through.
    viewport: Bounds<i32>,
    /// Where its content's origin is on the surface.
    origin: Point<i32>,
    /// As a view's.
    layer: i32,
}

impl GroupPlacement {
    /// Its part of `NativeViews.place`'s groups (`NativeViewGroup.RECORD` ints): {id (low, high), viewport left, top,
    /// right, bottom, content x, y, layer}.
    pub(crate) fn record(self) -> [i32; 9] {
        let [low, high] = halves(self.id);
        let Bounds { origin, size } = self.viewport;
        [
            low,
            high,
            origin.x,
            origin.y,
            origin.x + size.width,
            origin.y + size.height,
            self.origin.x,
            self.origin.y,
            self.layer,
        ]
    }
}

/// Where a scene shows its groups, and its views by their place in `views` (`None`: the content mask leaves nothing).
pub(crate) fn placements(
    views: &[PaintNativeView],
) -> (Vec<GroupPlacement>, Vec<Option<Placement>>) {
    let places: Vec<Option<ViewBoundsAndClip>> = views.iter().map(view_bounds_and_clip).collect();
    let stacked = back_to_front_order(
        views
            .iter()
            .zip(&places)
            .filter_map(|(view, place)| Some((view.id, place.as_ref()?.group))),
    );
    let layer = |of: StackedItem| {
        let rank = stacked.iter().position(|stacked| *stacked == of);
        rank.map_or(-1, |rank| rank as i32 - stacked.len() as i32)
    };
    let groups = stacked.iter().filter_map(|stacked| {
        let StackedItem::Group(key) = stacked else {
            return None;
        };
        let group = views
            .iter()
            .filter_map(ScrollGroupPlacement::of)
            .find(|group| group.key == *key)?;
        Some(GroupPlacement {
            id: key.id,
            viewport: pixels(group.viewport),
            origin: pixel(group.viewport.origin + group.offset),
            layer: layer(*stacked),
        })
    });
    let mut placed: Vec<Option<Placement>> = Vec::with_capacity(views.len());
    for (view, place) in views.iter().zip(&places) {
        let placement = place.map(|place| {
            let layer = match place.group {
                None => layer(StackedItem::View(view.id)),
                Some(_) => layer_in_group(&placed, &place),
            };
            Placement::of(place, layer, view.style.pointer_input)
        });
        placed.push(placement);
    }
    (groups.collect(), placed)
}

/// The layer of grouped view `view`, painted after `before`: above those of its group it overlaps. Rows overlap
/// nothing and all get the lowest, so a row that scrolls in restacks no other.
fn layer_in_group(before: &[Option<Placement>], view: &ViewBoundsAndClip) -> i32 {
    // Java's layers are negative: this many views may lie on top of each other.
    const LOWEST: i32 = -1000;
    let covered = before.iter().flatten().filter_map(|other| match other {
        Placement::Shown {
            group,
            bounds,
            layer,
            ..
        } => (*group == view.group.map(|group| group.id)
            && bounds.intersects(&pixels(view.bounds)))
        .then_some(*layer),
        Placement::Hidden => None,
    });
    covered.max().map_or(LOWEST, |layer| (layer + 1).min(-1))
}

/// Java's `NativeViews.TOUCHES_*`, a shared view's with the drag axes it keeps as bits.
fn touches(input: NativeViewPointerInput) -> i32 {
    match input {
        NativeViewPointerInput::PageOnly => 0,
        NativeViewPointerInput::ViewOnly => 1,
        NativeViewPointerInput::SharedWithPage {
            drags_kept_by_view: keeps,
        } => 4 | i32::from(keeps.horizontal) | i32::from(keeps.vertical) << 1,
    }
}

fn pixel(point: Point<ScaledPixels>) -> Point<i32> {
    point.map(|length| length.0.round() as i32)
}

fn pixels(bounds: Bounds<ScaledPixels>) -> Bounds<i32> {
    Bounds {
        origin: pixel(bounds.origin),
        size: bounds.size.map(|length| length.0.round() as i32),
    }
}

/// `id` as Java's two ints, low first.
fn halves(id: u64) -> [i32; 2] {
    [id as i32, (id >> 32) as i32]
}

#[cfg(test)]
mod tests {
    use super::{Placement, argb};
    use gpui::{
        Bounds, NativeViewPointerInput, Rgba, ScaledPixels,
        native_view_placement::ViewBoundsAndClip, point, rgb, rgba, size,
    };

    /// One row per case of turning the core's background into Java's colour int.
    #[test]
    fn background_becomes_an_opaque_colour_int() {
        let rows: [(&str, Option<Rgba>, i32); 3] = [
            ("none: transparent", None, 0),
            ("a colour", Some(rgb(0xff00ff)), 0xffff00ff_u32 as i32),
            (
                "translucent drawn opaque",
                Some(rgba(0x10203080)),
                0xff102030_u32 as i32,
            ),
        ];
        for (name, background, expected) in rows {
            assert_eq!(argb(background), expected, "{name}");
        }
    }

    fn scaled(x: f32, y: f32, width: f32, height: f32) -> Bounds<ScaledPixels> {
        Bounds {
            origin: point(ScaledPixels(x), ScaledPixels(y)),
            size: size(ScaledPixels(width), ScaledPixels(height)),
        }
    }

    /// One row per kind of frame: what Java is told for view 7, or nothing when the placement stands. `shown_at` is
    /// (paint rank, bounds, visible part) among `count` views.
    #[test]
    fn placements_reach_java_only_when_they_change() {
        let shown = |x, y, width, height, layer| Placement::Shown {
            group: None,
            bounds: Bounds {
                origin: point(x, y),
                size: size(width, height),
            },
            clip: Bounds {
                origin: point(0, 0),
                size: size(width, height),
            },
            layer,
            touches: 0,
        };
        type Row = (
            &'static str,
            Placement,
            Option<(usize, Bounds<ScaledPixels>, Bounds<ScaledPixels>)>,
            usize,
            Option<[i32; 14]>,
        );
        let whole = |rank, x, y, width, height| {
            let bounds = scaled(x, y, width, height);
            Some((rank, bounds, bounds))
        };
        let rows: [Row; 10] = [
            ("hidden stays hidden", Placement::Hidden, None, 0, None),
            (
                "shown first",
                Placement::Hidden,
                whole(0, 10., 20., 300., 200.),
                1,
                Some([7, 1, 10, 20, 300, 200, -1, 0, 0, 300, 200, 0, 0, 0]),
            ),
            (
                "same bounds: nothing",
                shown(10, 20, 300, 200, -1),
                whole(0, 10., 20., 300., 200.),
                1,
                None,
            ),
            (
                "moved",
                shown(10, 20, 300, 200, -1),
                whole(0, 14., 20., 300., 200.),
                1,
                Some([7, 1, 14, 20, 300, 200, -1, 0, 0, 300, 200, 0, 0, 0]),
            ),
            (
                "resized",
                shown(10, 20, 300, 200, -1),
                whole(0, 10., 20., 320., 180.),
                1,
                Some([7, 1, 10, 20, 320, 180, -1, 0, 0, 320, 180, 0, 0, 0]),
            ),
            (
                "hidden",
                shown(10, 20, 300, 200, -1),
                None,
                1,
                Some([7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
            ),
            (
                "clipped by a scroll container: the clip in the view's own pixels",
                shown(10, 20, 300, 200, -1),
                Some((
                    0,
                    scaled(10., 20., 300., 200.),
                    scaled(10., 70., 300., 150.),
                )),
                1,
                Some([7, 1, 10, 20, 300, 200, -1, 0, 50, 300, 200, 0, 0, 0]),
            ),
            (
                "painted first of two: the bottom layer",
                Placement::Hidden,
                whole(0, 10., 20., 300., 200.),
                2,
                Some([7, 1, 10, 20, 300, 200, -2, 0, 0, 300, 200, 0, 0, 0]),
            ),
            (
                "painted last of two: the top layer, under GPUI's buffer",
                Placement::Hidden,
                whole(1, 10., 20., 300., 200.),
                2,
                Some([7, 1, 10, 20, 300, 200, -1, 0, 0, 300, 200, 0, 0, 0]),
            ),
            (
                "a view painted before it went: restacked",
                shown(10, 20, 300, 200, -2),
                whole(0, 10., 20., 300., 200.),
                1,
                Some([7, 1, 10, 20, 300, 200, -1, 0, 0, 300, 200, 0, 0, 0]),
            ),
        ];
        for (name, current, shown_at, count, expected) in rows {
            let next = shown_at.map_or(Placement::Hidden, |(rank, bounds, clip)| {
                let place = ViewBoundsAndClip {
                    group: None,
                    bounds,
                    clip,
                };
                Placement::of(
                    place,
                    rank as i32 - count as i32,
                    NativeViewPointerInput::PageOnly,
                )
            });
            let record = (next != current).then(|| next.record(7));
            assert_eq!(record, expected, "{name}");
        }
    }
}
