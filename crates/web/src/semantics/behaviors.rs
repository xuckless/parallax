// Ported from flutter/flutter engine/src/flutter/lib/web_ui/lib/src/engine/semantics/focusable.dart
// (`Focusable`, `AccessibilityFocusManager`), live_region.dart, tappable.dart (`Tappable`), checkable.dart
// (`Selectable`, `Checkable`), disable.dart (`CanDisable`), expandable.dart and requirable.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.

//! The pieces of functionality roles share (Flutter's `SemanticBehavior`s). A behaviour never sets the `role`
//! attribute; that is the role's job.
//!
//! Tappable sends the DOM `click` straight to GPUI as a click: Parallax's semantics elements take no pointer events
//! (GPUI's own input listeners are on the canvas), so every click on one comes from assistive technology, and
//! Flutter's `ClickDebouncer` (which tells those from a pointer's clicks) is not needed.
//!
//! `CustomActions` is Parallax's: Flutter's web engine shows no custom actions, so each becomes a `<button>` that a
//! screen reader lists and activates. The buttons are the node element's next siblings, over its rect, not its
//! children: a row is often `role="button"`, whose children ARIA makes presentational (a button nested in a button
//! is invalid, and browsers prune it), so inside the row they would never reach the screen reader.

use super::dom::{
    Listener, create, focus_without_scroll, remove_attribute, remove_style, set_attribute,
    set_style,
};
use super::label::LabelAndValue;
use super::node::{
    ActionTarget, CheckedState, SemanticsAction, SemanticsNodeUpdate, SemanticsRole, Tristate,
};
use super::object::{Dirty, Field};
use super::owner::{Env, PostUpdate, UpdateCx};
use super::role::Behavior;
use gpui::accesskit::{ActionData, CustomAction};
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
    Checkable,
    CanDisable,
    SetPosition,
    /// The buttons shown for the node's custom actions, in its order.
    CustomActions(Vec<CustomActionButton>),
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
            Behavior::Checkable => SemanticBehavior::Checkable,
            Behavior::CanDisable => SemanticBehavior::CanDisable,
            Behavior::SetPosition => SemanticBehavior::SetPosition,
            Behavior::CustomActions => SemanticBehavior::CustomActions(Vec::new()),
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
                        focus_manager.manage(node.target, element, cx.env);
                    }
                    let enabled = node.flags.is_enabled != Tristate::IsFalse;
                    focus_manager.change_focus(node.has_focus() && enabled, cx);
                } else {
                    focus_manager.stop_managing();
                }
            }
            SemanticBehavior::LiveRegion { last_announcement } => {
                let Some(assertiveness) = node.live_region() else {
                    return;
                };
                if last_announcement.as_deref() != Some(node.label.as_str()) {
                    *last_announcement = Some(node.label.clone());
                    if !node.label.is_empty()
                        && let Some(announcements) = &cx.env.announcements
                    {
                        announcements.announce(&node.label, assertiveness);
                    }
                }
            }
            SemanticBehavior::LabelAndValue(label_and_value) => {
                if let Some(resize) = label_and_value.update(node, element) {
                    cx.queue_size_update(resize);
                }
            }
            // Do not use the Selectable behavior on checkables. Checkables use special ARIA roles and `aria-checked`.
            // Adding `aria-selected` in addition to `aria-checked` would be confusing.
            SemanticBehavior::Selectable => {
                if dirty.is(Field::Flags) {
                    match (node.flags.is_selected, node.is_checkable()) {
                        (Tristate::IsTrue | Tristate::IsFalse, false) => {
                            let selected = bool_text(node.flags.is_selected == Tristate::IsTrue);
                            match ROLES_SUPPORTING_ARIA_SELECTED.contains(&node.role) {
                                true => {
                                    set_attribute(element, "aria-selected", selected);
                                    remove_attribute(element, "aria-current");
                                }
                                false => {
                                    remove_attribute(element, "aria-selected");
                                    set_attribute(element, "aria-current", selected);
                                }
                            }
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
                    let (env, target) = (cx.env.clone(), node.target);
                    *listener = Some(Listener::new(element, "click", move |_| {
                        env.invoke_on_semantics_action(target, SemanticsAction::Tap, None);
                    }));
                    set_attribute(element, "px-tappable", "");
                } else {
                    *listener = None;
                    remove_attribute(element, "px-tappable");
                }
            }
            SemanticBehavior::Checkable => {
                if dirty.is(Field::Flags) {
                    let checked = match (node.is_checkable(), node.flags.is_checked) {
                        (false, _) => None,
                        (true, CheckedState::Mixed) => Some("mixed"),
                        (true, CheckedState::IsTrue) => Some("true"),
                        (true, CheckedState::IsFalse | CheckedState::None) => {
                            Some(bool_text(node.flags.is_toggled == Tristate::IsTrue))
                        }
                    };
                    match checked {
                        Some(checked) => set_attribute(element, "aria-checked", checked),
                        None => remove_attribute(element, "aria-checked"),
                    }
                }
            }
            SemanticBehavior::CanDisable => {
                if dirty.is(Field::Flags) {
                    match node.flags.is_enabled {
                        Tristate::IsFalse => set_attribute(element, "aria-disabled", "true"),
                        Tristate::IsTrue | Tristate::None => {
                            remove_attribute(element, "aria-disabled")
                        }
                    }
                }
            }
            // ARIA counts from 1; the set's size matters for virtual lists, whose rows are only those shown.
            SemanticBehavior::SetPosition => {
                for (name, value) in [
                    ("aria-posinset", node.position_in_set),
                    ("aria-setsize", node.size_of_set),
                ] {
                    match value {
                        Some(value) => set_attribute(element, name, &value.to_string()),
                        None => remove_attribute(element, name),
                    }
                }
            }
            // A disabled node offers none. The list is rebuilt whenever it changes: rows offer one or two.
            SemanticBehavior::CustomActions(buttons) => {
                let wanted: &[CustomAction] = match node.flags.is_enabled {
                    Tristate::IsFalse => &[],
                    Tristate::IsTrue | Tristate::None => &node.custom_actions,
                };
                if buttons.iter().map(|button| &button.action).eq(wanted) {
                    return;
                }
                for button in buttons.drain(..) {
                    button.element.remove();
                }
                *buttons = wanted
                    .iter()
                    .filter_map(|action| CustomActionButton::new(action, node.target, cx))
                    .collect();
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
            SemanticBehavior::CustomActions(buttons) => {
                for button in buttons.drain(..) {
                    button.element.remove();
                }
            }
            SemanticBehavior::LiveRegion { .. }
            | SemanticBehavior::Selectable
            | SemanticBehavior::Expandable
            | SemanticBehavior::Requirable
            | SemanticBehavior::Checkable
            | SemanticBehavior::CanDisable
            | SemanticBehavior::SetPosition => {}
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
            | SemanticBehavior::Tappable(_)
            | SemanticBehavior::Checkable
            | SemanticBehavior::CanDisable
            | SemanticBehavior::SetPosition
            | SemanticBehavior::CustomActions(_) => None,
        }
    }

    pub fn label(&self) -> Option<&LabelAndValue> {
        match self {
            SemanticBehavior::LabelAndValue(label_and_value) => Some(label_and_value),
            SemanticBehavior::Focusable(_)
            | SemanticBehavior::LiveRegion { .. }
            | SemanticBehavior::Selectable
            | SemanticBehavior::Expandable
            | SemanticBehavior::Requirable
            | SemanticBehavior::Tappable(_)
            | SemanticBehavior::Checkable
            | SemanticBehavior::CanDisable
            | SemanticBehavior::SetPosition
            | SemanticBehavior::CustomActions(_) => None,
        }
    }

    pub fn focusable(&self) -> Option<&AccessibilityFocusManager> {
        match self {
            SemanticBehavior::Focusable(focus_manager) => Some(focus_manager),
            SemanticBehavior::LiveRegion { .. }
            | SemanticBehavior::LabelAndValue(_)
            | SemanticBehavior::Selectable
            | SemanticBehavior::Expandable
            | SemanticBehavior::Requirable
            | SemanticBehavior::Tappable(_)
            | SemanticBehavior::Checkable
            | SemanticBehavior::CanDisable
            | SemanticBehavior::SetPosition
            | SemanticBehavior::CustomActions(_) => None,
        }
    }

    pub fn custom_action_buttons(&self) -> &[CustomActionButton] {
        match self {
            SemanticBehavior::CustomActions(buttons) => buttons,
            SemanticBehavior::Focusable(_)
            | SemanticBehavior::LiveRegion { .. }
            | SemanticBehavior::LabelAndValue(_)
            | SemanticBehavior::Selectable
            | SemanticBehavior::Expandable
            | SemanticBehavior::Requirable
            | SemanticBehavior::Tappable(_)
            | SemanticBehavior::Checkable
            | SemanticBehavior::CanDisable
            | SemanticBehavior::SetPosition => &[],
        }
    }
}

