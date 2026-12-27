//! One left press, tracked the same way for every part that reacts to it ([`ink`](crate::ink) ripples, the
//! [`glow`](crate::glow) of a glass part): where it landed, when, and when it ended. It ends on a release over the
//! element or outside it (a drag off the part), so no press stays held. The clock is GPUI's (`web_time` on the web,
//! the test clock in tests).

use gpui::{
    App, Entity, InteractiveElement, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point,
};
use web_time::Instant;

/// `element` listening to the left button: `down` gets the window position and the time of a press, `up` the time of
/// its end. Both are plain functions on the state, so each part keeps only what it needs of the press.
pub(crate) fn listen<E: InteractiveElement, T: 'static>(
    element: E,
    state: &Entity<T>,
    down: fn(&mut T, Point<Pixels>, Instant),
    up: fn(&mut T, Instant),
) -> E {
    let (on_down, on_up, on_up_out) = (state.clone(), state.clone(), state.clone());
    let end = move |state: &Entity<T>, cx: &mut App| {
        let now = parallax_motion::animation_now(cx);
        state.update(cx, |t, _| up(t, now));
    };
    element
        .on_mouse_down(
            MouseButton::Left,
            move |event: &MouseDownEvent, window, cx| {
                let now = parallax_motion::animation_now(cx);
                on_down.update(cx, |t, _| down(t, event.position, now));
                window.refresh();
            },
        )
        .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, window, cx| {
            end(&on_up, cx);
            window.refresh();
        })
        .on_mouse_up_out(MouseButton::Left, move |_: &MouseUpEvent, window, cx| {
            end(&on_up_out, cx);
            window.refresh();
        })
}
