// Ported from flutter/flutter engine/src/flutter/lib/web_ui/lib/src/engine/semantics/semantics.dart (`SemanticRole`,
// `GenericRole`), tappable.dart (`SemanticButton`), checkable.dart (`SemanticCheckable`), heading.dart, image.dart,
// incrementable.dart and scrollable.dart @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The
// Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! A node's role: its element, its ARIA role and its behaviours ([`EngineSemanticsRole::spec`]), plus the state of
//! the roles that keep their own (the checkable's kind, the image's auxiliary element, the incrementable's
//! `<input>`, the scrollable's overflow element).
//!
//! Dropped: gesture modes (Flutter's `GestureMode`, which turns the incrementable's `<input>` off and the
//! scrollable's overflow to `hidden` while pointer events arrive): Parallax's semantics elements take no pointer
//! events, so browser gestures on them always come from assistive technology.

use super::behaviors::{AccessibilityFocusManager, SemanticBehavior};
use super::dom::{
    Listener, NODE_ID_PREFIX, SEMANTICS_TAG, append, create, remove_attribute, remove_style,
    set_attribute, set_style,
};
use super::label::LabelRepresentation;
use super::node::{SemanticsAction, SemanticsNodeUpdate, Tristate};
use super::object::{Dirty, Field};
use super::owner::{PostUpdate, UpdateCx};
use super::role::{ElementKind, EngineSemanticsRole};
use gpui::accesskit::NodeId;
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::JsCast;

/// The `id` attribute of a node's element.
pub fn get_id_attribute(id: NodeId) -> String {
    format!("{NODE_ID_PREFIX}{}", id.0)
}

/// The kinds of checkables: a check box, a radio button, or a switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckableKind {
    Checkbox,
    Radio,
    Toggle,
}

impl CheckableKind {
    fn from_semantics_flag(node: &SemanticsNodeUpdate) -> Self {
        if node.flags.is_in_mutually_exclusive_group {
            CheckableKind::Radio
        } else if node.flags.is_toggled != Tristate::None {
            CheckableKind::Toggle
        } else {
            CheckableKind::Checkbox
        }
    }

    fn aria_role(self) -> &'static str {
        match self {
            CheckableKind::Checkbox => "checkbox",
            CheckableKind::Radio => "radio",
            CheckableKind::Toggle => "switch",
        }
    }
}

/// The incrementable's `<input type="range">`: a surrogate value moved by one each step, so that the browser always
/// has room to step it either way; the real value is the `aria-valuetext`.
pub struct Incrementable {
    element: web_sys::HtmlInputElement,
    focus_manager: AccessibilityFocusManager,
    current_surrogate_value: Rc<Cell<i32>>,
    pending_resync: Rc<Cell<bool>>,
    _change: Listener,
}

/// The scrollable's overflow element, which gives the browser something to scroll, and its scroll listener.
pub struct Scrollable {
    scroll_overflow_element: Option<web_sys::HtmlElement>,
    scroll_listener: Option<Listener>,
    previous_dom_scroll_position: Rc<Cell<i32>>,
}

/// A role with its own state, one variant per [`EngineSemanticsRole`].
pub enum RoleKind {
    Generic,
    Button,
    Checkable(CheckableKind),
    Heading,
    Image {
        auxiliary_image_element: Option<web_sys::HtmlElement>,
    },
    Incrementable(Box<Incrementable>),
    Slider(Box<Incrementable>),
    Scrollable(Scrollable),
}

impl RoleKind {
    pub fn engine_role(&self) -> EngineSemanticsRole {
        match self {
            RoleKind::Generic => EngineSemanticsRole::Generic,
            RoleKind::Button => EngineSemanticsRole::Button,
            RoleKind::Checkable(_) => EngineSemanticsRole::Checkable,
            RoleKind::Heading => EngineSemanticsRole::Heading,
            RoleKind::Image { .. } => EngineSemanticsRole::Image,
            RoleKind::Incrementable(_) => EngineSemanticsRole::Incrementable,
            RoleKind::Slider(_) => EngineSemanticsRole::Slider,
            RoleKind::Scrollable(_) => EngineSemanticsRole::Scrollable,
        }
    }
}

