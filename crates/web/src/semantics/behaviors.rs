// Ported from flutter/flutter engine/src/flutter/lib/web_ui/lib/src/engine/semantics/focusable.dart
// (`Focusable`, `AccessibilityFocusManager`), live_region.dart, tappable.dart (`Tappable`), checkable.dart
// (`Selectable`), expandable.dart and requirable.dart @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7).
// Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! The pieces of functionality roles share (Flutter's `SemanticBehavior`s). A behaviour never sets the `role`
//! attribute; that is the role's job.
//!
//! Tappable sends the DOM `click` straight to GPUI as a click: Parallax's semantics elements take no pointer events
//! (GPUI's own input listeners are on the canvas), so every click on one comes from assistive technology, and
//! Flutter's `ClickDebouncer` (which tells those from a pointer's clicks) is not needed.

use super::accessibility::Assertiveness;
use super::dom::{Listener, focus_without_scroll, remove_attribute, set_attribute};
use super::label::LabelAndValue;
use super::node::{SemanticsAction, SemanticsNodeUpdate, Tristate};
use super::object::{Dirty, Field};
use super::owner::{Env, PostUpdate, UpdateCx};
use super::role::Behavior;
use gpui::accesskit::NodeId;
use std::{cell::Cell, rc::Rc};

/// One behaviour with its state (Flutter's `SemanticBehavior` subclasses).
pub enum SemanticBehavior {
    Focusable(AccessibilityFocusManager),
    LiveRegion {
        last_announcement: Option<String>,
    },
    LabelAndValue(LabelAndValue),
    Selectable,
    Expandable,
    Requirable,
    /// Listening to `click` while the node is tappable and not disabled.
    Tappable(Option<Listener>),
}

impl SemanticBehavior {
    pub fn new(behavior: Behavior) -> Self {
        match behavior {
            Behavior::Focusable => {
                SemanticBehavior::Focusable(AccessibilityFocusManager::default())
            }
            Behavior::LiveRegion => SemanticBehavior::LiveRegion {
                last_announcement: None,
            },
            Behavior::LabelAndValue(representation) => {
                SemanticBehavior::LabelAndValue(LabelAndValue::new(representation))
            }
            Behavior::Selectable => SemanticBehavior::Selectable,
            Behavior::Expandable => SemanticBehavior::Expandable,
            Behavior::Requirable => SemanticBehavior::Requirable,
            Behavior::Tappable => SemanticBehavior::Tappable(None),
        }
    }

    /// Called immediately after the node updates some of its fields.
    pub fn update(
        &mut self,
        node: &SemanticsNodeUpdate,
        dirty: Dirty,
        element: &web_sys::HtmlElement,
        cx: &mut UpdateCx,
    ) {
        match self {
            SemanticBehavior::Focusable(focus_manager) => {
                if node.is_focusable() {
                    if !focus_manager.is_managing() {
                        focus_manager.manage(node.id, element, cx.env);
                    }
                    let enabled = node.flags.is_enabled != Tristate::IsFalse;
                    focus_manager.change_focus(node.has_focus() && enabled, cx);
                } else {
                    focus_manager.stop_managing();
                }
            }
            SemanticBehavior::LiveRegion { last_announcement } => {
                if !node.is_live_region() {
                    return;
                }
                if last_announcement.as_deref() != Some(node.label.as_str()) {
                    *last_announcement = Some(node.label.clone());
                    if !node.label.is_empty()
                        && let Some(announcements) = &cx.env.announcements
                    {
                        let assertiveness = match node.assertive {
                            true => Assertiveness::Assertive,
                            false => Assertiveness::Polite,
                        };
                        announcements.announce(&node.label, assertiveness);
                    }
                }
            }
            SemanticBehavior::LabelAndValue(label_and_value) => {
                if let Some(resize) = label_and_value.update(node, element) {
                    cx.queue_size_update(resize);
                }
            }
            // `aria-selected` is for the roles that support it (rows, tabs: batch 2); others say `aria-current`.
            SemanticBehavior::Selectable => {
                if dirty.is(Field::Flags) {
                    match (node.flags.is_selected, node.is_checkable()) {
                        (Tristate::IsTrue | Tristate::IsFalse, false) => {
                            remove_attribute(element, "aria-selected");
                            let selected = node.flags.is_selected == Tristate::IsTrue;
                            set_attribute(element, "aria-current", bool_text(selected));
                        }
                        (Tristate::None, _) | (_, true) => {
                            remove_attribute(element, "aria-selected");
                            remove_attribute(element, "aria-current");
                        }
                    }
                }
            }
            SemanticBehavior::Expandable => {
                if dirty.is(Field::Flags) {
                    tristate_attribute(element, "aria-expanded", node.flags.is_expanded);
                }
            }
            SemanticBehavior::Requirable => {
                if dirty.is(Field::Flags) {
                    tristate_attribute(element, "aria-required", node.flags.is_required);
                }
            }
            SemanticBehavior::Tappable(listener) => {
                let should_listen =
                    node.flags.is_enabled != Tristate::IsFalse && node.is_tappable();
                if listener.is_some() == should_listen {
                    return;
                }
                if should_listen {
                    let (env, id) = (cx.env.clone(), node.id);
                    *listener = Some(Listener::new(element, "click", move |_| {
                        env.invoke_on_semantics_action(id, SemanticsAction::Tap, None);
                    }));
                    set_attribute(element, "px-tappable", "");
                } else {
                    *listener = None;
                    remove_attribute(element, "px-tappable");
                }
            }
        }
    }

