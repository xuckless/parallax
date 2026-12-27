// Ported from flutter/flutter engine/src/flutter/lib/web_ui/lib/src/engine/semantics/semantics_helper.dart
// (`SemanticsEnabler`, `DesktopSemanticsEnabler`, `MobileSemanticsEnabler`), and the decision cases of
// test/engine/semantics/semantics_helper_test.dart @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014
// The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! Turning semantics on when a screen reader is there. Browsers do not say whether one is, so the page carries a
//! placeholder only assistive technology finds: on desktop a 1×1 "Enable accessibility" button just outside the
//! page; on mobile a button covering the view, activated by a tap exactly at its centre (where VoiceOver and
//! TalkBack tap). Activating it turns semantics on and removes it.
//!
//! Flutter's pointer binding hands the enabler every pointer event first; here a capture listener on the document
//! does, and stops the events it consumes before GPUI's canvas sees them. Dropped: one placeholder per view
//! (multi-view; one GPUI web window, one placeholder) and `updatePlaceholderLabel`.

use std::time::Duration;

/// The placeholder's label: Flutter's `ui_web.accessibilityPlaceholderMessage`.
pub const ACCESSIBILITY_PLACEHOLDER_MESSAGE: &str = "Enable accessibility";

/// The number of events we're willing to wait for before we give up on activating semantics on mobile.
pub const MAX_SEMANTICS_ACTIVATION_ATTEMPTS: u32 = 20;

/// After a placeholder activation, the time during which the activation counts as one.
pub const PERIOD_TO_CONSUME_EVENTS: Duration = Duration::from_millis(300);

/// The events the desktop enabler looks at. In touch screen laptops, the touch is received as a mouse click.
pub const DESKTOP_INTERESTING_EVENT_TYPES: [&str; 7] = [
    "click",
    "keyup",
    "keydown",
    "mouseup",
    "mousedown",
    "pointerdown",
    "pointerup",
];

/// The events the mobile enabler looks at: iOS Safari sends `pointer` events, older ones `touch` events.
pub const MOBILE_INTERESTING_EVENT_TYPES: [&str; 6] = [
    "click",
    "touchstart",
    "touchend",
    "pointerdown",
    "pointermove",
    "pointerup",
];

/// Which enabler a browser gets: Flutter's `ui_web.browser.isDesktop`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnablerKind {
    Desktop,
    /// WebKit (Safari, every iOS browser) removes the placeholder only at the end of a gesture.
    Mobile {
        webkit: bool,
    },
}

impl EnablerKind {
    pub fn for_browser(os: gpui::OperatingSystem, webkit: bool) -> Self {
        match os {
            gpui::OperatingSystem::Ios | gpui::OperatingSystem::Android => {
                EnablerKind::Mobile { webkit }
            }
            gpui::OperatingSystem::Mac
            | gpui::OperatingSystem::Windows
            | gpui::OperatingSystem::Linux
            | gpui::OperatingSystem::FreeBsd
            | gpui::OperatingSystem::Illumos
            | gpui::OperatingSystem::Unknown => EnablerKind::Desktop,
        }
    }
}

/// The mobile enabler's progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MobileState {
    /// Counting the events that did not activate it.
    Waiting { attempts: u32 },
    /// Activated (semantics turns on when the timer fires), or given up on: the placeholder goes at the next event
    /// that may end a gesture.
    PlaceholderRemovalScheduled,
}

/// An enabler's kind with its progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnablerState {
    kind: EnablerKind,
    mobile: MobileState,
}

impl EnablerState {
    pub fn new(kind: EnablerKind) -> Self {
        Self {
            kind,
            mobile: MobileState::Waiting { attempts: 0 },
        }
    }
}

/// What an event means to the enabler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Let it through to GPUI.
    Forward,
    /// Turn semantics on now (desktop) and stop the event.
    Enable,
    /// Turn semantics on after [`PERIOD_TO_CONSUME_EVENTS`] (mobile) and stop the event.
    EnableAfterPeriod,
    /// Remove the placeholder and let the event through.
    RemovePlaceholder,
}

