//! What the person's mouse, wheel and keys do to a map (map.rs).
//!
//! Ported from maplibre/maplibre-gl-js src/ui/handler (the wheel's zoom, the keys, the double click) @
//! 7f8c5489e12a60171e63d2b6e505aec03a39c355. Copyright (c) 2023, MapLibre contributors; (c) 2020, Mapbox.
//! BSD-3-Clause, see third_party/maplibre-gl-js/LICENSE.

use parallax::gpui::{
    Keystroke, MouseButton, Pixels, PlatformInput, Point, ScrollDelta, ScrollSource,
};

use crate::MapViewProps;
use crate::map::{Hold, Key, Order};

/// What an event asks of the map, if anything. The wheel, pinches and keys its props forbid are the page's around it.
pub fn order(input: &PlatformInput, props: &MapViewProps) -> Option<Order> {
    let at = |at: Point<Pixels>| [at.x, at.y].map(|length| f64::from(f32::from(length)));
    Some(match input {
        PlatformInput::MouseDown(event) => {
            let hold = match (event.button, event.modifiers.control) {
                (MouseButton::Left, false) => Hold::Move,
                (MouseButton::Left, true) | (MouseButton::Right, _) => Hold::Turn,
                _ => return None,
            };
            let at = at(event.position);
            // The first click of two was a tap already.
            match event.click_count == 2 && hold == Hold::Move {
                true => {
                    let by = if event.modifiers.shift { 0.5 } else { 2. };
                    Order::Closer(by, at, true)
                }
                false => Order::Press(at, hold),
            }
        }
        PlatformInput::MouseMove(event) if event.pressed_button.is_some() => {
            Order::Drag(at(event.position))
        }
        PlatformInput::MouseUp(event) => Order::Release(at(event.position)),
        PlatformInput::Scroll(event) => match (event.source, event.delta) {
            (ScrollSource::Touch, ScrollDelta::Pixels(_)) if !props.scroll_gesture_enabled => {
                return None;
            }
            (ScrollSource::Touch, ScrollDelta::Pixels(by)) => Order::Pan(at(by)),
            (_, delta) => {
                let (by, rate) = match delta {
                    ScrollDelta::Lines(lines) => (lines.y * WHEEL_LINE, WHEEL_RATE),
                    // Windows set to scroll a page per notch: a notch.
                    ScrollDelta::Pages(pages) => (pages.y * 3. * WHEEL_LINE, WHEEL_RATE),
                    ScrollDelta::Pixels(pixels) => (f32::from(pixels.y), TOUCHPAD_RATE),
                };
                // A wheel turned only sideways is no zoom.
                if !props.zoom_gesture_enabled || by == 0. {
                    return None;
                }
                Order::Closer(closer(f64::from(by) * rate), at(event.position), false)
            }
        },
        PlatformInput::Pinch(_) if !props.zoom_gesture_enabled => return None,
        PlatformInput::Pinch(event) => {
            Order::Closer(1. + f64::from(event.delta), at(event.position), false)
        }
        PlatformInput::KeyDown(event) => {
            let key = key(&event.keystroke)?;
            let may = match key {
                Key::Pan(_) => props.scroll_gesture_enabled,
                Key::Closer(_) => props.zoom_gesture_enabled,
                Key::Turn(_) => props.rotate_gesture_enabled,
                Key::Tilt(_) => props.pitch_gesture_enabled,
            };
            may.then_some(Order::Key(key))?
        }
        _ => return None,
    })
}

/// A wheel's line in px (a notch is three, 100 px, in browsers on Windows), and how much of a zoom step a px is: MapLibre
/// GL JS' `wheelZoomRate` and `defaultZoomRate`.
const WHEEL_LINE: f32 = 100. / 3.;
const WHEEL_RATE: f64 = 1. / 450.;
const TOUCHPAD_RATE: f64 = 1. / 100.;

/// MapLibre GL JS' curve from a wheel's turn to a scale: gentle, and never more than twice at once.
fn closer(turn: f64) -> f64 {
    let scale = 2. / (1. + (-turn.abs()).exp());
    match turn < 0. {
        true => 1. / scale,
        false => scale,
    }
}

/// MapLibre GL JS' keys, and whether Shift is held with them. To add one: its row.
const KEYS: [(&str, bool, Key); 14] = [
    ("left", false, Key::Pan([100., 0.])),
    ("right", false, Key::Pan([-100., 0.])),
    ("up", false, Key::Pan([0., 100.])),
    ("down", false, Key::Pan([0., -100.])),
    ("left", true, Key::Turn(-15.)),
    ("right", true, Key::Turn(15.)),
    ("up", true, Key::Tilt(10.)),
    ("down", true, Key::Tilt(-10.)),
    ("=", false, Key::Closer(2.)),
    ("=", true, Key::Closer(4.)),
    ("+", false, Key::Closer(2.)),
    ("+", true, Key::Closer(4.)),
    ("-", false, Key::Closer(0.5)),
    ("-", true, Key::Closer(0.25)),
];

fn key(stroke: &Keystroke) -> Option<Key> {
    let held = stroke.modifiers;
    if held.control || held.alt || held.platform {
        return None;
    }
    KEYS.iter()
        .find(|(name, shift, _)| *name == stroke.key && *shift == held.shift)
        .map(|(_, _, key)| *key)
}
