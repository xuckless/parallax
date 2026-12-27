//! A viewport's gestures, for its orbit camera: the mouse, a finger, two, the wheel and the trackpad.

use parallax::gpui::{
    App, Bounds, Div, Entity, Hitbox, HitboxBehavior, InteractiveElement as _, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent, Pixels, Point, ScrollDelta,
    ScrollEvent, ScrollSource, TouchDragEvent, TouchDragKind, TouchDragStart, TouchEvent, TouchId,
    TouchPhase, Window,
};

use crate::{OrbitCamera, Viewport3d};

/// What holds the camera.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub enum Held {
    #[default]
    Free,
    /// By the mouse, last seen at `at`.
    Mouse {
        at: Point<Pixels>,
        button: MouseButton,
        moves: Moves,
    },
    /// Fingers on it: one orbits, two pan and zoom. The first may yet scroll the page or tap; until its drag wins it
    /// stands still here.
    Fingers([Option<Finger>; 2]),
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Finger {
    id: TouchId,
    at: Point<Pixels>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Moves {
    Orbit,
    Pan,
}

/// Mouse button × shift → what its drag does.
fn moves(event: &MouseDownEvent) -> Option<Moves> {
    match (event.button, event.modifiers.shift) {
        (MouseButton::Left, false) => Some(Moves::Orbit),
        (MouseButton::Left, true) | (MouseButton::Right | MouseButton::Middle, _) => {
            Some(Moves::Pan)
        }
        _ => None,
    }
}

/// Every way a finger can move, so that the viewport takes the drag and not what scrolls around it (as zoom_view.rs in
/// parallax-widgets).
const DRAGS: [TouchDragKind; 3] = [
    TouchDragKind::Pan,
    TouchDragKind::Horizontal,
    TouchDragKind::Vertical,
];

fn pair(by: Point<Pixels>) -> [f32; 2] {
    [by.x.into(), by.y.into()]
}

/// `div` hearing what goes to the element under the pointer.
pub fn listen(div: Div, viewport: &Entity<Viewport3d>) -> Div {
    let down = [MouseButton::Left, MouseButton::Right, MouseButton::Middle];
    let div = down.into_iter().fold(div, |div, button| {
        let viewport = viewport.clone();
        div.on_mouse_down(button, move |event, window, cx| {
            // A finger comes as a drag of its own.
            if window.last_input_was_touch() {
                return;
            }
            if let Some(moves) = moves(event) {
                viewport.update(cx, |viewport, _| {
                    viewport.held = Held::Mouse {
                        at: event.position,
                        button: event.button,
                        moves,
                    };
                });
            }
        })
    });
    let (wheel, pinch) = (viewport.clone(), viewport.clone());
    div.on_scroll(move |event: &ScrollEvent, _, cx| {
        // What a finger does is a drag here.
        if event.source == ScrollSource::Touch {
            return;
        }
        turn(&wheel, cx, |camera, _, _| match event.delta {
            ScrollDelta::Lines(lines) => camera.zoom(lines.y),
            ScrollDelta::Pages(pages) => camera.zoom(pages.y),
            ScrollDelta::Pixels(pixels) => camera.zoom_precise(pixels.y.into()),
        });
        cx.stop_propagation();
    })
    .on_pinch(move |event: &PinchEvent, _, cx| {
        // A trackpad's: two fingers on a screen are followed below.
        if event.touch.is_some() {
            return;
        }
        turn(&pinch, cx, |camera, _, _| camera.magnify(1. + event.delta));
        cx.stop_propagation();
    })
}

/// The hitbox of [`follow`], in prepaint.
pub fn hitbox(bounds: Bounds<Pixels>, window: &mut Window) -> Hitbox {
    window.insert_hitbox(bounds, HitboxBehavior::Normal)
}

/// Follows a held mouse anywhere in the window and takes a finger's drag; called as the viewport is painted.
pub fn follow(viewport: &Entity<Viewport3d>, hitbox: Hitbox, window: &mut Window) {
    let moved = viewport.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        let Held::Mouse { at, button, moves } = moved.read(cx).held else {
            return;
        };
        if !phase.bubble() {
            return;
        }
        // Let go outside the window, where nobody heard it.
        let free = event.pressed_button != Some(button);
        let window = pair(window.viewport_size().into());
        turn(&moved, cx, |camera, held, bounds| {
            let by = pair(event.position - at);
            *held = match free {
                true => Held::Free,
                false => {
                    match moves {
                        Moves::Orbit => camera.orbit(by, window),
                        Moves::Pan => camera.pan(by, pair(bounds.size.into())),
                    }
                    Held::Mouse {
                        at: event.position,
                        button,
                        moves,
                    }
                }
            };
        });
    });
    let up = viewport.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        let held = up.read(cx).held;
        if phase.bubble() && matches!(held, Held::Mouse { button, .. } if button == event.button) {
            up.update(cx, |viewport, _| viewport.held = Held::Free);
        }
    });
    // The first finger is GPUI's to judge: the viewport competes for its drag. One that joins it is claimed, since the
    // window tells the moves of no other.
    let (drag, over) = (viewport.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
        if !phase.bubble() {
            return;
        }
        let Some(id) = window.current_touch_id() else {
            return;
        };
        match (event.phase, event.start) {
            (TouchPhase::Started, TouchDragStart::Down) => {
                if over.is_hovered(window) && !window.default_prevented() {
                    for kind in DRAGS {
                        window.compete_for_touch_drag(kind);
                    }
                }
            }
            (phase, _) => {
                if follow_finger(&drag, id, event.position, phase, window, cx) {
                    cx.stop_propagation();
                }
            }
        }
    });
    let owner = ("parallax-3d", viewport.entity_id());
    let owner = window.with_global_id(owner.into(), |owner, _| owner.clone());
    let touched = viewport.clone();
    window.on_mouse_event(move |event: &TouchEvent, phase, window, cx| {
        if !phase.bubble() {
            return;
        }
        if event.phase != TouchPhase::Started {
            follow_finger(&touched, event.id, event.position, event.phase, window, cx);
            return;
        }
        if !hitbox.is_hovered(window) || window.default_prevented() {
            return;
        }
        let mut fingers = match touched.read(cx).held {
            Held::Fingers(fingers) => still_down(fingers, window),
            Held::Free => [None; 2],
            Held::Mouse { .. } => return,
        };
        let joins = fingers.iter().any(Option::is_some);
        if let Some(free) = fingers.iter_mut().find(|finger| finger.is_none()) {
            *free = Some(Finger {
                id: event.id,
                at: event.position,
            });
            touched.update(cx, |viewport, _| viewport.held = Held::Fingers(fingers));
            if joins {
                window.claim_touch(event.id, &owner);
            }
        }
    });
}