/// `shouldEnableSemantics` then `tryEnableSemantics` for one event, without the DOM. `on_placeholder`: desktop, the
/// event's target is the placeholder; mobile, the event landed within a pixel of the placeholder's centre.
pub fn try_enable_semantics(
    state: &mut EnablerState,
    event_type: &str,
    is_tab_key: bool,
    on_placeholder: bool,
) -> Verdict {
    // Simply tabbing into the placeholder element should not cause semantics to be enabled. The user should
    // actually click on the placeholder.
    if is_tab_key {
        return Verdict::Forward;
    }
    let webkit = match state.kind {
        EnablerKind::Desktop => {
            return match DESKTOP_INTERESTING_EVENT_TYPES.contains(&event_type) && on_placeholder {
                true => Verdict::Enable,
                false => Verdict::Forward,
            };
        }
        EnablerKind::Mobile { webkit } => webkit,
    };
    match state.mobile {
        MobileState::PlaceholderRemovalScheduled => {
            // The event type can also be click for VoiceOver.
            match !webkit || matches!(event_type, "touchend" | "pointerup" | "click") {
                true => Verdict::RemovePlaceholder,
                false => Verdict::Forward,
            }
        }
        MobileState::Waiting { attempts } => {
            let attempts = attempts + 1;
            if attempts >= MAX_SEMANTICS_ACTIVATION_ATTEMPTS {
                // We have received multiple user events, none of which resulted in semantics activation. This is a
                // signal that the user is not interested in semantics, and so we will stop waiting for it.
                state.mobile = MobileState::PlaceholderRemovalScheduled;
                return Verdict::Forward;
            }
            state.mobile = MobileState::Waiting { attempts };
            // `pointermove` counts as an attempt but carries no activation point.
            let activating =
                MOBILE_INTERESTING_EVENT_TYPES.contains(&event_type) && event_type != "pointermove";
            if !activating || !on_placeholder {
                return Verdict::Forward;
            }
            state.mobile = MobileState::PlaceholderRemovalScheduled;
            Verdict::EnableAfterPeriod
        }
    }
}

/// Whether `point` is within a pixel of `rect`'s centre: where VoiceOver and TalkBack land a tap. A user's finger
/// could land there too, but the chance is very small, and the worst case is an app with semantics on.
pub fn is_at_centre(point: (f64, f64), rect: (f64, f64, f64, f64)) -> bool {
    let (left, top, right, bottom) = rect;
    let mid_x = left + (right - left) / 2.0;
    let mid_y = top + (bottom - top) / 2.0;
    let (delta_x, delta_y) = (point.0 - mid_x, point.1 - mid_y);
    delta_x * delta_x + delta_y * delta_y < 1.0
}

#[cfg(target_family = "wasm")]
pub use self::dom::SemanticsEnabler;

#[cfg(target_family = "wasm")]
mod dom {
    use super::{
        ACCESSIBILITY_PLACEHOLDER_MESSAGE, DESKTOP_INTERESTING_EVENT_TYPES, EnablerKind,
        EnablerState, MOBILE_INTERESTING_EVENT_TYPES, PERIOD_TO_CONSUME_EVENTS, Verdict,
        is_at_centre, try_enable_semantics,
    };
    use crate::semantics::dom::{
        Listener, append, create, place_on_canvas, set_attribute, set_style,
    };
    use std::{cell::RefCell, rc::Rc, time::Duration};
    use wasm_bindgen::{JsCast, closure::Closure};

    type Timer = Rc<RefCell<Option<(i32, Closure<dyn FnMut()>)>>>;

    /// A placeholder on the page and the listeners that watch for its activation. Dropping it removes both.
    pub struct SemanticsEnabler {
        kind: EnablerKind,
        placeholder: web_sys::HtmlElement,
        _listeners: Vec<Listener>,
        /// The mobile activation's timer handle and callback, cancelled on drop.
        timer: Timer,
    }

    impl SemanticsEnabler {
        /// Shows the placeholder for `canvas`; `enable` runs once the user activates it (from a DOM event, never
        /// inside GPUI).
        pub fn new(
            kind: EnablerKind,
            canvas: &web_sys::HtmlCanvasElement,
            enable: Rc<dyn Fn()>,
        ) -> Option<Self> {
            let document = canvas.owner_document()?;
            let placeholder = prepare_accessibility_placeholder(&document, kind)?;
            match kind {
                // The placeholder sits just outside the viewport so only AT can reach it.
                EnablerKind::Desktop => append(&document.body()?, &placeholder),
                // Before the canvas; it covers the canvas so that the user can find it by touch exploration
                // anywhere in the app.
                EnablerKind::Mobile { .. } => {
                    canvas
                        .parent_node()?
                        .insert_before(&placeholder, Some(canvas))
                        .ok()?;
                }
            }
            let state = Rc::new(RefCell::new(EnablerState::new(kind)));
            let timer: Timer = Rc::new(RefCell::new(None));
            let event_types: &[&'static str] = match kind {
                EnablerKind::Desktop => &DESKTOP_INTERESTING_EVENT_TYPES,
                EnablerKind::Mobile { .. } => &MOBILE_INTERESTING_EVENT_TYPES,
            };
            let listeners = event_types
                .iter()
                .map(|event_type| {
                    let (placeholder, state, enable, timer) = (
                        placeholder.clone(),
                        state.clone(),
                        enable.clone(),
                        timer.clone(),
                    );
                    Listener::capture(&document, event_type, move |event| {
                        let on_placeholder = match kind {
                            EnablerKind::Desktop => {
                                let placeholder: &web_sys::EventTarget = placeholder.as_ref();
                                event.target().as_ref() == Some(placeholder)
                            }
                            EnablerKind::Mobile { .. } => {
                                activation_point(&event).is_some_and(|point| {
                                    let rect = placeholder.get_bounding_client_rect();
                                    is_at_centre(
                                        point,
                                        (rect.left(), rect.top(), rect.right(), rect.bottom()),
                                    )
                                })
                            }
                        };
                        let is_tab_key = event
                            .dyn_ref::<web_sys::KeyboardEvent>()
                            .is_some_and(|key| key.key() == "Tab");
                        let Ok(mut state) = state.try_borrow_mut() else {
                            return;
                        };
                        match try_enable_semantics(
                            &mut state,
                            &event.type_(),
                            is_tab_key,
                            on_placeholder,
                        ) {
                            Verdict::Forward => {}
                            Verdict::Enable => {
                                consume(&event);
                                enable();
                            }
                            Verdict::EnableAfterPeriod => {
                                consume(&event);
                                schedule(&timer, PERIOD_TO_CONSUME_EVENTS, enable.clone());
                            }
                            Verdict::RemovePlaceholder => placeholder.remove(),
                        }
                    })
                })
                .collect();
            let enabler = Self {
                kind,
                placeholder,
                _listeners: listeners,
                timer,
            };
            enabler.follow_canvas(canvas);
            Some(enabler)
        }