/// A custom action's `<button>`, a sibling right after its node's element ([`place_custom_action_buttons`]): the
/// node's box (the tree is transparent), named by the action's description; a click (a screen reader activating it) sends AccessKit's `CustomAction` with its id.
pub struct CustomActionButton {
    action: CustomAction,
    element: web_sys::HtmlElement,
    _click: Listener,
}

impl CustomActionButton {
    fn new(action: &CustomAction, target: ActionTarget, cx: &UpdateCx) -> Option<Self> {
        let element = create(cx.document, "button")?;
        set_attribute(&element, "aria-label", &action.description);
        set_style(&element, "position", "absolute");
        let (env, id) = (cx.env.clone(), action.id);
        let click = Listener::new(&element, "click", move |event| {
            // The click is the action's alone, never also a tap on a node around it.
            event.stop_propagation();
            env.invoke_on_semantics_action(
                target,
                SemanticsAction::CustomAction,
                Some(ActionData::CustomAction(id)),
            );
        });
        Some(Self {
            action: action.clone(),
            element,
            _click: click,
        })
    }
}

/// The node element's styles a custom action button copies, so it sits over the node's rect (siblings share the
/// parent's coordinates). Add a style when `recompute_position_and_size` sets a new one.
const PLACEMENT_STYLES: [&str; 7] = [
    "width",
    "height",
    "transform",
    "transform-origin",
    "top",
    "left",
    "z-index",
];

