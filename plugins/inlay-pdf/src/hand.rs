//! What the person's mouse, wheel and keys do to a document (viewer.rs).

use parallax::gpui::{self, Keystroke, MouseButton, Pixels, PlatformInput, Point, Size, px};

use crate::viewer::{Key, Order};

/// What an event asks of the viewer, if anything, for a view of `size` at the window's scale
/// factor.
pub fn order(input: &PlatformInput, size: Size<Pixels>, scale: f32) -> Option<Order> {
    let device =
        |at: Point<Pixels>| [at.x, at.y].map(|length| f64::from(f32::from(length) * scale));
    Some(match input {
        PlatformInput::MouseDown(event) if event.button == MouseButton::Left => Order::Press(
            device(event.position),
            event.click_count,
            event.modifiers.shift,
        ),
        PlatformInput::MouseMove(event) if event.pressed_button == Some(MouseButton::Left) => {
            Order::Drag(device(event.position))
        }
        PlatformInput::MouseUp(event) if event.button == MouseButton::Left => {
            Order::Release(device(event.position))
        }
        PlatformInput::Scroll(event) => {
            match event.modifiers.control {
                // A wheel notch away from the person is one step closer, as in a browser.
                true => {
                    let notch = px(3. * WHEEL_LINE);
                    let delta = (event.delta).pixel_delta(px(WHEEL_LINE), gpui::size(notch, notch));
                    Order::Zoom(
                        ZOOM_STEP.powf(f64::from(delta.y / notch)),
                        device(event.position),
                    )
                }
                false => Order::Scroll(device(-event.delta.pixel_delta(px(WHEEL_LINE), size))),
            }
        }
        PlatformInput::Pinch(event) => {
            Order::Zoom(1. + f64::from(event.delta), device(event.position))
        }
        PlatformInput::KeyDown(event) => Order::Key(key(&event.keystroke)?),
        _ => return None,
    })
}

/// A wheel's line, in px: GPUI gives three for a notch, and Windows' own viewers scroll about 100 px with one.
const WHEEL_LINE: f32 = 33.;
const ZOOM_STEP: f64 = 1.1;

/// Keys, and whether Ctrl is held with them. To add one: its row.
const KEYS: [(&str, bool, Key); 18] = [
    ("up", false, Key::Lines([0., -1.])),
    ("down", false, Key::Lines([0., 1.])),
    ("left", false, Key::Lines([-1., 0.])),
    ("right", false, Key::Lines([1., 0.])),
    ("pageup", false, Key::Views(-1.)),
    ("pagedown", false, Key::Views(1.)),
    ("space", false, Key::Views(1.)),
    ("home", false, Key::Start),
    ("end", false, Key::End),
    ("home", true, Key::Start),
    ("end", true, Key::End),
    ("=", true, Key::Zoom(ZOOM_STEP)),
    ("+", true, Key::Zoom(ZOOM_STEP)),
    ("-", true, Key::Zoom(1. / ZOOM_STEP)),
    ("0", true, Key::Fit),
    ("a", true, Key::SelectAll),
    ("c", true, Key::Copy),
    ("insert", true, Key::Copy),
];

fn key(stroke: &Keystroke) -> Option<Key> {
    let held = stroke.modifiers;
    if held.alt || held.platform {
        return None;
    }
    if held.shift && stroke.key == "space" {
        return Some(Key::Views(-1.));
    }
    KEYS.iter()
        .find(|(name, control, _)| *name == stroke.key && *control == held.control)
        .map(|(_, _, key)| *key)
}