        /// Keeps a mobile placeholder over the canvas's box.
        pub fn follow_canvas(&self, canvas: &web_sys::HtmlCanvasElement) {
            match self.kind {
                EnablerKind::Desktop => {}
                EnablerKind::Mobile { .. } => {
                    let canvas_box = canvas.get_bounding_client_rect();
                    set_style(
                        &self.placeholder,
                        "width",
                        &format!("{}px", canvas_box.width()),
                    );
                    set_style(
                        &self.placeholder,
                        "height",
                        &format!("{}px", canvas_box.height()),
                    );
                    place_on_canvas(&self.placeholder, canvas);
                }
            }
        }
    }

    impl Drop for SemanticsEnabler {
        fn drop(&mut self) {
            if let Some((handle, _)) = self.timer.borrow_mut().take()
                && let Some(window) = web_sys::window()
            {
                window.clear_timeout_with_handle(handle);
            }
            self.placeholder.remove();
        }
    }

    fn consume(event: &web_sys::Event) {
        event.stop_immediate_propagation();
        event.prevent_default();
    }

    /// Client coordinates (the placeholder's rect is in the viewport too) of a click, touch or pointer event.
    fn activation_point(event: &web_sys::Event) -> Option<(f64, f64)> {
        if let Some(touch_event) = event.dyn_ref::<web_sys::TouchEvent>() {
            let touch = touch_event.changed_touches().get(0)?;
            return Some((f64::from(touch.client_x()), f64::from(touch.client_y())));
        }
        let mouse = event.dyn_ref::<web_sys::MouseEvent>()?;
        Some((f64::from(mouse.client_x()), f64::from(mouse.client_y())))
    }

    fn schedule(timer: &Timer, delay: Duration, enable: Rc<dyn Fn()>) {
        let Some(window) = web_sys::window() else {
            return;
        };
        if let Some((old, _)) = timer.borrow_mut().take() {
            window.clear_timeout_with_handle(old);
        }
        let slot = Rc::downgrade(timer);
        let closure = Closure::wrap(Box::new(move || {
            if let Some(slot) = slot.upgrade() {
                drop(slot.borrow_mut().take());
            }
            enable();
        }) as Box<dyn FnMut()>);
        let millis = i32::try_from(delay.as_millis()).unwrap_or(i32::MAX);
        if let Ok(handle) = window.set_timeout_with_callback_and_timeout_and_arguments_0(
            closure.as_ref().unchecked_ref(),
            millis,
        ) {
            *timer.borrow_mut() = Some((handle, closure));
        }
    }