/// Responsible for setting the `role` ARIA attribute, for attaching behaviours, and for supplying behaviours unique
/// to the role.
pub struct SemanticRole {
    pub element: web_sys::HtmlElement,
    pub kind: RoleKind,
    behaviors: Vec<SemanticBehavior>,
}

impl SemanticRole {
    /// The role's constructor and `initState`: its element, ARIA role and behaviours.
    pub fn new(
        engine_role: EngineSemanticsRole,
        node: &SemanticsNodeUpdate,
        is_root: bool,
        cx: &UpdateCx,
    ) -> Option<Self> {
        let spec = engine_role.spec();
        let element = match spec.element {
            ElementKind::Semantics => create(cx.document, SEMANTICS_TAG)?,
            ElementKind::Heading => {
                let element = create(cx.document, &format!("h{}", effective_heading_level(node)))?;
                set_style(&element, "margin", "0");
                set_style(&element, "padding", "0");
                set_style(&element, "font-size", "10px");
                element
            }
        };
        init_element(&element, node.id, is_root);
        if let Some(aria_role) = spec.aria_role {
            set_attribute(&element, "role", aria_role);
        }
        let behaviors = spec
            .behaviors
            .iter()
            .copied()
            .map(SemanticBehavior::new)
            .collect();
        let kind = match engine_role {
            EngineSemanticsRole::Generic => RoleKind::Generic,
            EngineSemanticsRole::Button => RoleKind::Button,
            EngineSemanticsRole::Checkable => {
                RoleKind::Checkable(CheckableKind::from_semantics_flag(node))
            }
            EngineSemanticsRole::Heading => RoleKind::Heading,
            EngineSemanticsRole::Image => RoleKind::Image {
                auxiliary_image_element: None,
            },
            EngineSemanticsRole::Incrementable => {
                RoleKind::Incrementable(Box::new(Incrementable::new(&element, node.id, cx)?))
            }
            EngineSemanticsRole::Slider => {
                RoleKind::Slider(Box::new(Incrementable::new(&element, node.id, cx)?))
            }
            EngineSemanticsRole::Scrollable => {
                // `initState`: the scrollbar must not show, and `overflow` is set per update.
                set_style(&element, "overflow", "");
                set_style(&element, "scrollbar-width", "none");
                RoleKind::Scrollable(Scrollable {
                    scroll_overflow_element: None,
                    scroll_listener: None,
                    previous_dom_scroll_position: Rc::new(Cell::new(0)),
                })
            }
        };
        Some(Self {
            element,
            kind,
            behaviors,
        })
    }

