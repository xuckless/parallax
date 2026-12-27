// `press_key` and `type_character` are ported from longbridge/gpui-kit crates/kit/src/test.rs @ e226cb2, as
// `parallax::test` has them (LICENSE-GPUI-KIT). Copyright 2024 - 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE. Changed: no
// frame is drawn in between (the running app draws its own), and what nobody took is told.

//! Acts as input events: what the platform's window hands GPUI (`Window::dispatch_event`), the way `parallax::test` drives
//! a test window. Nothing here calls an element's handler.

use std::time::Duration;

use gpui::{
    AnyWindowHandle, App, AsyncApp, BackGestureEvent, BackGesturePhase, BackGestureSource,
    InputEvent, KeyDownEvent, KeyUpEvent, Keystroke, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, PlatformInput, Point, ScrollDelta, ScrollEvent, TouchEvent, TouchId,
    TouchPhase, Window, point, px,
};

use super::answer::with_window;
use crate::protocol::Failure;

/// Between two steps of a gesture: a frame at 60 Hz, so the app draws what a step changed before the next.
const STEP: Duration = Duration::from_millis(16);
/// How many moves a drag takes.
const DRAG_STEPS: u8 = 12;
/// A finger no touch screen reports.
const FINGER: TouchId = TouchId(u64::MAX);
/// How long past the app's own long-press time a finger stays.
const HOLD: Duration = Duration::from_millis(100);

/// What a tap and a drag are made with.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Pointer {
    Mouse,
    Finger,
}

/// The pointer people use on this target.
pub(super) const POINTER: Pointer = cfg_select! {
    any(target_os = "android", target_os = "ios") => Pointer::Finger,
    _ => Pointer::Mouse,
};

/// A step of a gesture.
#[derive(Clone, Copy)]
enum Step {
    Down,
    Move,
    Up,
}

