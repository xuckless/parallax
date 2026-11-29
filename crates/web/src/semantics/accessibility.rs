// Ported from flutter/flutter engine/src/flutter/lib/web_ui/lib/src/engine/semantics/accessibility.dart and
// `EngineSemantics._initializeAccessibilityAnnouncementHost` (semantics.dart) @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.

//! Verbal announcements through two hidden `aria-live` regions, polite and assertive. Dropped: `handleMessage` (the
//! `flutter/accessibility` channel); live regions call [`AccessibilityAnnouncements::announce`] directly.

use super::dom::{append, create, set_attribute, set_style};
use std::time::Duration;
use wasm_bindgen::{JsCast, closure::Closure};

/// The tag name for the accessibility announcements host.
pub const ANNOUNCEMENTS_HOST_TAG: &str = "px-announcement-host";

/// Determines the assertiveness level of the accessibility announcement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Assertiveness {
    Polite,
    Assertive,
}

/// Duration for which a live message will be present in the DOM for the screen reader to announce it.
pub const LIVE_MESSAGE_DURATION: Duration = Duration::from_millis(300);

/// Makes accessibility announcements using `aria-live` DOM elements.
pub struct AccessibilityAnnouncements {
    host: web_sys::HtmlElement,
    polite_element: web_sys::HtmlElement,
    assertive_element: web_sys::HtmlElement,
    /// Whether to append a space at the end of the message, so that the same message announced twice still changes
    /// the region's text (a screen reader reads changes only).
    append_space: std::cell::Cell<bool>,
}

impl AccessibilityAnnouncements {
    /// The host (`<px-announcement-host>`, last in the body) with its two regions.
    pub fn new(document: &web_sys::Document) -> Option<Self> {
        let host = create(document, ANNOUNCEMENTS_HOST_TAG)?;
        let polite_element = create_element(document, Assertiveness::Polite)?;
        let assertive_element = create_element(document, Assertiveness::Assertive)?;
        append(&host, &polite_element);
        append(&host, &assertive_element);
        append(&document.body()?, &host);
        Some(Self {
            host,
            polite_element,
            assertive_element,
            append_space: std::cell::Cell::new(false),
        })
    }

    pub fn aria_live_element_for(&self, assertiveness: Assertiveness) -> &web_sys::HtmlElement {
        match assertiveness {
            Assertiveness::Polite => &self.polite_element,
            Assertiveness::Assertive => &self.assertive_element,
        }
    }

    /// Makes an accessibility announcement using an `aria-live` element.
    ///
    /// If a modal dialog is open, the region moves into it for the time of the message, as screen readers ignore
    /// live regions outside a modal.
    pub fn announce(&self, message: &str, assertiveness: Assertiveness) {
        let Some(window) = web_sys::window() else {
            return;
        };
        let modal_dialog = find_topmost_modal_dialog(&window);
        let aria_live_element = self.aria_live_element_for(assertiveness).clone();
        let original_parent = aria_live_element.parent_element();
        if let (Some(modal_dialog), Some(_)) = (&modal_dialog, &original_parent) {
            append(modal_dialog, &aria_live_element);
        }
        let append_space = self.append_space.get();
        let message_text = match append_space {
            true => format!("{message}\u{00A0}"),
            false => message.to_string(),
        };
        self.append_space.set(!append_space);
        // Set the text in a separate task, so the screen reader sees a change after the region exists.
        let element = aria_live_element.clone();
        set_timeout(&window, Duration::ZERO, move || {
            element.set_text_content(Some(&message_text))
        });
        set_timeout(&window, LIVE_MESSAGE_DURATION, move || {
            aria_live_element.set_text_content(Some(""));
            if let (Some(_), Some(original_parent)) = (&modal_dialog, &original_parent) {
                append(original_parent, &aria_live_element);
            }
        });
    }
}

impl Drop for AccessibilityAnnouncements {
    fn drop(&mut self) {
        self.host.remove();
    }
}

fn find_topmost_modal_dialog(window: &web_sys::Window) -> Option<web_sys::Element> {
    let modal_elements = window
        .document()?
        .query_selector_all("[aria-modal=\"true\"]")
        .ok()?;
    let last = modal_elements.length().checked_sub(1)?;
    modal_elements.item(last)?.dyn_into().ok()
}

fn create_element(
    document: &web_sys::Document,
    assertiveness: Assertiveness,
) -> Option<web_sys::HtmlElement> {
    let aria_live_value = match assertiveness {
        Assertiveness::Assertive => "assertive",
        Assertiveness::Polite => "polite",
    };
    let live_region = create(document, &format!("px-announcement-{aria_live_value}"))?;
    for (property, value) in [
        ("position", "fixed"),
        ("overflow", "hidden"),
        ("transform", "translate(-99999px, -99999px)"),
        ("width", "1px"),
        ("height", "1px"),
    ] {
        set_style(&live_region, property, value);
    }
    set_attribute(&live_region, "aria-live", aria_live_value);
    Some(live_region)
}

fn set_timeout(window: &web_sys::Window, delay: Duration, callback: impl FnOnce() + 'static) {
    let callback = Closure::once_into_js(callback);
    let millis = i32::try_from(delay.as_millis()).unwrap_or(i32::MAX);
    if let Err(error) = window
        .set_timeout_with_callback_and_timeout_and_arguments_0(callback.unchecked_ref(), millis)
    {
        log::warn!("semantics: cannot schedule an announcement: {error:?}");
    }
}
