// Ported from flutter/flutter engine/src/flutter/lib/web_ui/lib/src/engine/semantics/semantics.dart (`SemanticRole`,
// `GenericRole`), tappable.dart (`SemanticButton`), checkable.dart (`SemanticCheckable`, `SemanticRadioGroup`),
// heading.dart, image.dart, incrementable.dart, scrollable.dart, platform_view.dart, route.dart
// (`SemanticRouteBase`, `SemanticDialog`, `SemanticAlertDialog`), link.dart, header.dart, tabs.dart, table.dart,
// list.dart, menus.dart, alert.dart, landmarks.dart, form.dart and progress_bar.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.

//! A node's role: its element, its ARIA role and its behaviours ([`EngineSemanticsRole::spec`]), plus the state of
//! the roles that keep their own (the checkable's kind, the image's auxiliary element, the incrementable's
//! `<input>`, the scrollable's overflow element, the text field's `<input>`, the platform view's element).
//!
//! Dropped: gesture modes (Flutter's `GestureMode`, which turns the incrementable's `<input>` off and the
//! scrollable's overflow to `hidden` while pointer events arrive): Parallax's semantics elements take no pointer
//! events, so browser gestures on them always come from assistive technology. `SemanticRoute` (AccessKit's only routes
//! are dialogs) and `RouteName` (a dialog names itself by its label).

use super::behaviors::{AccessibilityFocusManager, SemanticBehavior, place_custom_action_buttons};
use super::dom::{
    DomIds, Listener, SEMANTICS_TAG, append, create, remove_attribute, remove_style, set_attribute,
    set_style,
};
use super::label::LabelRepresentation;
use super::node::{
    ActionTarget, SemanticsAction, SemanticsNodeUpdate, SemanticsRole, SemanticsValidationResult,
    Tristate,
};
use super::object::{Dirty, Field};
use super::owner::{Env, PostUpdate, UpdateCx};
use super::role::{ElementKind, EngineSemanticsRole};
use super::text_field::TextField;
use gpui::accesskit::{AutoComplete, HasPopup, NodeId};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::JsCast;

/// The `id` attribute of a node's element in a page with one window.
#[deprecated(since = "0.6.2", note = "ids name their window: `DomIds::node`")]
pub fn get_id_attribute(id: NodeId) -> String {
    DomIds::unscoped().node(id)
}

/// `SemanticRole.updateAriaInvalid`: Flutter's validation result as `aria-invalid` ("false" for valid: the attribute
/// is reversed), none removes it.
fn aria_invalid(result: SemanticsValidationResult) -> Option<String> {
    match result {
        SemanticsValidationResult::None => None,
        SemanticsValidationResult::Valid => Some("false".into()),
        SemanticsValidationResult::Invalid => Some("true".into()),
    }
}

/// Node ids as an ARIA id list (`aria-controls`, `aria-labelledby`, `aria-describedby`), none when empty: `SemanticRole._updateControls`.
fn id_list(ids: &[NodeId], dom_ids: &DomIds) -> Option<String> {
    let ids: Vec<String> = ids.iter().map(|id| dom_ids.node(*id)).collect();
    (!ids.is_empty()).then(|| ids.join(" "))
}

/// An attribute an element takes from its node: name → value, `None` removes it.
pub type AttributeRow = (
    &'static str,
    fn(&SemanticsNodeUpdate, &DomIds) -> Option<String>,
);

/// The ARIA states every role's element carries (a text field's go on its `<input>` and the IME mirror): name →
/// value from the node, `None` removes it. Flutter's `aria-invalid` and `aria-controls`, then Parallax's, from
/// AccessKit properties Flutter's engine has no field for. Not `aria-modal`: Flutter's dialog role sets it on every
/// dialog (its routes are all modal). Add a row to write another.
pub const ARIA_STATES: [AttributeRow; 8] = [
    ("aria-invalid", |n, _| aria_invalid(n.validation_result)),
    ("aria-controls", |n, ids| id_list(&n.controls, ids)),
    ("aria-labelledby", |n, ids| id_list(&n.labelled_by, ids)),
    ("aria-describedby", |n, ids| id_list(&n.described_by, ids)),
    ("aria-activedescendant", |n, ids| {
        n.active_descendant.map(|id| ids.node(id))
    }),
    ("aria-haspopup", |n, _| {
        n.has_popup.map(|popup| {
            match popup {
                HasPopup::Menu => "menu",
                HasPopup::Listbox => "listbox",
                HasPopup::Tree => "tree",
                HasPopup::Grid => "grid",
                HasPopup::Dialog => "dialog",
            }
            .into()
        })
    }),
    ("aria-autocomplete", |n, _| {
        n.auto_complete.map(|complete| {
            match complete {
                AutoComplete::Inline => "inline",
                AutoComplete::List => "list",
                AutoComplete::Both => "both",
            }
            .into()
        })
    }),
    ("aria-busy", |n, _| n.flags.is_busy.then(|| "true".into())),
];