    /// Called immediately after the node's fields are updated: the role's own update, around the base update
    /// (`super.update()`) where Flutter's subclass calls it.
    pub fn update(&mut self, node: &SemanticsNodeUpdate, dirty: Dirty, cx: &mut UpdateCx) {
        match &mut self.kind {
            RoleKind::Generic => {
                // Assign one of two roles to the element: group or text.
                //
                // - "group" is used when the node has children, irrespective of whether the node is marked as a
                //   header or not. This is because marking a group as a "heading" will prevent the AT from reaching
                //   its children.
                // - If a node has a label and no children, assume is a paragraph of text. In HTML text has no ARIA
                //   role. It's just a DOM node with text inside it.
                //
                // A node with no label is there for positioning its children: no role (`role="none"` inside a menu
                // is batch 2).
                let representation = match (node.label.is_empty(), node.has_children()) {
                    (true, _) => None,
                    (false, true) => Some(LabelRepresentation::AriaLabel),
                    (false, false) => Some(LabelRepresentation::SizedSpan),
                };
                match representation {
                    Some(LabelRepresentation::AriaLabel) => {
                        set_attribute(&self.element, "role", "group")
                    }
                    Some(LabelRepresentation::SizedSpan | LabelRepresentation::DomText) | None => {
                        remove_attribute(&self.element, "role")
                    }
                }
                if let Some(representation) = representation {
                    self.set_preferred_label_representation(representation);
                }
                self.base_update(node, dirty, cx);
            }
            RoleKind::Button => {
                self.base_update(node, dirty, cx);
                match node.flags.is_enabled {
                    Tristate::IsFalse => set_attribute(&self.element, "aria-disabled", "true"),
                    Tristate::IsTrue | Tristate::None => {
                        remove_attribute(&self.element, "aria-disabled")
                    }
                }
            }
            RoleKind::Checkable(kind) => {
                let kind = *kind;
                self.base_update(node, dirty, cx);
                if dirty.is(Field::Flags) {
                    set_attribute(&self.element, "role", kind.aria_role());
                    match node.flags.is_enabled {
                        Tristate::IsFalse => {
                            set_attribute(&self.element, "aria-disabled", "true");
                            set_attribute(&self.element, "disabled", "true");
                        }
                        Tristate::IsTrue | Tristate::None => {
                            remove_attribute(&self.element, "aria-disabled");
                            remove_attribute(&self.element, "disabled");
                        }
                    }
                    let checked = node.flags.is_checked == super::node::CheckedState::IsTrue
                        || node.flags.is_toggled == Tristate::IsTrue;
                    set_attribute(
                        &self.element,
                        "aria-checked",
                        if checked { "true" } else { "false" },
                    );
                }
            }
            RoleKind::Heading => self.base_update(node, dirty, cx),
            RoleKind::Image { .. } => {
                self.base_update(node, dirty, cx);
                self.update_image(node, cx);
            }
            RoleKind::Incrementable(_) | RoleKind::Slider(_) => {
                self.base_update(node, dirty, cx);
                self.update_incrementable(node, dirty, cx);
            }
            RoleKind::Scrollable(_) => {
                self.base_update(node, dirty, cx);
                self.update_scrollable(node, cx);
            }
        }
    }

    /// `SemanticRole.update`: every behaviour updates, then the identifier and the owned nodes.
    fn base_update(&mut self, node: &SemanticsNodeUpdate, dirty: Dirty, cx: &mut UpdateCx) {
        for behavior in &mut self.behaviors {
            behavior.update(node, dirty, &self.element, cx);
        }
        if dirty.is(Field::Identifier) {
            match node.identifier.is_empty() {
                true => remove_attribute(&self.element, "px-semantics-identifier"),
                false => set_attribute(&self.element, "px-semantics-identifier", &node.identifier),
            }
        }
        if dirty.is(Field::Owns) {
            cx.post.push(PostUpdate::Owns(node.id));
        }
    }

    fn set_preferred_label_representation(&mut self, representation: LabelRepresentation) {
        if let Some(label_and_value) = self
            .behaviors
            .iter_mut()
            .find_map(SemanticBehavior::label_and_value)
        {
            label_and_value.preferred_representation = representation;
        }
    }

    fn update_image(&mut self, node: &SemanticsNodeUpdate, cx: &UpdateCx) {
        let RoleKind::Image {
            auxiliary_image_element,
        } = &mut self.kind
        else {
            return;
        };
        let set_label = |element: &web_sys::HtmlElement| {
            if !node.label.is_empty() {
                set_attribute(element, "aria-label", &node.label);
            }
        };
        if node.is_visual_only() && node.has_children() {
            if auxiliary_image_element.is_none()
                && let Some(auxiliary) = create(cx.document, "px-semantics-img")
            {
                // Absolute positioning and sizing of the auxiliary element on top of the image's children: the
                // image's own element is a container, which screen readers read through, not as an image.
                for (property, value) in [
                    ("position", "absolute"),
                    ("top", "0"),
                    ("left", "0"),
                    ("width", &format!("{}px", node.rect.width())),
                    ("height", &format!("{}px", node.rect.height())),
                ] {
                    set_style(&auxiliary, property, value);
                }
                set_style(&auxiliary, "font-size", "6px");
                append(&self.element, &auxiliary);
                *auxiliary_image_element = Some(auxiliary);
            }
            if let Some(auxiliary) = auxiliary_image_element {
                set_attribute(auxiliary, "role", "img");
                set_label(auxiliary);
            }
        } else if node.is_visual_only() {
            set_attribute(&self.element, "role", "img");
            set_label(&self.element);
            if let Some(auxiliary) = auxiliary_image_element.take() {
                auxiliary.remove();
            }
        } else {
            if let Some(auxiliary) = auxiliary_image_element.take() {
                auxiliary.remove();
            }
            remove_attribute(&self.element, "aria-label");
        }
    }