    /// Called when the node is removed, or changes its role such that this behaviour is no longer relevant.
    pub fn dispose(&mut self, element: &web_sys::HtmlElement) {
        match self {
            SemanticBehavior::Focusable(focus_manager) => focus_manager.stop_managing(),
            SemanticBehavior::LabelAndValue(label_and_value) => {
                label_and_value.clean_up_dom(element)
            }
            SemanticBehavior::Tappable(listener) => {
                if listener.take().is_some() {
                    remove_attribute(element, "px-tappable");
                }
            }
            SemanticBehavior::LiveRegion { .. }
            | SemanticBehavior::Selectable
            | SemanticBehavior::Expandable
            | SemanticBehavior::Requirable => {}
        }
    }

    pub fn label_and_value(&mut self) -> Option<&mut LabelAndValue> {
        match self {
            SemanticBehavior::LabelAndValue(label_and_value) => Some(label_and_value),
            SemanticBehavior::Focusable(_)
            | SemanticBehavior::LiveRegion { .. }
            | SemanticBehavior::Selectable
            | SemanticBehavior::Expandable
            | SemanticBehavior::Requirable
            | SemanticBehavior::Tappable(_) => None,
        }
    }
}

fn bool_text(value: bool) -> &'static str {
    match value {
        true => "true",
        false => "false",
    }
}

fn tristate_attribute(element: &web_sys::HtmlElement, name: &str, value: Tristate) {
    match value {
        Tristate::None => remove_attribute(element, name),
        Tristate::IsTrue => set_attribute(element, name, "true"),
        Tristate::IsFalse => set_attribute(element, name, "false"),
    }
}

/// The last event that happened to the element being managed by [`AccessibilityFocusManager`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccessibilityFocusManagerEvent {
    /// No event happened.
    #[default]
    Nothing,
    /// The engine requested focus on the DOM element, possibly because the framework requested it.
    RequestedFocus,
    /// Received the DOM "focus" event.
    ReceivedDomFocus,
    /// Received the DOM "blur" event.
    ReceivedDomBlur,
}

/// The element a focus manager manages, with its focus and blur listeners.
struct FocusTarget {
    element: web_sys::HtmlElement,
    _focus: Listener,
    _blur: Listener,
}

/// Implements accessibility focus management for arbitrary elements.
///
/// Unlike `Focusable`, which implements focus features on `SemanticsObject`s whose element is the focusable one,
/// this class can manage focus of any element, which is useful for roles whose focusable element is a child (the
/// incrementable's `<input>`).
#[derive(Default)]
pub struct AccessibilityFocusManager {
    target: Option<FocusTarget>,
    /// Shared with the element's listeners.
    last_event: Rc<Cell<AccessibilityFocusManagerEvent>>,
    /// The last focus value set by this focus manager, used to prevent requesting focus on the same element
    /// repeatedly.
    last_set_value: Option<bool>,
    /// Bumped whenever the target changes, so a queued focus request for an old target does nothing.
    generation: Rc<Cell<u64>>,
}

impl AccessibilityFocusManager {
    /// Whether this focus manager is managing a focusable target.
    pub fn is_managing(&self) -> bool {
        self.target.is_some()
    }

    /// Starts managing the focus of the given `element`: GPUI hears of DOM focus moving to it (unless the move was
    /// GPUI's own request).
    pub fn manage(&mut self, id: NodeId, element: &web_sys::HtmlElement, env: &Rc<Env>) {
        if self
            .target
            .as_ref()
            .is_some_and(|target| &target.element == element)
        {
            return;
        }
        self.stop_managing();
        let last_event = self.last_event.clone();
        let env = env.clone();
        let focus = Listener::new(element, "focus", move |_| {
            if last_event.get() != AccessibilityFocusManagerEvent::RequestedFocus {
                env.invoke_on_semantics_action(id, SemanticsAction::Focus, None);
            }
            last_event.set(AccessibilityFocusManagerEvent::ReceivedDomFocus);
        });
        let last_event = self.last_event.clone();
        let blur = Listener::new(element, "blur", move |_| {
            last_event.set(AccessibilityFocusManagerEvent::ReceivedDomBlur);
        });
        self.last_event.set(AccessibilityFocusManagerEvent::Nothing);
        element.set_tab_index(0);
        self.target = Some(FocusTarget {
            element: element.clone(),
            _focus: focus,
            _blur: blur,
        });
        self.generation.set(self.generation.get().wrapping_add(1));
    }

    /// Stops managing the focus of the current element, if any.
    pub fn stop_managing(&mut self) {
        self.last_set_value = None;
        if self.target.take().is_some() {
            self.generation.set(self.generation.get().wrapping_add(1));
        }
    }

    /// Requests focus or blur on the DOM element: focus moves after the whole tree is updated, so it never lands on
    /// an element that the same update removes.
    pub fn change_focus(&mut self, value: bool, cx: &mut UpdateCx) {
        let Some(target) = &self.target else {
            self.last_set_value = None;
            return;
        };
        if Some(value) == self.last_set_value {
            return;
        }
        self.last_set_value = Some(value);
        // Blur is not requested: the framework moves focus elsewhere, and that element takes it.
        if !value {
            return;
        }
        cx.post.push(PostUpdate::Focus(FocusRequest {
            element: target.element.clone(),
            last_event: self.last_event.clone(),
            generation: self.generation.clone(),
            requested_generation: self.generation.get(),
        }));
    }
}

/// A focus move queued by [`AccessibilityFocusManager::change_focus`], run after the update.
pub struct FocusRequest {
    element: web_sys::HtmlElement,
    last_event: Rc<Cell<AccessibilityFocusManagerEvent>>,
    generation: Rc<Cell<u64>>,
    requested_generation: u64,
}

impl FocusRequest {
    pub fn run(self) {
        if self.generation.get() != self.requested_generation {
            return;
        }
        self.last_event
            .set(AccessibilityFocusManagerEvent::RequestedFocus);
        focus_without_scroll(&self.element);
    }
}