/// `fingers` without those that tapped or scrolled the page and are gone: nobody says so.
fn still_down(fingers: [Option<Finger>; 2], window: &Window) -> [Option<Finger>; 2] {
    fingers.map(|finger| finger.filter(|finger| window.is_touch_down(finger.id)))
}

/// Moves the camera with finger `id`, now at `at`; whether it is one of the viewport's.
fn follow_finger(
    viewport: &Entity<Viewport3d>,
    id: TouchId,
    at: Point<Pixels>,
    phase: TouchPhase,
    window: &Window,
    cx: &mut App,
) -> bool {
    let Held::Fingers(fingers) = viewport.read(cx).held else {
        return false;
    };
    let is_own = |finger: &Option<Finger>| finger.is_some_and(|finger| finger.id == id);
    let Some(own) = fingers.iter().position(is_own) else {
        return false;
    };
    let mut before = still_down(fingers, window);
    before[own] = fingers[own];
    let mut now = before;
    now[own] = match phase {
        TouchPhase::Started | TouchPhase::Moved => Some(Finger { id, at }),
        TouchPhase::Ended | TouchPhase::Cancelled => None,
    };
    // Its drag just won: what it moved until then stays out, so nothing jumps.
    let moved = phase == TouchPhase::Moved;
    let size = pair(window.viewport_size().into());
    turn(viewport, cx, |camera, held, bounds| {
        match (before, now) {
            ([Some(a), Some(b)], [Some(c), Some(d)]) if moved => {
                let by = (c.at + d.at - a.at - b.at) / 2.;
                camera.pan(pair(by), pair(bounds.size.into()));
                let apart = [(a.at - b.at).magnitude(), (c.at - d.at).magnitude()];
                if apart[0] > 0. && apart[1] > 0. {
                    camera.magnify((apart[1] / apart[0]) as f32);
                }
            }
            ([Some(a), None], [Some(b), None]) | ([None, Some(a)], [None, Some(b)]) if moved => {
                camera.orbit(pair(b.at - a.at), size);
            }
            _ => {}
        }
        *held = match now {
            [None, None] => Held::Free,
            fingers => Held::Fingers(fingers),
        };
    });
    true
}

/// Changes the viewport's orbit camera and what holds it, and draws again.
fn turn(
    viewport: &Entity<Viewport3d>,
    cx: &mut App,
    change: impl FnOnce(&mut OrbitCamera, &mut Held, Bounds<Pixels>),
) {
    viewport.update(cx, |viewport, cx| {
        let Viewport3d {
            orbit,
            held,
            bounds,
            ..
        } = viewport;
        if let Some(camera) = orbit {
            change(camera, held, *bounds);
            cx.notify();
        }
    });
}
