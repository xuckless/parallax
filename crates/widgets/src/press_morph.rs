//! G4: the corner radius a pressed part takes (`parts.press_morph`), animated on the widget's own transition. The
//! radius moves with a `ThumbMotion` (0 at rest, 1 pressed), so frames are asked for only while it moves and reduced
//! motion lands it at once. See docs/widgets-parts.md.

use gpui::{App, ElementId, Pixels, Window};
use parallax_motion::Transition;

use crate::{ActiveTheme as _, PressMorph, toggle_control::ThumbMotion};

/// The radius at `progress` (0 at rest, 1 pressed) between `rest` and the token's pressed radius; with no pressed
/// radius, `rest` always.
pub(crate) fn morphed(rest: Pixels, morph: PressMorph, progress: f32) -> Pixels {
    match morph.radius {
        Some(pressed) => rest + (pressed - rest) * progress,
        None => rest,
    }
}

/// This frame's radius of the part keyed `key`, heading for the pressed radius while `pressed` and back to `rest`
/// after, on `transition`. Without a pressed radius it is `rest` and keeps no state.
pub(crate) fn radius(
    key: impl Into<ElementId>,
    pressed: bool,
    rest: Pixels,
    morph: PressMorph,
    transition: Transition,
    window: &mut Window,
    cx: &mut App,
) -> Pixels {
    if morph.radius.is_none() {
        return rest;
    }
    let reduce_motion = cx.theme().motion.reduce_motion;
    let target = if pressed { 1. } else { 0. };
    let motion = window.use_keyed_state(key, cx, |_, _| ThumbMotion::new(0., reduce_motion));
    let progress = motion.update(cx, |motion, cx| {
        motion.sample(target, Some(transition), window, cx)
    });
    morphed(rest, morph, progress)
}

#[cfg(test)]
mod tests {
    use gpui::px;

    use super::*;

    #[test]
    fn the_radius_runs_from_rest_to_the_pressed_radius() {
        // (name, pressed radius, progress, expected)
        let rows = [
            ("no morph keeps the rest", None, 1., 20.),
            ("at rest", Some(px(8.)), 0., 20.),
            ("half way", Some(px(8.)), 0.5, 14.),
            ("pressed", Some(px(8.)), 1., 8.),
            ("grows past rest", Some(px(30.)), 1., 30.),
        ];
        for (name, pressed, progress, expected) in rows {
            let got = morphed(px(20.), PressMorph { radius: pressed }, progress);
            assert_eq!(f32::from(got), expected, "{name}");
        }
    }
}