/// Puts the buttons right after `element`, in order, over its rect. Run once every node is in place: the element needs
/// its parent, and reordering or moving it leaves its buttons behind until then. A detached element places nothing.
pub fn place_custom_action_buttons(element: &web_sys::HtmlElement, buttons: &[CustomActionButton]) {
    let style = element.style();
    let mut anchor: web_sys::Element = element.clone().into();
    for button in buttons {
        let in_place = anchor.next_element_sibling().as_ref() == Some(button.element.as_ref());
        if !in_place && let Err(error) = anchor.after_with_node_1(&button.element) {
            log::warn!("semantics: cannot place a custom action: {error:?}");
        }
        for property in PLACEMENT_STYLES {
            match style.get_property_value(property) {
                Ok(value) if !value.is_empty() => set_style(&button.element, property, &value),
                Ok(_) | Err(_) => remove_style(&button.element, property),
            }
        }
        anchor = button.element.clone().into();
    }
}

/// Roles confirmed to support `aria-selected` according to ARIA (gridcell, option, row, tab; Flutter supports row
/// and tab, Parallax adds option and gridcell). Others say `aria-current`. Add a role when it gains its ARIA role.
const ROLES_SUPPORTING_ARIA_SELECTED: [SemanticsRole; 4] = [
    SemanticsRole::Row,
    SemanticsRole::Tab,
    SemanticsRole::ListBoxOption,
    SemanticsRole::GridCell,
];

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
    pub fn manage(&mut self, target: ActionTarget, element: &web_sys::HtmlElement, env: &Rc<Env>) {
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
                env.invoke_on_semantics_action(target, SemanticsAction::Focus, None);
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
        if let Some(target) = self.target.take() {
            remove_attribute(&target.element, "tabindex");
            self.generation.set(self.generation.get().wrapping_add(1));
        }
    }

    /// `Focusable.focusAsRouteDefault`: a route looking for a node to focus focuses this one's element, if it is
    /// managing one. Returns whether it took the focus.
    pub fn focus_as_route_default(&self) -> bool {
        let Some(target) = &self.target else {
            return false;
        };
        self.last_event
            .set(AccessibilityFocusManagerEvent::RequestedFocus);
        focus_without_scroll(&target.element);
        true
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
        // Do not blur elements. Instead let the element be blurred by requesting focus elsewhere: blurring an
        // element without focusing another confuses screen readers.
        if !value {
            return;
        }
        cx.will_request_focus();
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