    fn update_incrementable(
        &mut self,
        node: &SemanticsNodeUpdate,
        dirty: Dirty,
        cx: &mut UpdateCx,
    ) {
        let (RoleKind::Incrementable(incrementable) | RoleKind::Slider(incrementable)) =
            &mut self.kind
        else {
            return;
        };
        // The `<input>` is the focusable element, so it carries the label too.
        match self.element.get_attribute("aria-label") {
            Some(aria_label) if !aria_label.trim().is_empty() => {
                set_attribute(&incrementable.element, "aria-label", &aria_label)
            }
            Some(_) | None => remove_attribute(&incrementable.element, "aria-label"),
        }
        incrementable.update_input_values(node, dirty);
        incrementable
            .focus_manager
            .change_focus(node.has_focus(), cx);
    }

    fn update_scrollable(&mut self, node: &SemanticsNodeUpdate, cx: &mut UpdateCx) {
        let RoleKind::Scrollable(scrollable) = &mut self.kind else {
            return;
        };
        // `role="none"` for an unlabelled scrollable inside a menu is batch 2.
        set_attribute(&self.element, "role", "group");
        let can_scroll =
            node.is_vertical_scroll_container() || node.is_horizontal_scroll_container();
        if !can_scroll {
            scrollable.clean_up(&self.element);
            return;
        }
        if scrollable.scroll_overflow_element.is_none()
            && let Some(overflow) = create(cx.document, "px-semantics-scroll-overflow")
        {
            set_style(&overflow, "position", "absolute");
            set_style(&overflow, "transform-origin", "0 0 0");
            set_style(&overflow, "pointer-events", "none");
            append(&self.element, &overflow);
            scrollable.scroll_overflow_element = Some(overflow);
        }
        // Scroll the element and move the children once the tree knows every child's place.
        cx.post.push(PostUpdate::ScrollableSync(node.id));
        update_css_overflow(&self.element, node);
        if scrollable.scroll_listener.is_none() {
            set_style(&self.element, "touch-action", "none");
            let (owner, id) = (cx.owner.clone(), node.id);
            scrollable.scroll_listener = Some(Listener::new(&self.element, "scroll", move |_| {
                if let Some(owner) = owner.upgrade()
                    && let Ok(mut owner) = owner.try_borrow_mut()
                {
                    owner.recompute_scroll_position(id);
                }
            }));
        }
    }

    /// The scrollable's DOM scroll position, on its scrolling axis.
    pub fn dom_scroll_position(&self, node: &SemanticsNodeUpdate) -> i32 {
        match node.is_vertical_scroll_container() {
            true => self.element.scroll_top(),
            false => self.element.scroll_left(),
        }
    }

    pub fn previous_dom_scroll_position(&self) -> Option<&Rc<Cell<i32>>> {
        match &self.kind {
            RoleKind::Scrollable(scrollable) => Some(&scrollable.previous_dom_scroll_position),
            RoleKind::Generic
            | RoleKind::Button
            | RoleKind::Checkable(_)
            | RoleKind::Heading
            | RoleKind::Image { .. }
            | RoleKind::Incrementable(_)
            | RoleKind::Slider(_) => None,
        }
    }