/// Writes `ARIA_STATES` (and any further rows) on `element`.
pub fn write_attributes(
    element: &web_sys::Element,
    rows: &[AttributeRow],
    node: &SemanticsNodeUpdate,
    ids: &DomIds,
) {
    for (name, value) in rows {
        match value(node, ids) {
            Some(value) => set_attribute(element, name, &value),
            None => remove_attribute(element, name),
        }
    }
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

/// A role with its own state, one variant per [`EngineSemanticsRole`] that has any (or that its code tells apart);
/// the roles that are only their [`EngineSemanticsRole::spec`] are `Basic`.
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
    TextField(Box<TextField>),
    /// The element hosting the view's content, whose `aria-hidden` follows the node's hidden flag.
    PlatformView {
        hosted: Option<web_sys::HtmlElement>,
    },
    /// `SemanticRouteBase`: a dialog or an alert dialog.
    Route(EngineSemanticsRole),
    Link,
    /// `_SemanticMenuContainerBase`: a menu or a menu bar.
    MenuContainer(EngineSemanticsRole),
    MenuItem,
    ProgressBar,
    Basic(EngineSemanticsRole),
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
            RoleKind::TextField(_) => EngineSemanticsRole::TextField,
            RoleKind::PlatformView { .. } => EngineSemanticsRole::PlatformView,
            RoleKind::Link => EngineSemanticsRole::Link,
            RoleKind::MenuItem => EngineSemanticsRole::MenuItem,
            RoleKind::ProgressBar => EngineSemanticsRole::ProgressBar,
            RoleKind::Route(role) | RoleKind::MenuContainer(role) | RoleKind::Basic(role) => *role,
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
        cx: &mut UpdateCx,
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
            ElementKind::Link => {
                let element = create(cx.document, "a")?;
                set_style(&element, "display", "block");
                element
            }
            ElementKind::Header => create(cx.document, "header")?,
            ElementKind::Form => create(cx.document, "form")?,
        };
        init_element(&element, &cx.env.ids.node(node.id), is_root);
        if let Some(aria_role) = spec.aria_role {
            set_attribute(&element, "role", aria_role);
        }
        let behaviors = spec
            .all_behaviors()
            .into_iter()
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
                RoleKind::Incrementable(Box::new(Incrementable::new(&element, node.target, cx)?))
            }
            EngineSemanticsRole::Slider => {
                RoleKind::Slider(Box::new(Incrementable::new(&element, node.target, cx)?))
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
            EngineSemanticsRole::TextField => {
                RoleKind::TextField(Box::new(TextField::new(node, &element, cx)?))
            }
            EngineSemanticsRole::PlatformView => RoleKind::PlatformView { hosted: None },
            EngineSemanticsRole::Dialog | EngineSemanticsRole::AlertDialog => {
                set_attribute(&element, "aria-modal", "true");
                // When a route is pushed it is expected that the screen reader will focus on something inside it:
                // a node the framework focused (it requests focus itself), or else the first in traversal order
                // that takes it, once the DOM tree is established.
                cx.post.push(PostUpdate::RouteDefaultFocus(node.id));
                RoleKind::Route(engine_role)
            }
            EngineSemanticsRole::Link => RoleKind::Link,
            EngineSemanticsRole::Menu | EngineSemanticsRole::MenuBar => {
                RoleKind::MenuContainer(engine_role)
            }
            EngineSemanticsRole::MenuItem => RoleKind::MenuItem,
            EngineSemanticsRole::ProgressBar => RoleKind::ProgressBar,
            EngineSemanticsRole::Header
            | EngineSemanticsRole::Tab
            | EngineSemanticsRole::TabList
            | EngineSemanticsRole::TabPanel
            | EngineSemanticsRole::Table
            | EngineSemanticsRole::Cell
            | EngineSemanticsRole::Row
            | EngineSemanticsRole::ColumnHeader
            | EngineSemanticsRole::RadioGroup
            | EngineSemanticsRole::Status
            | EngineSemanticsRole::Alert
            | EngineSemanticsRole::List
            | EngineSemanticsRole::ListItem
            | EngineSemanticsRole::MenuItemCheckbox
            | EngineSemanticsRole::MenuItemRadio
            | EngineSemanticsRole::Complementary
            | EngineSemanticsRole::ContentInfo
            | EngineSemanticsRole::Main
            | EngineSemanticsRole::Navigation
            | EngineSemanticsRole::Region
            | EngineSemanticsRole::Form
            | EngineSemanticsRole::ComboBox
            | EngineSemanticsRole::ListBox
            | EngineSemanticsRole::ListBoxOption
            | EngineSemanticsRole::Tooltip
            | EngineSemanticsRole::Grid
            | EngineSemanticsRole::GridCell => RoleKind::Basic(engine_role),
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
                // A node with no label is there for positioning its children: no role, except `role="none"` inside
                // a menu, where the browser would expose it as an extra generic child of the menu (decided once the
                // tree is established: [`SemanticRole::update_menu_role`]).
                let representation = match (node.label.is_empty(), node.has_children()) {
                    (true, _) => None,
                    (false, true) => Some(LabelRepresentation::AriaLabel),
                    (false, false) => Some(LabelRepresentation::SizedSpan),
                };
                match representation {
                    Some(LabelRepresentation::AriaLabel) => {
                        set_attribute(&self.element, "role", "group")
                    }
                    Some(
                        LabelRepresentation::SizedSpan
                        | LabelRepresentation::DomText
                        | LabelRepresentation::AriaLabelValueAsText,
                    ) => remove_attribute(&self.element, "role"),
                    None => cx.post.push(PostUpdate::MenuRole(node.id)),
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
                *kind = CheckableKind::from_semantics_flag(node);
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
                    // Parallax: a mixed checkbox says "mixed" (ARIA's tristate); Flutter's `SemanticsCheckable` writes
                    // only true/false.
                    let checked = match node.flags.is_checked {
                        super::node::CheckedState::Mixed => "mixed",
                        super::node::CheckedState::IsTrue => "true",
                        super::node::CheckedState::IsFalse | super::node::CheckedState::None => {
                            if node.flags.is_toggled == Tristate::IsTrue {
                                "true"
                            } else {
                                "false"
                            }
                        }
                    };
                    set_attribute(&self.element, "aria-checked", checked);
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
            RoleKind::TextField(_) => {
                self.base_update(node, dirty, cx);
                if let RoleKind::TextField(text_field) = &mut self.kind {
                    text_field.update(node, &self.element, dirty, cx);
                }
            }
            RoleKind::PlatformView { hosted } => {
                let element = node
                    .platform_view
                    .as_ref()
                    .and_then(|view| cx.document.get_element_by_id(&view.dom_id))
                    .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok());
                // `updatePlatformViewAccessibility`: a hidden view is not part of the accessibility tree (its
                // `aria-owns` goes too, in the owned nodes).
                match (&element, node.flags.is_hidden) {
                    (Some(element), true) => set_attribute(element, "aria-hidden", "true"),
                    (Some(element), false) => remove_attribute(element, "aria-hidden"),
                    (None, _) => {}
                }
                *hosted = element;
                self.base_update(node, dirty, cx);
            }
            RoleKind::Route(_) => {
                self.base_update(node, dirty, cx);
                // If the node corresponding to the route also provides the label for itself it is applied as
                // `aria-label`.
                match node.flags.names_route {
                    true => set_attribute(&self.element, "aria-label", &node.label),
                    false => remove_attribute(&self.element, "aria-label"),
                }
            }
            RoleKind::Link => {
                self.base_update(node, dirty, cx);
                if dirty.is(Field::LinkUrl) {
                    match node.link_url.is_empty() {
                        true => remove_attribute(&self.element, "href"),
                        false => set_attribute(&self.element, "href", &node.link_url),
                    }
                }
            }
            RoleKind::MenuContainer(_) => {
                self.base_update(node, dirty, cx);
                // Menu items are not always immediate children of the menu container, so set `aria-owns` after the
                // semantics tree is finalized.
                cx.post.push(PostUpdate::MenuOwns(node.id));
            }
            RoleKind::MenuItem => {
                self.base_update(node, dirty, cx);
                // An item's own `aria_has_popup` (in `ARIA_STATES`) wins over Flutter's guess from its expanded state.
                match (node.has_popup, node.has_expanded_state()) {
                    (Some(_), _) => {}
                    (None, true) => set_attribute(&self.element, "aria-haspopup", "menu"),
                    (None, false) => remove_attribute(&self.element, "aria-haspopup"),
                }
            }
            RoleKind::ProgressBar => {
                self.base_update(node, dirty, cx);
                self.update_progress_bar(node);
            }
            RoleKind::Basic(_) => self.base_update(node, dirty, cx),
        }
    }

    /// `SemanticRole.update`: the validation result (a text field's goes on its `<input>`, its
    /// `updateValidationResult` override), every behaviour, then the identifier, the controlled nodes (with
    /// Parallax's other `ARIA_STATES`) and the owned nodes.
    fn base_update(&mut self, node: &SemanticsNodeUpdate, dirty: Dirty, cx: &mut UpdateCx) {
        let is_text_field = matches!(self.kind, RoleKind::TextField(_));
        if (dirty.is(Field::States) || dirty.is(Field::Flags)) && !is_text_field {
            write_attributes(&self.element, &ARIA_STATES, node, &cx.env.ids);
        }
        // Flutter hides an accessibility-focus-blocked leaf (`aria-hidden`); AccessKit's `hidden` (a node behind a
        // modal, GPUI patch 0110; `aria_hidden`) leaves the whole subtree out, as every other adapter's filter does.
        if dirty.is(Field::Flags) {
            match node.flags.is_hidden {
                true => set_attribute(&self.element, "aria-hidden", "true"),
                false => remove_attribute(&self.element, "aria-hidden"),
            }
        }
        for behavior in &mut self.behaviors {
            behavior.update(node, dirty, &self.element, cx);
        }
        if dirty.is(Field::Identifier) {
            match node.identifier.is_empty() {
                true => remove_attribute(&self.element, "px-semantics-identifier"),
                false => set_attribute(&self.element, "px-semantics-identifier", &node.identifier),
            }
        }
        // A platform view's `aria-owns` also follows its hidden flag.
        let platform_view_flags = node.platform_view.is_some() && dirty.is(Field::Flags);
        if dirty.is(Field::Owns) || dirty.is(Field::PlatformView) || platform_view_flags {
            cx.post.push(PostUpdate::Owns(node.id));
        }
    }

    /// Keeps the custom action buttons right after the element, over its rect (they are its siblings).
    pub fn place_custom_actions(&self) {
        if let Some(buttons) = self
            .behaviors
            .iter()
            .map(SemanticBehavior::custom_action_buttons)
            .find(|buttons| !buttons.is_empty())
        {
            place_custom_action_buttons(&self.element, buttons);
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

    /// `role="none"` for a container without a label inside a menu (a generic's, also untappable, or a
    /// scrollable's), run once the tree is established (`hasMenuAncestor` walks the parents).
    pub fn update_menu_role(&self, node: &SemanticsNodeUpdate, has_menu_ancestor: bool) {
        let none = !node.has_label() && has_menu_ancestor;
        match &self.kind {
            RoleKind::Generic => match none && !node.is_tappable() {
                true => set_attribute(&self.element, "role", "none"),
                false => remove_attribute(&self.element, "role"),
            },
            RoleKind::Scrollable(_) => match none {
                true => set_attribute(&self.element, "role", "none"),
                false => set_attribute(&self.element, "role", scrollable_aria_role(node)),
            },
            RoleKind::Button
            | RoleKind::Checkable(_)
            | RoleKind::Heading
            | RoleKind::Image { .. }
            | RoleKind::Incrementable(_)
            | RoleKind::Slider(_)
            | RoleKind::TextField(_)
            | RoleKind::PlatformView { .. }
            | RoleKind::Route(_)
            | RoleKind::Link
            | RoleKind::MenuContainer(_)
            | RoleKind::MenuItem
            | RoleKind::ProgressBar
            | RoleKind::Basic(_) => {}
        }
    }

    /// `focusAsRouteDefault`: transfers the accessibility focus to the element managed by this role as a result of
    /// this node taking focus by default (a dialog popping up focuses one of its nodes). Returns whether it took
    /// the focus.
    pub fn focus_as_route_default(&self, node: &SemanticsNodeUpdate) -> bool {
        let focusable = || {
            self.behaviors
                .iter()
                .find_map(SemanticBehavior::focusable)
                .is_some_and(AccessibilityFocusManager::focus_as_route_default)
        };
        let label = || {
            self.behaviors
                .iter()
                .find_map(SemanticBehavior::label)
                .map(|label_and_value| label_and_value.focus_as_route_default(&self.element))
                .is_some()
        };
        match &self.kind {
            // Case 1: the node has input focus: the input focus system decides. Case 2: a container of other nodes,
            // or no label: let the search continue. Case 3: visual or informational: move only the accessibility
            // focus.
            RoleKind::Generic => match node.is_focusable() {
                true => focusable(),
                false if node.has_children() || !node.has_label() => false,
                false => label(),
            },
            RoleKind::Heading => match node.is_focusable() {
                true => focusable(),
                false => label(),
            },
            RoleKind::Incrementable(incrementable) | RoleKind::Slider(incrementable) => {
                super::dom::focus_without_scroll(&incrementable.element);
                true
            }
            RoleKind::TextField(text_field) => text_field.focus_as_route_default(),
            // Routes look inside themselves; nothing is known to focus inside a platform view.
            RoleKind::Route(_) | RoleKind::PlatformView { .. } => false,
            RoleKind::Button
            | RoleKind::Checkable(_)
            | RoleKind::Image { .. }
            | RoleKind::Scrollable(_)
            | RoleKind::Link
            | RoleKind::MenuContainer(_)
            | RoleKind::MenuItem
            | RoleKind::ProgressBar
            | RoleKind::Basic(_) => focusable(),
        }
    }

    /// `SemanticsProgressBar._updateAriaAttributes`: the range and the value, a percentage as a value in the range.
    /// Parallax: an attribute whose value became empty is removed (Flutter leaves the stale one).
    fn update_progress_bar(&self, node: &SemanticsNodeUpdate) {
        for (name, value) in [
            ("aria-valuemin", node.min_value.as_str()),
            ("aria-valuemax", node.max_value.as_str()),
        ] {
            match value.is_empty() {
                true => remove_attribute(&self.element, name),
                false => set_attribute(&self.element, name, value),
            }
        }
        if node.value.is_empty() {
            remove_attribute(&self.element, "aria-valuenow");
            remove_attribute(&self.element, "aria-valuetext");
            return;
        }
        let value = &node.value;
        if value.parse::<f64>().is_ok() {
            set_attribute(&self.element, "aria-valuenow", value);
            remove_attribute(&self.element, "aria-valuetext");
        } else if let Some(percentage) = value.strip_suffix('%') {
            let range = (node.min_value.parse::<f64>(), node.max_value.parse::<f64>());
            if let (Ok(percentage), (Ok(min), Ok(max))) = (percentage.parse::<f64>(), range) {
                let calculated_value = min + (percentage / 100.0) * (max - min);
                set_attribute(
                    &self.element,
                    "aria-valuenow",
                    &calculated_value.to_string(),
                );
            } else {
                remove_attribute(&self.element, "aria-valuenow");
            }
            set_attribute(&self.element, "aria-valuetext", value);
        } else {
            remove_attribute(&self.element, "aria-valuenow");
            set_attribute(&self.element, "aria-valuetext", value);
        }
    }

    fn update_image(&mut self, node: &SemanticsNodeUpdate, cx: &UpdateCx) {
        let RoleKind::Image {
            auxiliary_image_element,
        } = &mut self.kind
        else {
            return;
        };
        let set_label = |element: &web_sys::HtmlElement| match node.label.is_empty() {
            true => remove_attribute(element, "aria-label"),
            false => set_attribute(element, "aria-label", &node.label),
        };
        if node.is_visual_only() && node.has_children() {
            if auxiliary_image_element.is_none()
                && let Some(auxiliary) = create(cx.document, "px-semantics-img")
            {
                // Absolute positioning of the auxiliary element on top of the image's children: the
                // image's own element is a container, which screen readers read through, not as an image.
                for (property, value) in [("position", "absolute"), ("top", "0"), ("left", "0")] {
                    set_style(&auxiliary, property, value);
                }
                set_style(&auxiliary, "font-size", "6px");
                append(&self.element, &auxiliary);
                *auxiliary_image_element = Some(auxiliary);
            }
            // A leaf that gained children handed the image role to the auxiliary element.
            remove_attribute(&self.element, "role");
            remove_attribute(&self.element, "aria-label");
            if let Some(auxiliary) = auxiliary_image_element {
                set_style(auxiliary, "width", &format!("{}px", node.rect.width()));
                set_style(auxiliary, "height", &format!("{}px", node.rect.height()));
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
            remove_attribute(&self.element, "role");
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
        // An unlabelled scrollable inside a menu is `role="none"`, once the tree is established.
        set_attribute(&self.element, "role", scrollable_aria_role(node));
        if !node.has_label() {
            cx.post.push(PostUpdate::MenuRole(node.id));
        }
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
            | RoleKind::Slider(_)
            | RoleKind::TextField(_)
            | RoleKind::PlatformView { .. }
            | RoleKind::Route(_)
            | RoleKind::Link
            | RoleKind::MenuContainer(_)
            | RoleKind::MenuItem
            | RoleKind::ProgressBar
            | RoleKind::Basic(_) => None,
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

    /// Called when the node `id` is removed, or changes its role.
    pub fn dispose(&mut self, id: NodeId, env: &Env) {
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
            RoleKind::TextField(text_field) => text_field.dispose(id, env.text_editing.as_ref()),
            RoleKind::PlatformView { hosted } => {
                if let Some(hosted) = hosted.take() {
                    remove_attribute(&hosted, "aria-hidden");
                }
            }
            RoleKind::Route(_) => {
                remove_attribute(&self.element, "aria-modal");
                remove_attribute(&self.element, "aria-label");
            }
            RoleKind::MenuContainer(_) => remove_attribute(&self.element, "aria-owns"),
            RoleKind::MenuItem => remove_attribute(&self.element, "aria-haspopup"),
            RoleKind::Generic
            | RoleKind::Button
            | RoleKind::Heading
            | RoleKind::Link
            | RoleKind::ProgressBar
            | RoleKind::Basic(_) => {}
        }
    }
}

/// The scrollable's ARIA role: a group, or AccessKit's list when the list scrolls itself.
fn scrollable_aria_role(node: &SemanticsNodeUpdate) -> &'static str {
    SCROLLABLE_ARIA_ROLES
        .iter()
        .find(|(role, _)| *role == node.role)
        .map_or("group", |(_, aria_role)| aria_role)
}

/// The roles a scrollable keeps (AccessKit's containers scroll themselves); any other scrollable is a `group`.
/// Add a row for another container that scrolls.
const SCROLLABLE_ARIA_ROLES: [(SemanticsRole, &str); 3] = [
    (SemanticsRole::List, "list"),
    (SemanticsRole::ListBox, "listbox"),
    (SemanticsRole::Grid, "grid"),
];

/// `_initElement`: DOM nodes created for semantics objects are positioned absolutely using transforms. The root's
/// whole tree is made transparent: `filter` rather than `opacity` (stronger: `opacity` does not apply to some
/// elements, particularly on iOS, such as the slider thumb and track), and transparency rather than
/// `visibility:hidden` or `display:none`, so that a screen reader does not ignore these elements.
fn init_element(element: &web_sys::HtmlElement, id: &str, is_root: bool) {
    set_style(element, "position", "absolute");
    set_style(element, "overflow", "visible");
    set_attribute(element, "id", id);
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
    fn new(element: &web_sys::HtmlElement, target: ActionTarget, cx: &UpdateCx) -> Option<Self> {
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
                    env.invoke_on_semantics_action(target, SemanticsAction::Increase, None);
                } else if new_input_value < current.get() {
                    current.set(current.get() - 1);
                    env.invoke_on_semantics_action(target, SemanticsAction::Decrease, None);
                }
            })
        };
        let mut focus_manager = AccessibilityFocusManager::default();
        let input_element: &web_sys::HtmlElement = input.unchecked_ref();
        focus_manager.manage(target, input_element, cx.env);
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
