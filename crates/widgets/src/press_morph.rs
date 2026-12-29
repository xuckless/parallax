//! G4: the corner radius and the size a pressed part takes (`parts.press_morph`), animated on the widget's own
//! transition. Each moves with a `ThumbMotion` (0 at rest, 1 pressed), so frames are asked for only while it moves and reduced
//! motion lands it at once. See docs/widgets-parts.md.

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, Entity, GlobalElementId, InspectorElementId,
    InteractiveElement, IntoElement, LayoutId, MouseButton, PaintTransform, Pixels, Window, px,
};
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

/// The furthest an edge of a held part goes in, however large the part is.
const GIVE: Pixels = px(2.);

/// `part` drawn a little smaller while it is `held` (`parts.press_morph.scale`), about its middle. Paint only: its
/// layout and what a press on it hits stay, and at rest it is `part` itself, on its own pixels.
pub(crate) fn give(
    part: AnyElement,
    key: impl Into<ElementId>,
    held: bool,
    transition: Transition,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let (Some(scale), reduce) = (theme.parts.press_morph.scale, theme.motion.reduce_motion) else {
        return part;
    };
    let motion = window.use_keyed_state(key, cx, |_, _| ThumbMotion::new(0., reduce));
    let amount = motion.update(cx, |motion, cx| {
        motion.sample(f32::from(u8::from(held)), Some(transition), window, cx)
    });
    match amount {
        0. => part,
        _ => Given {
            part,
            scale,
            amount,
        }
        .into_any_element(),
    }
}

/// `element` telling `held` whether the primary button is down on it. A release anywhere lets go.
pub(crate) fn telling<E: InteractiveElement>(element: E, held: &Entity<bool>) -> E {
    let tell = |to: bool| {
        let held = held.clone();
        move |cx: &mut App| {
            if *held.read(cx) != to {
                held.update(cx, |held, cx| {
                    *held = to;
                    cx.notify();
                });
            }
        }
    };
    let (down, up, out) = (tell(true), tell(false), tell(false));
    element
        .on_mouse_down(MouseButton::Left, move |_, _, cx| down(cx))
        .capture_any_mouse_up(move |_, _, cx| up(cx))
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| out(cx))
}

/// A part painted `amount` of the way to its pressed `scale`.
struct Given {
    part: AnyElement,
    scale: f32,
    amount: f32,
}

impl Element for Given {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.part.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.part.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let longer = bounds.size.width.max(bounds.size.height).max(px(1.));
        // The limit is on the whole give, not on each frame's: a large part moves less, as smoothly.
        let by = (1. - self.scale).min(GIVE * 2. / longer);
        let held = PaintTransform::scale_about(1. - by * self.amount, bounds.center());
        window.with_paint_transform(held, |window| self.part.paint(window, cx));
    }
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
            let got = morphed(
                px(20.),
                PressMorph {
                    radius: pressed,
                    scale: None,
                },
                progress,
            );
            assert_eq!(f32::from(got), expected, "{name}");
        }
    }
}