    /// `_prepareAccessibilityPlaceholder`.
    fn prepare_accessibility_placeholder(
        document: &web_sys::Document,
        kind: EnablerKind,
    ) -> Option<web_sys::HtmlElement> {
        let placeholder = create(document, "px-semantics-placeholder")?;
        set_attribute(&placeholder, "role", "button");
        set_attribute(
            &placeholder,
            "aria-label",
            ACCESSIBILITY_PLACEHOLDER_MESSAGE,
        );
        let styles: &[(&str, &str)] = match kind {
            EnablerKind::Desktop => {
                // 'aria-live' will make sure that the content is announced to the assistive technology user as
                // soon as the page receives focus. 'tabindex' makes sure the button is the first target of tab.
                set_attribute(&placeholder, "aria-live", "polite");
                set_attribute(&placeholder, "tabindex", "0");
                &[
                    ("position", "absolute"),
                    ("left", "-1px"),
                    ("top", "-1px"),
                    ("width", "1px"),
                    ("height", "1px"),
                ]
            }
            // Positioned, it paints above GPUI's (unpositioned) canvas whatever the order, so a finger's tap would
            // land on it and never reach GPUI's listeners: it takes no pointer events. Touch exploration still finds
            // it (assistive technology ignores `pointer-events`), and its activation is judged by where the tap
            // lands, from the document's capture listener.
            EnablerKind::Mobile { .. } => &[("position", "absolute"), ("pointer-events", "none")],
        };
        for (property, value) in styles {
            set_style(&placeholder, property, value);
        }
        Some(placeholder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `semantics_helper_test.dart`'s decision cases (and the source's own branches), as (name, enabler, events as
    /// (type, Tab key, on the placeholder), verdicts).
    #[test]
    fn enabler_decisions() {
        let desktop = EnablerKind::Desktop;
        let mobile = EnablerKind::Mobile { webkit: false };
        let safari = EnablerKind::Mobile { webkit: true };
        type Event = (&'static str, bool, bool);
        let rows: [(&str, EnablerKind, Vec<Event>, Vec<Verdict>); 8] = [
            (
                "DesktopSemanticsEnabler: Not relevant events should be forwarded to the framework",
                desktop,
                vec![("mousemove", false, true), ("pointermove", false, true)],
                vec![Verdict::Forward, Verdict::Forward],
            ),
            (
                "DesktopSemanticsEnabler: Tab key should not enable semantics (Enter may)",
                desktop,
                vec![("keydown", true, true), ("keydown", false, true)],
                vec![Verdict::Forward, Verdict::Enable],
            ),
            (
                "DesktopSemanticsEnabler: Relevant events targeting placeholder should not be forwarded to the framework",
                desktop,
                vec![("mousedown", false, true)],
                vec![Verdict::Enable],
            ),
            (
                "desktop: a click elsewhere is forwarded",
                desktop,
                vec![("click", false, false)],
                vec![Verdict::Forward],
            ),
            (
                "MobileSemanticsEnabler: Non-relevant events should be forwarded to the framework",
                mobile,
                vec![("pointermove", false, true)],
                vec![Verdict::Forward],
            ),
            (
                "MobileSemanticsEnabler: Enables semantics when receiving a relevant event (off centre, then centre)",
                mobile,
                vec![("click", false, false), ("click", false, true)],
                vec![Verdict::Forward, Verdict::EnableAfterPeriod],
            ),
            (
                "mobile: after activation the next event removes the placeholder",
                mobile,
                vec![("pointerdown", false, true), ("pointermove", false, true)],
                vec![Verdict::EnableAfterPeriod, Verdict::RemovePlaceholder],
            ),
            (
                "webkit: the placeholder stays until the gesture ends",
                safari,
                vec![
                    ("pointerdown", false, true),
                    ("pointermove", false, true),
                    ("pointerup", false, true),
                ],
                vec![
                    Verdict::EnableAfterPeriod,
                    Verdict::Forward,
                    Verdict::RemovePlaceholder,
                ],
            ),
        ];
        for (name, kind, events, expected) in rows {
            let mut state = EnablerState::new(kind);
            let verdicts: Vec<Verdict> = events
                .iter()
                .map(|(event_type, tab, on)| {
                    try_enable_semantics(&mut state, event_type, *tab, *on)
                })
                .collect();
            assert_eq!(verdicts, expected, "{name}");
        }
    }

    #[test]
    fn mobile_gives_up_after_max_attempts() {
        let mut state = EnablerState::new(EnablerKind::Mobile { webkit: false });
        for attempt in 1..MAX_SEMANTICS_ACTIVATION_ATTEMPTS {
            assert_eq!(
                try_enable_semantics(&mut state, "pointerdown", false, false),
                Verdict::Forward,
                "{attempt}"
            );
        }
        assert_eq!(
            try_enable_semantics(&mut state, "pointerdown", false, true),
            Verdict::Forward,
            "gave up"
        );
        assert_eq!(
            try_enable_semantics(&mut state, "pointerup", false, true),
            Verdict::RemovePlaceholder
        );
    }

    #[test]
    fn centre_is_within_a_pixel() {
        assert!(is_at_centre((50.0, 25.0), (0.0, 0.0, 100.0, 50.0)));
        assert!(is_at_centre((50.5, 25.5), (0.0, 0.0, 100.0, 50.0)));
        assert!(!is_at_centre((51.0, 25.0), (0.0, 0.0, 100.0, 50.0)));
    }
}