    /// `_updateScrollableState`: sizes the overflow element to the scroll extent, and returns the scroll adjustment
    /// the children take.
    pub fn update_scrollable_state(&self, node: &SemanticsNodeUpdate) -> super::object::Adjustment {
        let RoleKind::Scrollable(scrollable) = &self.kind else {
            return super::object::Adjustment::default();
        };
        let Some(overflow) = &scrollable.scroll_overflow_element else {
            return super::object::Adjustment::default();
        };
        let vertical = node.is_vertical_scroll_container();
        let viewport = if vertical {
            node.rect.height()
        } else {
            node.rect.width()
        };
        let scroll_extent_total = node.scroll_extent_max - node.scroll_extent_min + viewport;
        if vertical {
            set_style(overflow, "width", "1px");
            set_style(overflow, "height", &format!("{scroll_extent_total:.1}px"));
            super::object::Adjustment {
                horizontal: 0.0,
                vertical: f64::from(self.element.scroll_top()),
            }
        } else if node.is_horizontal_scroll_container() {
            set_style(overflow, "width", &format!("{scroll_extent_total:.1}px"));
            set_style(overflow, "height", "1px");
            super::object::Adjustment {
                horizontal: f64::from(self.element.scroll_left()),
                vertical: 0.0,
            }
        } else {
            set_style(overflow, "transform", "translate(0px,0px)");
            set_style(overflow, "width", "0px");
            set_style(overflow, "height", "0px");
            self.element.set_scroll_left(0);
            self.element.set_scroll_top(0);
            super::object::Adjustment::default()
        }
    }

    /// Scrolls the element to the node's scroll position (on its axis: Flutter sets `scrollTop` for both axes).
    pub fn scroll_to(&self, node: &SemanticsNodeUpdate) {
        let position = node.scroll_position as i32;
        match node.is_vertical_scroll_container() {
            true => self.element.set_scroll_top(position),
            false => self.element.set_scroll_left(position),
        }
    }

    /// Called when the node is removed, or changes its role.
    pub fn dispose(&mut self) {
        remove_attribute(&self.element, "role");
        for behavior in &mut self.behaviors {
            behavior.dispose(&self.element);
        }
        match &mut self.kind {
            RoleKind::Checkable(_) => {
                remove_attribute(&self.element, "aria-disabled");
                remove_attribute(&self.element, "disabled");
            }
            RoleKind::Image {
                auxiliary_image_element,
            } => {
                if let Some(auxiliary) = auxiliary_image_element.take() {
                    auxiliary.remove();
                }
                remove_attribute(&self.element, "aria-label");
            }
            RoleKind::Incrementable(incrementable) | RoleKind::Slider(incrementable) => {
                incrementable.focus_manager.stop_managing();
                incrementable.element.set_disabled(true);
                incrementable.element.remove();
            }
            RoleKind::Scrollable(scrollable) => scrollable.clean_up(&self.element),
            RoleKind::Generic | RoleKind::Button | RoleKind::Heading => {}
        }
    }
}

/// `_initElement`: DOM nodes created for semantics objects are positioned absolutely using transforms. The root's
/// whole tree is made transparent: `filter` rather than `opacity` (stronger: `opacity` does not apply to some
/// elements, particularly on iOS, such as the slider thumb and track), and transparency rather than
/// `visibility:hidden` or `display:none`, so that a screen reader does not ignore these elements.
fn init_element(element: &web_sys::HtmlElement, id: NodeId, is_root: bool) {
    set_style(element, "position", "absolute");
    set_style(element, "overflow", "visible");
    set_attribute(element, "id", &get_id_attribute(id));
    if is_root {
        set_style(element, "filter", "opacity(0%)");
        // Make text explicitly transparent to signal to the browser that no rasterization needs to be done.
        set_style(element, "color", "rgba(0,0,0,0)");
    }
}