impl Pointer {
    /// The event a step is, for a pointer pressed at `at`.
    fn event(self, step: Step, at: Point<Pixels>, window: &Window) -> PlatformInput {
        let modifiers = window.modifiers();
        let finger = |phase| TouchEvent::new(FINGER, phase, at).to_platform_input();
        match (self, step) {
            (Self::Finger, Step::Down) => finger(TouchPhase::Started),
            (Self::Finger, Step::Move) => finger(TouchPhase::Moved),
            (Self::Finger, Step::Up) => finger(TouchPhase::Ended),
            (Self::Mouse, Step::Down) => MouseDownEvent {
                button: MouseButton::Left,
                position: at,
                modifiers,
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            (Self::Mouse, Step::Move) => MouseMoveEvent {
                position: at,
                pressed_button: Some(MouseButton::Left),
                modifiers,
            }
            .to_platform_input(),
            (Self::Mouse, Step::Up) => MouseUpEvent {
                button: MouseButton::Left,
                position: at,
                modifiers,
                click_count: 1,
            }
            .to_platform_input(),
        }
    }
}

/// Presses at `from`, stays `hold`, moves to `to` when that is elsewhere, and lets go.
async fn gesture(
    pointer: Pointer,
    (from, to): (Point<Pixels>, Point<Pixels>),
    hold: Duration,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Result<(), Failure> {
    let clock = cx.background_executor().clone();
    if pointer == Pointer::Mouse {
        // A mouse is over what it presses before it presses it.
        with_window(window, cx, |window, cx| {
            let hover = MouseMoveEvent {
                position: from,
                pressed_button: None,
                modifiers: window.modifiers(),
            };
            window.dispatch_event(hover.to_platform_input(), cx);
        })?;
        clock.timer(STEP).await;
    }
    let send = |step, at, cx: &mut AsyncApp| {
        with_window(window, cx, |window, cx| {
            let event = pointer.event(step, at, window);
            window.dispatch_event(event, cx);
        })
    };
    send(Step::Down, from, cx)?;
    clock.timer(hold).await;
    if from != to {
        for step in 1..=DRAG_STEPS {
            let part = f32::from(step) / f32::from(DRAG_STEPS);
            let at = point(
                from.x + (to.x - from.x) * part,
                from.y + (to.y - from.y) * part,
            );
            send(Step::Move, at, cx)?;
            clock.timer(STEP).await;
        }
    }
    send(Step::Up, to, cx)
}

/// A click, or a finger's tap.
pub(super) async fn tap(
    at: Point<Pixels>,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Result<(), Failure> {
    gesture(POINTER, (at, at), STEP, window, cx).await
}

/// A finger that stays past the window's long-press time; also on a desktop, where only a finger long-presses.
pub(super) async fn long_press(
    at: Point<Pixels>,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Result<(), Failure> {
    let hold = with_window(window, cx, |window, _| {
        window.gesture_tuning().long_press_duration
    })?;
    gesture(Pointer::Finger, (at, at), hold + HOLD, window, cx).await
}

/// A drag with the target's own pointer.
pub(super) async fn drag(
    from: Point<Pixels>,
    to: Point<Pixels>,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Result<(), Failure> {
    gesture(POINTER, (from, to), STEP, window, cx).await
}

/// A wheel's turn at `at`, toward what is further `right` and `down`.
pub(super) fn scroll(
    at: Point<Pixels>,
    (right, down): (f32, f32),
    window: &mut Window,
    cx: &mut App,
) {
    let modifiers = window.modifiers();
    let hover = MouseMoveEvent {
        position: at,
        pressed_button: None,
        modifiers,
    };
    window.dispatch_event(hover.to_platform_input(), cx);
    // GPUI's deltas say where the content goes.
    let wheel = ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(-right), px(-down))),
        modifiers,
        ..Default::default()
    };
    window.dispatch_event(wheel.to_platform_input(), cx);
}

/// A key as GPUI writes it.
pub(super) fn keystroke(key: &str, cx: &App) -> Result<Keystroke, Failure> {
    Keystroke::parse_with_os(key, cx.platform_info().os).map_err(|error| Failure::BadKey {
        message: error.to_string(),
    })
}

/// A key pressed and let go; whether anything took it.
pub(super) fn press_key(key: Keystroke, window: &mut Window, cx: &mut App) -> bool {
    // GPUI's simulated IME supplies text for Enter and Tab. Native control
    // keys should only dispatch their bindings: an intentionally propagated
    // submit/completion action must not insert an extra newline afterward.
    let (key, taken) = if matches!(key.key.as_str(), "enter" | "tab") {
        let down = KeyDownEvent {
            keystroke: key.clone(),
            is_held: false,
            prefer_character_input: false,
        };
        let result = window.dispatch_event(down.to_platform_input(), cx);
        (key, !result.propagate)
    } else {
        let key = key.with_simulated_ime();
        (key.clone(), window.dispatch_keystroke(key, cx))
    };
    // Buttons activate on key-up, so every press must complete the pair even
    // if its key-down handler consumed the event or changed focus.
    let up = window.dispatch_event(KeyUpEvent { keystroke: key }.to_platform_input(), cx);
    taken || !up.propagate
}

/// Types `text` into what has the focus, a character at a time, `\n` as the Enter key.
pub(super) async fn type_text(
    text: &str,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Result<(), Failure> {
    let clock = cx.background_executor().clone();
    for character in text.chars() {
        let taken = with_window(window, cx, |window, cx| match character {
            '\n' => {
                let enter = keystroke("enter", cx)?;
                press_key(enter, window, cx);
                Ok(true)
            }
            _ => {
                let text = character.to_string();
                let mut key = keystroke(&text, cx)?;
                key.key_char = Some(text);
                Ok(window.dispatch_keystroke(key, cx))
            }
        })??;
        if !taken {
            return Err(Failure::NoFocus);
        }
        // The next character finds the field as this one's frame left it.
        clock.timer(STEP).await;
    }
    Ok(())
}

/// The system's back, as Android's key and button send it; whether the app takes it. When it does not, the system would
/// leave the app: that is told, not done.
pub(super) fn back(window: &mut Window, cx: &mut App) -> bool {
    let at = BackGestureEvent::key_press_position(window.viewport_size());
    if !window.framework_handles_back() {
        return false;
    }
    for (phase, progress) in [
        (BackGesturePhase::Started, 0.),
        (BackGesturePhase::Committed, 1.),
    ] {
        let event = BackGestureEvent::new(phase, at, progress, BackGestureSource::Key);
        window.dispatch_event(event.to_platform_input(), cx);
    }
    true
}