/// A heading's level, `h2` when the node is a heading without one.
fn effective_heading_level(node: &SemanticsNodeUpdate) -> usize {
    match node.heading_level {
        0 => 2,
        level => level.min(6),
    }
}

/// `_updateCssOverflow`: scroll on the node's axis (Flutter's browser-gesture mode, the only one here).
fn update_css_overflow(element: &web_sys::HtmlElement, node: &SemanticsNodeUpdate) {
    if node.is_vertical_scroll_container() {
        remove_style(element, "overflow");
        set_style(element, "overflow-y", "scroll");
    } else if node.is_horizontal_scroll_container() {
        remove_style(element, "overflow");
        set_style(element, "overflow-x", "scroll");
    } else {
        set_style(element, "overflow", "hidden");
    }
}

impl Scrollable {
    fn clean_up(&mut self, element: &web_sys::HtmlElement) {
        if let Some(overflow) = self.scroll_overflow_element.take() {
            overflow.remove();
        }
        remove_style(element, "overflow-y");
        remove_style(element, "overflow-x");
        remove_style(element, "touch-action");
        self.scroll_listener = None;
    }
}

impl Incrementable {
    fn new(element: &web_sys::HtmlElement, id: NodeId, cx: &UpdateCx) -> Option<Self> {
        let input: web_sys::HtmlInputElement =
            cx.document.create_element("input").ok()?.dyn_into().ok()?;
        append(element, &input);
        input.set_type("range");
        set_attribute(&input, "role", "slider");
        let current_surrogate_value = Rc::new(Cell::new(1));
        let pending_resync = Rc::new(Cell::new(false));
        let change = {
            let (input, env) = (input.clone(), cx.env.clone());
            let (current, pending_resync) =
                (current_surrogate_value.clone(), pending_resync.clone());
            Listener::new(&input.clone(), "change", move |_| {
                if input.disabled() {
                    return;
                }
                pending_resync.set(true);
                let Ok(new_input_value) = input.value().parse::<i32>() else {
                    return;
                };
                if new_input_value > current.get() {
                    current.set(current.get() + 1);
                    env.invoke_on_semantics_action(id, SemanticsAction::Increase, None);
                } else if new_input_value < current.get() {
                    current.set(current.get() - 1);
                    env.invoke_on_semantics_action(id, SemanticsAction::Decrease, None);
                }
            })
        };
        let mut focus_manager = AccessibilityFocusManager::default();
        let input_element: &web_sys::HtmlElement = input.unchecked_ref();
        focus_manager.manage(id, input_element, cx.env);
        Some(Self {
            element: input,
            focus_manager,
            current_surrogate_value,
            pending_resync,
            _change: change,
        })
    }

    fn update_input_values(&self, node: &SemanticsNodeUpdate, dirty: Dirty) {
        let update_needed = self.pending_resync.get()
            || dirty.is(Field::Value)
            || dirty.is(Field::IncreasedValue)
            || dirty.is(Field::DecreasedValue);
        if !update_needed {
            return;
        }
        self.pending_resync.set(false);
        let current = self.current_surrogate_value.get();
        let surrogate_text_value = current.to_string();
        self.element.set_value(&surrogate_text_value);
        set_attribute(&self.element, "aria-valuenow", &surrogate_text_value);
        set_attribute(&self.element, "aria-valuetext", &node.value);
        let surrogate_max_text_value = if node.increased_value.is_empty() {
            surrogate_text_value.clone()
        } else {
            (current + 1).to_string()
        };
        self.element.set_max(&surrogate_max_text_value);
        set_attribute(&self.element, "aria-valuemax", &surrogate_max_text_value);
        let surrogate_min_text_value = if node.decreased_value.is_empty() {
            surrogate_text_value.clone()
        } else {
            (current - 1).to_string()
        };
        self.element.set_min(&surrogate_min_text_value);
        set_attribute(&self.element, "aria-valuemin", &surrogate_min_text_value);
    }
}
